use crate::Result;
use crate::activity::{ACTIVITY, EARLIER, Event, Kind};
use crate::claude::Usage;
use rusqlite::{
    Connection, MAIN_DB, OptionalExtension, Transaction, TransactionBehavior, params,
    params_from_iter,
};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// The version of this app's tables. `user_version` belongs to reel-runbooks, which owns the other tables in the file.
const VERSION: i64 = 9;

const SCHEMA: &str = "
CREATE TABLE app_schema (version INTEGER NOT NULL);
CREATE TABLE posts (
  id INTEGER PRIMARY KEY, shortcode TEXT NOT NULL UNIQUE, url TEXT NOT NULL, kind TEXT NOT NULL,
  creator TEXT NOT NULL, caption TEXT NOT NULL, hashtags TEXT NOT NULL, saved_at INTEGER NOT NULL,
  saved_exact INTEGER NOT NULL, duration REAL NOT NULL, has_picture INTEGER NOT NULL DEFAULT 0);
CREATE VIRTUAL TABLE posts_fts USING fts5(caption, creator, hashtags);
-- Folders. Without an icon the page picks one from the name. The position is empty until the owner orders that level, and
-- those without one come last, by name.
CREATE TABLE groups (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, parent_id INTEGER REFERENCES groups DEFERRABLE INITIALLY DEFERRED,
  icon TEXT, section TEXT NOT NULL DEFAULT 'posts', position INTEGER);
CREATE UNIQUE INDEX groups_name ON groups (section, coalesce(parent_id, 0), name);
CREATE TABLE membership (
  post_id INTEGER NOT NULL REFERENCES posts ON DELETE CASCADE,
  group_id INTEGER NOT NULL REFERENCES groups ON DELETE CASCADE,
  placed_by TEXT NOT NULL, PRIMARY KEY (post_id, group_id));
-- Which group an imported folder feeds, or the area or topic of a runbook. NULL once the owner deletes that group.
CREATE TABLE folders (
  id INTEGER PRIMARY KEY, name TEXT NOT NULL, source_id TEXT, group_id INTEGER REFERENCES groups ON DELETE SET NULL,
  section TEXT NOT NULL DEFAULT 'posts');
-- Folder placements already applied, so a later import never repeats one the owner undid.
-- No foreign key on the folder: undo rewrites folders.
CREATE TABLE imported (post_id INTEGER NOT NULL, folder_id INTEGER NOT NULL, PRIMARY KEY (post_id, folder_id));
CREATE TABLE comments (
  post_id INTEGER NOT NULL REFERENCES posts ON DELETE CASCADE,
  username TEXT NOT NULL, text TEXT NOT NULL, likes INTEGER NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX comments_post ON comments (post_id);
CREATE TABLE results (
  id INTEGER PRIMARY KEY, post_id INTEGER NOT NULL REFERENCES posts ON DELETE CASCADE, label TEXT NOT NULL,
  prompt TEXT NOT NULL, text TEXT NOT NULL, transcript INTEGER NOT NULL, created_at INTEGER NOT NULL DEFAULT (unixepoch()));
-- AI suggestions waiting for the owner. No foreign key on the group: undo rewrites groups.
CREATE TABLE proposals (
  id INTEGER PRIMARY KEY, post_id INTEGER REFERENCES posts ON DELETE CASCADE, from_group INTEGER, into_group TEXT NOT NULL,
  UNIQUE (post_id));
CREATE TABLE undo (id INTEGER PRIMARY KEY, label TEXT NOT NULL, state TEXT NOT NULL);
";

/// New in version 3. Only finished updates are recorded. The counts are Instagram's own at the last of them, which include
/// posts that no longer exist, so they cannot be compared with the posts here.
const UPDATES: &str = "
CREATE TABLE updates (
  id INTEGER PRIMARY KEY, full INTEGER NOT NULL, started_at INTEGER NOT NULL, finished_at INTEGER NOT NULL,
  new_posts INTEGER NOT NULL, placed INTEGER NOT NULL);
CREATE TABLE collection_counts (source_id TEXT PRIMARY KEY, count INTEGER NOT NULL);
";

/// New in version 4. At most one plan for the folders of each section, see `tidy.rs`. Plan, sorted posts and choices are JSON.
const PLANS: &str = "
CREATE TABLE plans (
  section TEXT PRIMARY KEY, state TEXT NOT NULL, note TEXT NOT NULL, reason TEXT, plan TEXT,
  sorted TEXT NOT NULL DEFAULT '[]', choices TEXT NOT NULL DEFAULT '{}');
";

/// New in version 5: an order of folders (see `SCHEMA`), and plans for what is inside one folder.
const WITHIN: &str = "ALTER TABLE plans ADD COLUMN within INTEGER;";

/// New in version 6: what the owner asked the library, see `asking.rs`. The answer is JSON. A conversation has the id of its
/// first question.
const QUESTIONS: &str = "
CREATE TABLE questions (
  id INTEGER PRIMARY KEY, conversation INTEGER NOT NULL, question TEXT NOT NULL, answer TEXT NOT NULL,
  asked_at INTEGER NOT NULL DEFAULT (unixepoch()));
";

/// New in version 7: an undone step stays as one that can be redone.
const REDO: &str = "ALTER TABLE undo ADD COLUMN redo INTEGER NOT NULL DEFAULT 0;";

/// New in version 8: what Claude used for each answer and plan, as JSON. Empty when it was not reported.
const USED: &str = "
ALTER TABLE results ADD COLUMN used TEXT;
ALTER TABLE questions ADD COLUMN used TEXT;
ALTER TABLE plans ADD COLUMN used TEXT;
";

/// How each table of the app's former own database, attached as `old`, is copied. Undo history stays behind.
const MOVE: [(&str, &str); 9] = [
    ("posts", "SELECT * FROM old.posts"),
    (
        "posts_fts (rowid, caption, creator, hashtags)",
        "SELECT rowid, caption, creator, hashtags FROM old.posts_fts",
    ),
    ("groups (id, name)", "SELECT id, name FROM old.groups"),
    ("membership", "SELECT * FROM old.membership"),
    (
        "folders (name, group_id)",
        "SELECT name, group_id FROM old.folders",
    ),
    (
        "imported",
        "SELECT i.post_id, f.id FROM old.imported i JOIN main.folders f ON f.name = i.folder",
    ),
    ("comments", "SELECT * FROM old.comments"),
    (
        "results (id, post_id, label, prompt, text, transcript, created_at)",
        "SELECT * FROM old.results",
    ),
    ("proposals", "SELECT * FROM old.proposals"),
];

/// Posts and runbooks have folders of their own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Section {
    #[default]
    Posts,
    Runbooks,
}

impl Section {
    pub fn name(self) -> &'static str {
        match self {
            Section::Posts => "posts",
            Section::Runbooks => "runbooks",
        }
    }
}

/// For a post `p`: it is in the folder with the given id or in one inside that.
pub const INSIDE: &str = "p.id IN (WITH RECURSIVE inside (id) AS (
    SELECT CAST(? AS INTEGER) UNION SELECT g.id FROM inside JOIN groups g ON g.parent_id = inside.id)
  SELECT post_id FROM membership WHERE group_id IN inside)";

/// The folders of a post `p`. Ends open: the section in quotes and a bracket come after it.
pub const GROUPS_OF: &str =
    "(SELECT group_concat(m.group_id) FROM membership m JOIN groups g ON g.id = m.group_id
    WHERE m.post_id = p.id AND g.section =";

pub(crate) const IN_POST_FOLDERS: &str = "SELECT m.post_id FROM membership m JOIN groups g ON g.id = m.group_id WHERE g.section = 'posts'";

pub fn parse_ids(list: Option<String>) -> Vec<i64> {
    let list = list.unwrap_or_default();
    list.split(',').filter_map(|g| g.parse().ok()).collect()
}

pub fn usage_text(used: Option<Usage>) -> Result<Option<String>> {
    Ok(used.map(|used| serde_json::to_string(&used)).transpose()?)
}

pub fn usage_from(text: Option<String>) -> Option<Usage> {
    text.and_then(|text| serde_json::from_str(&text).ok())
}

/// Every word must match the start of a word. Quoted, so that nothing in it is search syntax.
pub fn match_words(text: &str) -> String {
    let words = text.split_whitespace();
    let quoted: Vec<String> = words
        .map(|w| format!("\"{}\"*", w.replace('"', "\"\"")))
        .collect();
    quoted.join(" ")
}

pub struct Db {
    pub conn: Connection,
    pub pictures: PathBuf,
}

#[derive(Clone, Serialize)]
pub struct Post {
    pub id: i64,
    pub shortcode: String,
    pub url: String,
    pub kind: String,
    pub creator: String,
    pub caption: String,
    pub hashtags: String,
    pub saved_at: i64,
    pub saved_exact: bool,
    pub duration: f64,
    pub has_picture: bool,
    pub groups: Vec<i64>,
}

#[derive(Serialize)]
pub struct Comment {
    pub username: String,
    pub text: String,
    pub likes: i64,
    pub created_at: i64,
}

#[derive(Serialize)]
pub struct Group {
    pub id: i64,
    pub name: String,
    /// The names from the top level down, such as `Making / Food`.
    pub path: String,
    pub parent: Option<i64>,
    pub icon: Option<String>,
    /// Posts in the folder and in every folder inside it, each counted once.
    pub count: i64,
}

#[derive(Serialize)]
pub struct Saved {
    pub id: i64,
    pub label: String,
    pub prompt: String,
    pub text: String,
    pub transcript: bool,
    pub created_at: i64,
    pub used: Option<Usage>,
}

#[derive(Serialize)]
pub struct Proposal {
    pub id: i64,
    pub post: i64,
    pub creator: String,
    pub caption: String,
    pub change: String,
    pub from: Option<i64>,
    /// The path of the folder it would go to.
    pub into: String,
}

/// Everything a grouping edit can change, as it was before the edit, or for redo as it was after it.
#[derive(Serialize, Deserialize)]
struct Snapshot {
    groups: Vec<GroupRow>,
    folders: Vec<FolderRow>,
    membership: Vec<(i64, i64, String)>,
    /// The AI suggestions that the edit used up, so that undo offers them again.
    used: Vec<Waiting>,
    /// The ones that went on waiting. Undo gives them their former folders, but does not bring back a dismissed one.
    #[serde(default)]
    waiting: Vec<Waiting>,
    /// The section whose plan the edit applied, so that undo offers the plan again.
    #[serde(default)]
    tidied: Option<String>,
    /// The plan it applied, as JSON, so that redo takes no newer plan for it.
    #[serde(default)]
    plan: Option<String>,
    /// The suggestions that are not there in this state but in the one after it, so that going to it removes them.
    /// Named with their post, because SQLite gives a free number out again.
    #[serde(default)]
    gone: Vec<(i64, Option<i64>)>,
    /// The folders that the owner put in order. Steps from before version 5 have none.
    #[serde(default)]
    positions: Vec<(i64, i64)>,
}

impl Snapshot {
    /// The present state, with every suggestion as waiting.
    fn now(tx: &Transaction) -> Result<Snapshot> {
        Ok(Snapshot {
            groups: group_rows(tx)?,
            folders: folder_rows(tx)?,
            membership: rows(
                tx,
                "SELECT post_id, group_id, placed_by FROM membership",
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?,
            used: Vec::new(),
            waiting: waiting(tx)?,
            tidied: None,
            plan: None,
            gone: Vec::new(),
            positions: positions(tx)?.into_iter().collect(),
        })
    }

    /// Stores it as the newest step of its kind, once the state has changed to another one.
    fn keep(mut self, tx: &Transaction, label: &str, redo: bool) -> Result<()> {
        let left: HashSet<_> = waiting(tx)?.iter().map(|w| (w.0, w.1)).collect();
        let had: HashSet<_> = self.waiting.iter().map(|w| (w.0, w.1)).collect();
        self.gone = left.difference(&had).copied().collect();
        (self.waiting, self.used) = self
            .waiting
            .into_iter()
            .partition(|w| left.contains(&(w.0, w.1)));
        tx.execute(
            "INSERT INTO undo (label, state, redo) VALUES (?, ?, ?)",
            params![label, serde_json::to_string(&self)?, redo],
        )?;
        Ok(())
    }

    /// Makes it the present state.
    fn restore(self, tx: &Transaction) -> Result<()> {
        let old_paths = paths(tx, Section::Posts)?;
        tx.execute_batch("DELETE FROM membership; DELETE FROM folders; DELETE FROM groups;")?;
        for row in self.groups {
            let sql =
                "INSERT INTO groups (id, name, parent_id, icon, section) VALUES (?, ?, ?, ?, ?)";
            tx.execute(sql, row)?;
        }
        for (id, position) in self.positions {
            tx.execute(
                "UPDATE groups SET position = ? WHERE id = ?",
                [position, id],
            )?;
        }
        for row in self.folders {
            tx.execute("INSERT INTO folders VALUES (?, ?, ?, ?, ?)", row)?;
        }
        for row in self.membership {
            tx.execute("INSERT INTO membership VALUES (?, ?, ?)", row)?;
        }
        follow(tx, &old_paths, &HashMap::new())?;
        for (id, post) in self.gone {
            let sql = "DELETE FROM proposals WHERE id = ? AND post_id IS ?";
            tx.execute(sql, params![id, post])?;
        }
        for (id, post, from, into) in self.waiting {
            let sql = "UPDATE proposals SET from_group = ?3, into_group = ?4 WHERE id = ?1 AND post_id IS ?2";
            tx.execute(sql, params![id, post, from, into])?;
        }
        // Older steps can hold a merge, which has no post. Merging is part of a plan now.
        for row in self.used.into_iter().filter(|w| w.1.is_some()) {
            // Another suggestion can have its number by now.
            let sql = "INSERT OR IGNORE INTO proposals
                       SELECT iif(EXISTS (SELECT 1 FROM proposals WHERE id = ?1), NULL, ?1), ?2, ?3, ?4";
            tx.execute(sql, row)?;
        }
        Ok(())
    }
}

/// id, name, parent, icon, section
pub type GroupRow = (i64, String, Option<i64>, Option<String>, String);
/// id, name, source id, group, section
type FolderRow = (i64, String, Option<String>, Option<i64>, String);
type Waiting = (i64, Option<i64>, Option<i64>, String);

fn waiting(conn: &Connection) -> Result<Vec<Waiting>> {
    rows(
        conn,
        "SELECT id, post_id, from_group, into_group FROM proposals",
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )
}

const UNDO_STEPS: i64 = 20;

const LOOKED_AT: &str =
    "UPDATE membership SET placed_by = 'import' WHERE post_id = ? AND placed_by = 'new'";

pub fn group_rows(conn: &Connection) -> Result<Vec<GroupRow>> {
    let sql = "SELECT id, name, parent_id, icon, section FROM groups";
    rows(conn, sql, |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    })
}

/// Where the owner put folders among those beside them, by id.
pub fn positions(conn: &Connection) -> Result<HashMap<i64, i64>> {
    let sql = "SELECT id, position FROM groups WHERE position IS NOT NULL";
    Ok(rows(conn, sql, |r| Ok((r.get(0)?, r.get(1)?)))?
        .into_iter()
        .collect())
}

/// How folders beside each other are sorted: the ones that the owner put in order, then the others by name.
/// The name as it is keeps `Git` and `git` apart, so that the folders inside them do not mix.
pub fn rank(position: Option<i64>, name: &str) -> (bool, Option<i64>, String, String) {
    (
        position.is_none(),
        position,
        name.to_lowercase(),
        name.to_string(),
    )
}

fn folder_rows(conn: &Connection) -> Result<Vec<FolderRow>> {
    let sql = "SELECT id, name, source_id, group_id, section FROM folders ORDER BY id";
    rows(conn, sql, |r| {
        Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))
    })
}

/// The posts that are in a folder of posts.
pub fn filed(conn: &Connection) -> Result<HashSet<i64>> {
    Ok(rows(conn, IN_POST_FOLDERS, |r| r.get(0))?
        .into_iter()
        .collect())
}

/// SQLite gives the id of a deleted folder to the next one, but an undo step can still bring the deleted one back, and a
/// plan or an answer can still name it.
pub fn unused_group_id(tx: &Transaction) -> Result<i64> {
    let sql = "SELECT 1 + max(
        (SELECT ifnull(max(id), 0) FROM groups),
        (SELECT ifnull(max(json_extract(g.value, '$[0]')), 0) FROM undo, json_each(undo.state, '$.groups') g),
        (SELECT ifnull(max(json_extract(f.value, '$.id')), 0) FROM plans, json_each(plans.plan, '$.folders') f),
        (SELECT ifnull(max(a.value), 0) FROM questions, json_tree(answer) a WHERE a.key IN ('at', 'into') AND a.type = 'integer'))";
    Ok(tx.query_row(sql, [], |r| r.get(0))?)
}

/// Adds what an import brought to every stored undo step, so that undoing equals having imported after the undo.
/// `before` are the folders as they were before the import, `seen` its new placements as post and link.
pub fn catch_up(tx: &Transaction, before: &[GroupRow], seen: &[(i64, i64)]) -> Result<()> {
    let (groups, links) = (group_rows(tx)?, folder_rows(tx)?);
    let steps: Vec<(i64, String)> = rows(tx, "SELECT id, state FROM undo", |r| {
        Ok((r.get(0)?, r.get(1)?))
    })?;
    for (step, state) in steps {
        let mut then: Snapshot = serde_json::from_str(&state)?;
        // Where a folder of today was at that step: itself, the one its link fed, or none.
        let mut moved: HashMap<i64, i64> = HashMap::new();
        let place_then = |then: &Snapshot, moved: &HashMap<i64, i64>, id: i64| {
            let itself = then.groups.iter().find(|g| g.0 == id).map(|g| g.0);
            let fed = || {
                let link = links.iter().find(|l| l.3 == Some(id))?.0;
                then.folders.iter().find(|l| l.0 == link)?.3
            };
            moved.get(&id).copied().or(itself).or_else(fed)
        };
        for (id, name, parent, icon, section) in &groups {
            if before.iter().any(|g| g.0 == *id) {
                continue;
            }
            let parent = parent.and_then(|p| place_then(&then, &moved, p));
            let same = then
                .groups
                .iter()
                .find(|g| (&g.1, g.2, &g.4) == (name, parent, section));
            match same {
                Some(there) => {
                    moved.insert(*id, there.0);
                }
                None => {
                    let row = (*id, name.clone(), parent, icon.clone(), section.clone());
                    then.groups.push(row);
                }
            }
        }
        for (id, name, source, group, section) in &links {
            if let Some(link) = then.folders.iter_mut().find(|l| l.0 == *id) {
                (link.1, link.2) = (name.clone(), source.clone());
            } else {
                let group = group.and_then(|g| place_then(&then, &moved, g));
                let row = (*id, name.clone(), source.clone(), group, section.clone());
                then.folders.push(row);
            }
        }
        // By the same rule as the import itself: only posts without a folder in that section get one.
        let section_of: HashMap<i64, &str> =
            then.groups.iter().map(|g| (g.0, g.4.as_str())).collect();
        let filed: HashSet<(i64, &str)> = then
            .membership
            .iter()
            .filter_map(|(post, group, _)| Some((*post, *section_of.get(group)?)))
            .collect();
        let mut added = Vec::new();
        for (post, link) in seen {
            let link = then.folders.iter().find(|l| l.0 == *link);
            if let Some((.., Some(group), section)) = link
                && !filed.contains(&(*post, section.as_str()))
            {
                added.push((*post, *group, "import".to_string()));
            }
        }
        added.sort();
        added.dedup();
        then.membership.extend(added);
        let sql = "UPDATE undo SET state = ? WHERE id = ?";
        tx.execute(sql, params![serde_json::to_string(&then)?, step])?;
    }
    Ok(())
}

#[derive(Default)]
pub struct Filter<'a> {
    pub text: &'a str,
    /// `None` is every post, `Some(None)` is Unsorted.
    pub group: Option<Option<i64>>,
    pub kind: &'a str,
    pub id: Option<i64>,
    /// A further condition in SQL. Only for text of this program.
    pub also: &'static str,
}

impl Db {
    /// `database` is shared with reel-runbooks. Pictures stay in `data_dir`.
    pub fn open(database: &Path, data_dir: &Path) -> Result<Db> {
        let pictures = data_dir.join("pictures");
        std::fs::create_dir_all(&pictures)?;
        if let Some(parent) = database.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let shared = database.exists();
        let mut conn = Connection::open(database)?;
        // The page, the AI worker and reel-runbooks each have a connection. Taking the write lock at the start of a
        // change makes them wait for each other instead of failing half way.
        conn.busy_timeout(std::time::Duration::from_secs(10))?;
        conn.set_transaction_behavior(TransactionBehavior::Immediate);
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "foreign_keys", true)?;
        match version(&conn)? {
            Some(VERSION) => {}
            Some(1..VERSION) => {
                back_up(&conn, database)?;
                upgrade(&mut conn)?;
            }
            Some(newer) => {
                return Err(
                    format!("The database is from a newer version of this app ({newer}).").into(),
                );
            }
            None => {
                let old = Some(data_dir.join("library.db")).filter(|old| old.exists());
                if shared && old.is_some() {
                    back_up(&conn, database)?;
                }
                create(&mut conn, old.as_deref())?;
            }
        }
        Ok(Db { conn, pictures })
    }

    /// Newest save first. Every word of the search text must match the start of a word.
    pub fn posts(&self, filter: &Filter) -> Result<Vec<Post>> {
        let unsorted = format!("id NOT IN ({IN_POST_FOLDERS})");
        let mut wheres = Vec::new();
        let mut args: Vec<String> = Vec::new();
        let words = match_words(filter.text);
        if !words.is_empty() {
            wheres.push("id IN (SELECT rowid FROM posts_fts WHERE posts_fts MATCH ?)");
            args.push(words);
        }
        if !filter.kind.is_empty() {
            wheres.push("kind = ?");
            args.push(filter.kind.to_string());
        }
        match filter.group {
            Some(Some(group)) => {
                wheres.push(INSIDE);
                args.push(group.to_string());
            }
            Some(None) => wheres.push(&unsorted),
            None => {}
        }
        if let Some(id) = filter.id {
            wheres.push("id = CAST(? AS INTEGER)");
            args.push(id.to_string());
        }
        if !filter.also.is_empty() {
            wheres.push(filter.also);
        }
        let wheres = if wheres.is_empty() {
            String::new()
        } else {
            format!("WHERE {}", wheres.join(" AND "))
        };
        let sql = format!(
            "SELECT id, shortcode, url, kind, creator, caption, hashtags, saved_at, saved_exact, duration, has_picture,
             {GROUPS_OF} 'posts')
             FROM posts p {wheres} ORDER BY saved_at DESC, id"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let rows = statement.query_map(params_from_iter(args), |r| {
            Ok(Post {
                id: r.get(0)?,
                shortcode: r.get(1)?,
                url: r.get(2)?,
                kind: r.get(3)?,
                creator: r.get(4)?,
                caption: r.get(5)?,
                hashtags: r.get(6)?,
                saved_at: r.get(7)?,
                saved_exact: r.get(8)?,
                duration: r.get(9)?,
                has_picture: r.get(10)?,
                groups: parse_ids(r.get(11)?),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn comments(&self, post: i64) -> Result<Vec<Comment>> {
        let mut statement = self.conn.prepare(
            "SELECT username, text, likes, created_at FROM comments WHERE post_id = ? ORDER BY likes DESC, created_at",
        )?;
        let rows = statement.query_map([post], |r| {
            Ok(Comment {
                username: r.get(0)?,
                text: r.get(1)?,
                likes: r.get(2)?,
                created_at: r.get(3)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// In tree order: every folder comes right after the one that holds it.
    pub fn groups(&self, section: Section) -> Result<Vec<Group>> {
        let mut paths = paths(&self.conn, section)?;
        let mut statement = self.conn.prepare(
            "WITH RECURSIVE inside (top, id) AS (
               SELECT id, id FROM groups UNION SELECT top, g.id FROM inside JOIN groups g ON g.parent_id = inside.id)
             SELECT g.id, g.name, g.parent_id, g.icon, count(DISTINCT m.post_id)
             FROM groups g JOIN inside ON inside.top = g.id LEFT JOIN membership m ON m.group_id = inside.id
             WHERE g.section = ? GROUP BY g.id",
        )?;
        let mut found: Vec<Group> = statement
            .query_map([section.name()], |r| {
                let id = r.get(0)?;
                Ok(Group {
                    id,
                    name: r.get(1)?,
                    path: paths.remove(&id).unwrap_or_default(),
                    parent: r.get(2)?,
                    icon: r.get(3)?,
                    count: r.get(4)?,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        let positions = positions(&self.conn)?;
        let ranks: HashMap<i64, _> = found
            .iter()
            .map(|g| {
                let rank = rank(positions.get(&g.id).copied(), &g.name);
                (g.id, (g.parent, rank))
            })
            .collect();
        found.sort_by_cached_key(|g| {
            let up = std::iter::successors(Some(g.id), |id| ranks.get(id)?.0);
            let mut path: Vec<_> = up.filter_map(|id| Some(&ranks.get(&id)?.1)).collect();
            path.reverse();
            path.into_iter().cloned().collect::<Vec<_>>()
        });
        Ok(found)
    }

    fn name(&self, id: i64) -> Result<String> {
        let sql = "SELECT name FROM groups WHERE id = ?";
        let found = self.conn.query_row(sql, [id], |r| r.get(0)).optional()?;
        Ok(found.ok_or("That folder no longer exists.")?)
    }

    pub fn post(&self, id: i64) -> Result<Post> {
        let filter = Filter {
            id: Some(id),
            ..Filter::default()
        };
        Ok(self
            .posts(&filter)?
            .pop()
            .ok_or("that post is not in the library")?)
    }

    /// Every change to groups goes through here, so every one of them can be undone.
    pub(crate) fn edit<T>(
        &mut self,
        label: &str,
        change: impl FnOnce(&Transaction) -> Result<T>,
    ) -> Result<T> {
        self.edit_with(label, None, |tx| Ok((change(tx)?, HashMap::new())))
    }

    /// `tidied` is the section whose plan this applies. The change also returns which folder took over each one that is gone.
    pub fn edit_with<T>(
        &mut self,
        label: &str,
        tidied: Option<Section>,
        change: impl FnOnce(&Transaction) -> Result<(T, HashMap<i64, i64>)>,
    ) -> Result<T> {
        let tx = self.conn.transaction()?;
        let mut before = Snapshot::now(&tx)?;
        let old_paths = paths(&tx, Section::Posts)?;
        let (done, heirs) = change(&tx)?;
        follow(&tx, &old_paths, &heirs)?;
        if let Some(section) = tidied {
            before.tidied = Some(section.name().to_string());
            before.plan = plan_text(&tx, section.name())?;
        }
        before.keep(&tx, label, false)?;
        // What was undone does not fit the new state.
        tx.execute("DELETE FROM undo WHERE redo", [])?;
        tx.execute(
            "DELETE FROM undo WHERE id NOT IN (SELECT id FROM undo ORDER BY id DESC LIMIT ?)",
            [UNDO_STEPS],
        )?;
        Event::new(Kind::Folders, label).write(&tx)?;
        tx.commit()?;
        Ok(done)
    }

    /// What the next undo would take back.
    pub fn undo_label(&self) -> Result<Option<String>> {
        self.step_label(false)
    }

    /// What the next redo would bring back.
    pub fn redo_label(&self) -> Result<Option<String>> {
        self.step_label(true)
    }

    fn step_label(&self, redo: bool) -> Result<Option<String>> {
        let sql = "SELECT label FROM undo WHERE redo = ? ORDER BY id DESC LIMIT 1";
        Ok(self.conn.query_row(sql, [redo], |r| r.get(0)).optional()?)
    }

    pub fn undo(&mut self) -> Result<String> {
        self.step(false)
    }

    pub fn redo(&mut self) -> Result<String> {
        self.step(true)
    }

    /// Goes to the last step of a kind. The state it leaves becomes a step of the other kind.
    fn step(&mut self, redo: bool) -> Result<String> {
        let tx = self.conn.transaction()?;
        let last: Option<(i64, String, String)> = tx
            .query_row(
                "SELECT id, label, state FROM undo WHERE redo = ? ORDER BY id DESC LIMIT 1",
                [redo],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .optional()?;
        let nothing = if redo {
            "there is nothing to redo"
        } else {
            "there is nothing to undo"
        };
        let (id, label, state) = last.ok_or(nothing)?;
        let wanted: Snapshot = serde_json::from_str(&state)?;
        let mut left = Snapshot::now(&tx)?;
        if let Some(section) = &wanted.tidied {
            let (from, to) = if redo {
                ("ready", "applied")
            } else {
                ("applied", "ready")
            };
            // Steps from before version 7 do not hold their plan.
            let sql = "UPDATE plans SET state = ?1 WHERE section = ?2 AND state = ?3 AND (?4 IS NULL OR plan = ?4)";
            tx.execute(sql, params![to, section, from, wanted.plan])?;
            left.tidied = Some(section.clone());
            left.plan = wanted.plan.clone().or(plan_text(&tx, section)?);
        }
        wanted.restore(&tx)?;
        left.keep(&tx, &label, !redo)?;
        tx.execute("DELETE FROM undo WHERE id = ?", [id])?;
        let title = format!("{}: {label}", if redo { "Redo" } else { "Undo" });
        Event::new(Kind::Folders, title).write(&tx)?;
        tx.commit()?;
        Ok(label)
    }

    pub fn create_group(
        &mut self,
        name: &str,
        parent: Option<i64>,
        section: Section,
    ) -> Result<i64> {
        let name = clean(name)?;
        if let Some(parent) = parent
            && section_of(&self.conn, parent)? != section.name()
        {
            return Err(APART.into());
        }
        self.edit(&format!("Created {name}"), |tx| {
            let id = unused_group_id(tx)?;
            tx.execute(
                "INSERT INTO groups (id, name, parent_id, section) VALUES (?, ?, ?, ?)",
                params![id, name, parent, section.name()],
            )
            .map_err(|_| taken(name))?;
            Ok(id)
        })
    }

    pub fn rename_group(&mut self, id: i64, name: &str) -> Result<()> {
        let name = clean(name)?;
        self.edit(&format!("Renamed to {name}"), |tx| {
            tx.execute("UPDATE groups SET name = ? WHERE id = ?", params![name, id])
                .map_err(|_| taken(name))?;
            Ok(())
        })
    }

    /// `None` lets the page pick an icon from the name again.
    pub fn set_icon(&mut self, id: i64, icon: Option<&str>) -> Result<()> {
        if icon.is_some_and(|i| !i.chars().all(|c| c.is_ascii_lowercase() || c == '_')) {
            return Err("That is not an icon.".into());
        }
        let label = format!("Changed the icon of {}", self.name(id)?);
        self.edit(&label, |tx| {
            tx.execute("UPDATE groups SET icon = ? WHERE id = ?", params![icon, id])?;
            Ok(())
        })
    }

    /// Moves a folder with everything in it. Without `into` it goes to the top level.
    pub fn move_group(&mut self, id: i64, into: Option<i64>) -> Result<()> {
        let name = self.name(id)?;
        let label = match into {
            Some(into) => format!("Moved {name} into {}", self.name(into)?),
            None => format!("Moved {name} to the top level"),
        };
        self.edit(&label, |tx| {
            if let Some(into) = into {
                outside(tx, id, into)?;
            }
            tx.execute(
                "UPDATE groups SET parent_id = ?, position = NULL WHERE id = ?",
                params![into, id],
            )
            .map_err(|_| taken(&name))?;
            Ok(())
        })
    }

    /// Puts a folder inside `into`, or at the top level, right above the folder `before`, or last.
    pub fn order_group(&mut self, id: i64, into: Option<i64>, before: Option<i64>) -> Result<()> {
        let name = self.name(id)?;
        let section = section_of(&self.conn, id)?;
        let positions = positions(&self.conn)?;
        let mut beside: Vec<GroupRow> = group_rows(&self.conn)?;
        beside.retain(|g| g.2 == into && g.4 == section);
        beside.sort_by_cached_key(|g| rank(positions.get(&g.0).copied(), &g.1));
        let now: Vec<i64> = beside.iter().map(|g| g.0).collect();
        let mut order: Vec<i64> = now.iter().copied().filter(|g| *g != id).collect();
        let at = match before {
            Some(before) => order.iter().position(|g| *g == before),
            None => Some(order.len()),
        };
        order.insert(at.ok_or("The folders have changed. Try again.")?, id);
        if order == now {
            return Ok(());
        }
        let label = match into {
            _ if now.contains(&id) => format!("Moved {name}"),
            Some(into) => format!("Moved {name} into {}", self.name(into)?),
            None => format!("Moved {name} to the top level"),
        };
        self.edit(&label, |tx| {
            if let Some(into) = into {
                outside(tx, id, into)?;
            }
            tx.execute(
                "UPDATE groups SET parent_id = ? WHERE id = ?",
                params![into, id],
            )
            .map_err(|_| taken(&name))?;
            for (position, id) in (1_i64..).zip(&order) {
                tx.execute(
                    "UPDATE groups SET position = ? WHERE id = ?",
                    [position, *id],
                )?;
            }
            Ok(())
        })
    }

    /// Puts both folders in a new one, which takes the place of `onto`.
    pub fn combine_groups(&mut self, id: i64, onto: i64) -> Result<i64> {
        let (name, other) = (self.name(id)?, self.name(onto)?);
        let both = if name == other {
            name.clone()
        } else {
            format!("{other} and {name}")
        };
        self.edit(&format!("Combined {other} and {name}"), |tx| {
            outside(tx, id, onto)?;
            let parent = parent(tx, onto)?;
            let made = unused_group_id(tx)?;
            tx.execute(
                "INSERT INTO groups (id, name, parent_id, section, position)
                 SELECT ?, ?, parent_id, section, position FROM groups WHERE id = ?",
                params![
                    made,
                    free_name(tx, parent, &both, &section_of(tx, onto)?)?,
                    onto
                ],
            )?;
            for (group, name) in [(onto, &other), (id, &name)] {
                put(tx, group, Some(made), name)?;
            }
            Ok(made)
        })
    }

    /// Only the folder goes. Its posts stay, and the folders inside it move up one level.
    pub fn delete_group(&mut self, id: i64) -> Result<()> {
        let label = format!("Deleted the folder {}", self.name(id)?);
        self.edit(&label, |tx| {
            let up = parent(tx, id)?;
            remove(tx, id, up)
        })
    }

    pub fn merge_groups(&mut self, from: i64, into: i64) -> Result<()> {
        let label = format!("Merged {} into {}", self.name(from)?, self.name(into)?);
        self.edit(&label, |tx| merge(tx, from, into))
    }

    /// The owner's edit of many posts at once. `only` first takes them out of every other group of the section.
    pub fn place(&mut self, posts: &[i64], add: &[i64], remove: &[i64], only: bool) -> Result<()> {
        let section = match add.iter().chain(remove).next() {
            Some(&group) => section_of(&self.conn, group)?,
            None => return Ok(()),
        };
        let many = &section[..section.len() - usize::from(posts.len() == 1)];
        let verb = match (add.is_empty(), only) {
            (true, _) => "Removed",
            (false, true) => "Moved",
            (false, false) => "Added",
        };
        let tail = if add.is_empty() { " from folders" } else { "" };
        self.edit(&format!("{verb} {} {many}{tail}", posts.len()), |tx| {
            for &post in posts {
                if only {
                    take_out(tx, post, &section)?;
                }
                for &group in remove {
                    tx.execute(
                        "DELETE FROM membership WHERE post_id = ? AND group_id = ?",
                        [post, group],
                    )?;
                }
                for &group in add {
                    tx.execute(OWNERS, [post, group])?;
                }
            }
            Ok(())
        })
    }

    pub fn results(&self, post: i64) -> Result<Vec<Saved>> {
        let sql = "SELECT id, label, prompt, text, transcript, created_at, used FROM results WHERE post_id = ? ORDER BY id DESC";
        let mut statement = self.conn.prepare(sql)?;
        let found = statement.query_map([post], |r| {
            Ok(Saved {
                id: r.get(0)?,
                label: r.get(1)?,
                prompt: r.get(2)?,
                text: r.get(3)?,
                transcript: r.get(4)?,
                created_at: r.get(5)?,
                used: usage_from(r.get(6)?),
            })
        })?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    pub fn save_result(
        &self,
        post: i64,
        label: &str,
        prompt: &str,
        text: &str,
        transcript: bool,
        used: Option<Usage>,
    ) -> Result<()> {
        self.conn.execute(
            "INSERT INTO results (post_id, label, prompt, text, transcript, used) VALUES (?, ?, ?, ?, ?, ?)",
            params![post, label, prompt, text, transcript, usage_text(used)?],
        )?;
        Ok(())
    }

    pub fn delete_result(&self, id: i64) -> Result<()> {
        self.conn
            .execute("DELETE FROM results WHERE id = ?", [id])?;
        Ok(())
    }

    /// New posts in folders that have folders inside them, where they wait to be sorted.
    pub fn new_posts(&self) -> Result<Vec<i64>> {
        let sql = "SELECT DISTINCT m.post_id FROM membership m JOIN groups g ON g.id = m.group_id
                   WHERE m.placed_by = 'new' AND g.section = 'posts'
                   AND m.post_id NOT IN (SELECT post_id FROM proposals)
                   AND EXISTS (SELECT 1 FROM groups c WHERE c.parent_id = g.id) ORDER BY m.post_id";
        rows(&self.conn, sql, |r| r.get(0))
    }

    /// AI or the owner looked at these posts and they stay where they are.
    pub fn no_longer_new(&self, posts: &[i64]) -> Result<()> {
        for post in posts {
            self.conn.execute(LOOKED_AT, [post])?;
        }
        Ok(())
    }

    /// The given posts without a suggestion waiting.
    pub fn open_to_suggestions(&self, ids: &[i64]) -> Result<Vec<Post>> {
        let closed: HashSet<i64> = waiting(&self.conn)?.iter().filter_map(|w| w.1).collect();
        let mut posts = self.posts(&Filter::default())?;
        posts.retain(|p| ids.contains(&p.id) && !closed.contains(&p.id));
        Ok(posts)
    }

    /// Stores a suggestion and returns how many were stored: none when the post has one already. Without `from` the post
    /// stays where it is and joins the folder as well.
    pub fn suggest(&self, post: i64, from: Option<i64>, into: &str) -> Result<usize> {
        let sql =
            "INSERT OR IGNORE INTO proposals (post_id, from_group, into_group) VALUES (?, ?, ?)";
        Ok(self.conn.execute(sql, params![post, from, into])?)
    }

    pub fn proposals(&self) -> Result<Vec<Proposal>> {
        let sql =
            "SELECT p.id, p.post_id, posts.creator, posts.caption, p.from_group, p.into_group,
             (SELECT count(*) FROM membership m JOIN groups g ON g.id = m.group_id
              WHERE m.post_id = p.post_id AND g.section = 'posts')
             FROM proposals p JOIN posts ON posts.id = p.post_id ORDER BY p.id";
        let paths = paths(&self.conn, Section::Posts)?;
        rows(&self.conn, sql, |r| {
            let from: Option<i64> = r.get(4)?;
            let name = from.and_then(|id| paths.get(&id).cloned());
            let into: String = r.get(5)?;
            let groups: i64 = r.get(6)?;
            let change = match name {
                Some(name) => format!("{name} → {into}"),
                None if groups == 0 => format!("Unsorted → {into}"),
                None => format!("Add folder: {into}"),
            };
            Ok(Proposal {
                id: r.get(0)?,
                post: r.get(1)?,
                creator: r.get(2)?,
                caption: r.get(3)?,
                change,
                from,
                into,
            })
        })
    }

    pub fn dismiss(&mut self, ids: &[i64]) -> Result<()> {
        let tx = self.conn.transaction()?;
        for id in ids {
            tx.execute(
                "UPDATE membership SET placed_by = 'import' WHERE placed_by = 'new'
                 AND post_id = (SELECT post_id FROM proposals WHERE id = ?)",
                [id],
            )?;
            tx.execute("DELETE FROM proposals WHERE id = ?", [id])?;
        }
        tx.commit()?;
        Ok(())
    }

    /// Applies the given suggestions and returns how many changed something. A post that has since left the folder it would
    /// move out of stays where it is.
    pub fn apply(&mut self, ids: &[i64]) -> Result<usize> {
        let many = if ids.len() == 1 {
            "suggestion"
        } else {
            "suggestions"
        };
        self.edit(&format!("Applied {} AI {many}", ids.len()), |tx| {
            let mut changed = 0;
            for id in ids {
                let sql =
                    "DELETE FROM proposals WHERE id = ? RETURNING post_id, from_group, into_group";
                let found: Option<(i64, Option<i64>, String)> = tx
                    .query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                    .optional()?;
                let Some((post, from, path)) = found else {
                    continue;
                };
                let sql = "DELETE FROM membership WHERE post_id = ? AND group_id = ?";
                if from.is_some() && tx.execute(sql, params![post, from])? == 0 {
                    continue;
                }
                tx.execute(LOOKED_AT, [post])?;
                let into = folder_at(tx, Section::Posts, &path, &HashMap::new())?;
                let sql = "INSERT OR IGNORE INTO membership VALUES (?, ?, 'ai')";
                changed += tx.execute(sql, [post, into])?;
            }
            Ok(changed)
        })
    }

    pub fn shortcode_exists(&self, shortcode: &str) -> Result<bool> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM posts WHERE shortcode = ?",
                [shortcode],
                |r| r.get(0),
            )
            .optional()?;
        Ok(found.is_some())
    }
}

fn version(conn: &Connection) -> Result<Option<i64>> {
    let sql = "SELECT 1 FROM sqlite_master WHERE name = 'app_schema'";
    if !conn.prepare(sql)?.exists([])? {
        return Ok(None);
    }
    Ok(Some(conn.query_row(
        "SELECT version FROM app_schema",
        [],
        |r| r.get(0),
    )?))
}

/// The same file name that reel-runbooks gives its own backups.
fn back_up(conn: &Connection, database: &Path) -> Result<()> {
    let sql = "SELECT strftime('.bak-%Y%m%d-%H%M%S', 'now', 'localtime')";
    let ending: String = conn.query_row(sql, [], |r| r.get(0))?;
    let mut backup = database.as_os_str().to_owned();
    backup.push(ending);
    conn.backup(MAIN_DB, &backup, None::<fn(rusqlite::backup::Progress)>)?;
    println!("Backed up the database to {}", Path::new(&backup).display());
    Ok(())
}

/// Only the last one is kept. It is written beside the former one first, so a failure leaves that as it was.
pub fn back_up_before_tidy(conn: &Connection) -> Result<()> {
    let database = conn.path().ok_or("the database is not a file")?;
    let (backup, part) = (
        format!("{database}.before-tidy"),
        format!("{database}.before-tidy.part"),
    );
    let made = conn
        .backup(MAIN_DB, &part, None::<fn(rusqlite::backup::Progress)>)
        .map_err(crate::Error::from)
        .and_then(|()| Ok(std::fs::rename(&part, &backup)?));
    made.map_err(|e| {
        let _ = std::fs::remove_file(&part);
        format!("The database could not be backed up, so nothing was changed: {e}").into()
    })
}

fn upgrade(conn: &mut Connection) -> Result<()> {
    let tx = conn.transaction()?;
    let from = version(&tx)?.unwrap_or(VERSION);
    if from < 2 {
        // Which section a link belongs to. Older undo steps hold no runbook folders and would drop them.
        tx.execute_batch(
            "ALTER TABLE folders ADD COLUMN section TEXT NOT NULL DEFAULT 'posts';
             DELETE FROM undo;",
        )?;
    }
    if from < 3 {
        tx.execute_batch(UPDATES)?;
    }
    if from < 4 {
        // Merging folders is part of a plan now. Suggestions for posts stay.
        tx.execute_batch(PLANS)?;
        tx.execute("DELETE FROM proposals WHERE post_id IS NULL", [])?;
    }
    if from < 5 {
        tx.execute_batch("ALTER TABLE groups ADD COLUMN position INTEGER")?;
        tx.execute_batch(WITHIN)?;
    }
    if from < 6 {
        tx.execute_batch(QUESTIONS)?;
    }
    if from < 7 {
        tx.execute_batch(REDO)?;
    }
    if from < 8 {
        tx.execute_batch(USED)?;
    }
    if from < 9 {
        tx.execute_batch(ACTIVITY)?;
        tx.execute_batch(EARLIER)?;
    }
    tx.execute("UPDATE app_schema SET version = ?", [VERSION])?;
    tx.commit()?;
    Ok(())
}

/// Makes the app's tables and fills them from its former own database, all in one transaction.
fn create(conn: &mut Connection, old: Option<&Path>) -> Result<()> {
    if let Some(old) = old {
        conn.execute("ATTACH ? AS old", [old.to_string_lossy()])?;
    }
    let tx = conn.transaction()?;
    // Another process may have made them while this one waited for the lock.
    if version(&tx)?.is_none() {
        tx.execute_batch(SCHEMA)?;
        tx.execute_batch(UPDATES)?;
        tx.execute_batch(PLANS)?;
        tx.execute_batch(WITHIN)?;
        tx.execute_batch(QUESTIONS)?;
        tx.execute_batch(REDO)?;
        tx.execute_batch(USED)?;
        tx.execute_batch(ACTIVITY)?;
        tx.execute("INSERT INTO app_schema VALUES (?)", [VERSION])?;
        if old.is_some() {
            copy(&tx)?;
            tx.execute("DELETE FROM proposals WHERE post_id IS NULL", [])?;
        }
        tx.commit()?;
    } else {
        drop(tx);
    }
    if old.is_some() {
        conn.execute("DETACH old", [])?;
    }
    Ok(())
}

fn copy(tx: &Transaction) -> Result<()> {
    for (into, from) in MOVE {
        let table = into.split(' ').next().unwrap_or(into);
        if !tx
            .prepare("SELECT 1 FROM old.sqlite_master WHERE name = ?")?
            .exists([table])?
        {
            continue;
        }
        let copied = tx.execute(&format!("INSERT INTO main.{into} {from}"), [])?;
        let held: i64 = tx.query_row(&format!("SELECT count(*) FROM old.{table}"), [], |r| {
            r.get(0)
        })?;
        if copied as i64 != held {
            return Err(
                format!("Moved {copied} of {held} rows of {table}. Nothing was changed.").into(),
            );
        }
        if table == "posts" {
            println!("Moving {held} posts into the shared database. library.db is kept.");
        }
    }
    Ok(())
}

pub fn rows<T>(
    conn: &Connection,
    sql: &str,
    read: impl FnMut(&rusqlite::Row) -> rusqlite::Result<T>,
) -> Result<Vec<T>> {
    let mut statement = conn.prepare(sql)?;
    let found = statement.query_map([], read)?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

pub(crate) fn merge(tx: &Transaction, from: i64, into: i64) -> Result<()> {
    outside(tx, from, into)?;
    tx.execute(
        "INSERT OR IGNORE INTO membership SELECT post_id, ?2, 'owner' FROM membership WHERE group_id = ?1",
        [from, into],
    )?;
    tx.execute(
        "UPDATE folders SET group_id = ?2 WHERE group_id = ?1",
        [from, into],
    )?;
    remove(tx, from, Some(into))
}

/// Deletes one folder and hands the folders inside it to `heir`.
pub(crate) fn remove(tx: &Transaction, id: i64, heir: Option<i64>) -> Result<()> {
    let mut statement = tx.prepare("SELECT id, name FROM groups WHERE parent_id = ?")?;
    let inside: Vec<(i64, String)> = statement
        .query_map([id], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect::<rusqlite::Result<_>>()?;
    // Deleted first, so that a folder of the same name inside it can take its place.
    tx.execute("DELETE FROM groups WHERE id = ?", [id])?;
    for (child, name) in inside {
        put(tx, child, heir, &name)?;
    }
    Ok(())
}

fn put(tx: &Transaction, id: i64, parent: Option<i64>, name: &str) -> Result<()> {
    let name = free_name(tx, parent, name, &section_of(tx, id)?)?;
    tx.execute(
        "UPDATE groups SET parent_id = ?, name = ?, position = NULL WHERE id = ?",
        params![parent, name, id],
    )?;
    Ok(())
}

/// The name itself, or with the first number that makes it unique there.
fn free_name(tx: &Transaction, parent: Option<i64>, name: &str, section: &str) -> Result<String> {
    let sql = "SELECT 1 FROM groups WHERE parent_id IS ? AND name = ? AND section = ?";
    let mut statement = tx.prepare(sql)?;
    let mut free = name.to_string();
    let mut number = 2;
    while statement.exists(params![parent, free, section])? {
        free = format!("{name} {number}");
        number += 1;
    }
    Ok(free)
}

const APART: &str = "Posts and runbooks have separate folders.";

fn section_of(conn: &Connection, id: i64) -> Result<String> {
    let sql = "SELECT section FROM groups WHERE id = ?";
    let found = conn.query_row(sql, [id], |r| r.get(0)).optional()?;
    Ok(found.ok_or("That folder no longer exists.")?)
}

pub(crate) fn parent(conn: &Connection, id: i64) -> Result<Option<i64>> {
    let sql = "SELECT parent_id FROM groups WHERE id = ?";
    Ok(conn
        .query_row(sql, [id], |r| r.get(0))
        .optional()?
        .flatten())
}

/// Whether `id` is `top` or lies anywhere inside it.
fn within(conn: &Connection, top: i64, id: i64) -> Result<bool> {
    let mut at = Some(id);
    while let Some(id) = at {
        if id == top {
            return Ok(true);
        }
        at = parent(conn, id)?;
    }
    Ok(false)
}

pub(crate) fn outside(conn: &Connection, id: i64, target: i64) -> Result<()> {
    if section_of(conn, id)? != section_of(conn, target)? {
        return Err(APART.into());
    }
    if within(conn, id, target)? {
        return Err("A folder cannot go into itself or a folder inside it.".into());
    }
    Ok(())
}

pub const SEPARATOR: &str = " / ";

pub(crate) fn paths(conn: &Connection, section: Section) -> Result<HashMap<i64, String>> {
    let sql = "WITH RECURSIVE tree (id, path) AS (
        SELECT id, name FROM groups WHERE parent_id IS NULL AND section = ?
        UNION ALL SELECT g.id, path || ' / ' || g.name FROM tree JOIN groups g ON g.parent_id = tree.id)
        SELECT id, path FROM tree";
    let mut statement = conn.prepare(sql)?;
    let found = statement.query_map([section.name()], |r| Ok((r.get(0)?, r.get(1)?)))?;
    Ok(found.collect::<rusqlite::Result<_>>()?)
}

pub(crate) const OWNERS: &str = "INSERT OR REPLACE INTO membership VALUES (?, ?, 'owner')";

pub(crate) fn take_out(tx: &Transaction, post: i64, section: &str) -> Result<()> {
    let sql = "DELETE FROM membership WHERE post_id = ? AND group_id IN (SELECT id FROM groups WHERE section = ?)";
    tx.execute(sql, params![post, section])?;
    Ok(())
}

/// The folder with this path, made with what is missing of it. `names` are folders by a path they had before, which counts first.
pub(crate) fn folder_at(
    tx: &Transaction,
    section: Section,
    path: &str,
    names: &HashMap<String, i64>,
) -> Result<i64> {
    if let Some(id) = names.get(path) {
        return Ok(*id);
    }
    if let Some((id, _)) = paths(tx, section)?.into_iter().find(|(_, p)| p == path) {
        return Ok(id);
    }
    let (parent, name) = match path.rsplit_once(SEPARATOR) {
        Some((up, name)) => (Some(folder_at(tx, section, up, names)?), name),
        None => (None, path),
    };
    let name = clean(name)?;
    let sql = "SELECT id FROM groups WHERE parent_id IS ? AND name = ? AND section = ?";
    let known = tx.query_row(sql, params![parent, name, section.name()], |r| r.get(0));
    if let Some(id) = known.optional()? {
        return Ok(id);
    }
    let id = unused_group_id(tx)?;
    let sql = "INSERT INTO groups (id, name, parent_id, section) VALUES (?, ?, ?, ?)";
    tx.execute(sql, params![id, name, parent, section.name()])?;
    Ok(id)
}

/// Suggestions name their folder by path, so they change along with a folder that was renamed or moved, or that went into
/// its heir.
fn follow(tx: &Transaction, old: &HashMap<i64, String>, heirs: &HashMap<i64, i64>) -> Result<()> {
    let new = paths(tx, Section::Posts)?;
    for (proposal, _, _, into) in waiting(tx)? {
        let holds = |path: &str| {
            let rest = into.strip_prefix(path);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with(SEPARATOR))
        };
        let nearest = old.iter().filter(|(_, path)| holds(path));
        let Some((id, path)) = nearest.max_by_key(|(_, path)| path.len()) else {
            continue;
        };
        let now = new.get(id).or_else(|| new.get(heirs.get(id)?));
        if let Some(now) = now.filter(|now| *now != path) {
            let into = format!("{now}{}", &into[path.len()..]);
            let sql = "UPDATE proposals SET into_group = ? WHERE id = ?";
            tx.execute(sql, params![into, proposal])?;
        }
    }
    Ok(())
}

fn plan_text(tx: &Transaction, section: &str) -> Result<Option<String>> {
    let sql = "SELECT plan FROM plans WHERE section = ?";
    let found = tx.query_row(sql, [section], |r| r.get(0)).optional()?;
    Ok(found.flatten())
}

pub(crate) fn taken(name: &str) -> String {
    format!("There is already a folder named {name} there. Merge the two, or rename one first.")
}

pub(crate) fn clean(name: &str) -> Result<&str> {
    match name.trim() {
        "" => Err("A folder needs a name.".into()),
        name => Ok(name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir;

    /// The tables of `library.db`, as the app made them before it shared a database.
    const LEGACY: &str = "
CREATE TABLE IF NOT EXISTS posts (
  id INTEGER PRIMARY KEY, shortcode TEXT NOT NULL UNIQUE, url TEXT NOT NULL, kind TEXT NOT NULL,
  creator TEXT NOT NULL, caption TEXT NOT NULL, hashtags TEXT NOT NULL, saved_at INTEGER NOT NULL,
  saved_exact INTEGER NOT NULL, duration REAL NOT NULL, has_picture INTEGER NOT NULL DEFAULT 0);
CREATE VIRTUAL TABLE IF NOT EXISTS posts_fts USING fts5(caption, creator, hashtags);
CREATE TABLE IF NOT EXISTS groups (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE);
CREATE TABLE IF NOT EXISTS membership (
  post_id INTEGER NOT NULL REFERENCES posts ON DELETE CASCADE,
  group_id INTEGER NOT NULL REFERENCES groups ON DELETE CASCADE,
  placed_by TEXT NOT NULL, PRIMARY KEY (post_id, group_id));
-- Which group an imported folder feeds. NULL once the owner deletes that group.
CREATE TABLE IF NOT EXISTS folders (name TEXT PRIMARY KEY, group_id INTEGER REFERENCES groups ON DELETE SET NULL);
-- Folder placements already applied, so a later import never repeats one the owner undid.
CREATE TABLE IF NOT EXISTS imported (post_id INTEGER NOT NULL, folder TEXT NOT NULL, PRIMARY KEY (post_id, folder));
CREATE TABLE IF NOT EXISTS comments (
  post_id INTEGER NOT NULL REFERENCES posts ON DELETE CASCADE,
  username TEXT NOT NULL, text TEXT NOT NULL, likes INTEGER NOT NULL, created_at INTEGER NOT NULL);
CREATE INDEX IF NOT EXISTS comments_post ON comments (post_id);
CREATE TABLE IF NOT EXISTS results (
  id INTEGER PRIMARY KEY, post_id INTEGER NOT NULL REFERENCES posts ON DELETE CASCADE, label TEXT NOT NULL,
  prompt TEXT NOT NULL, text TEXT NOT NULL, transcript INTEGER NOT NULL, created_at INTEGER NOT NULL DEFAULT (unixepoch()));
-- AI suggestions waiting for the owner. Without a post it is a merge. No foreign key on the group: undo rewrites groups.
CREATE TABLE IF NOT EXISTS proposals (
  id INTEGER PRIMARY KEY, post_id INTEGER REFERENCES posts ON DELETE CASCADE, from_group INTEGER, into_group TEXT NOT NULL,
  UNIQUE (post_id));
CREATE TABLE IF NOT EXISTS undo (id INTEGER PRIMARY KEY, label TEXT NOT NULL, state TEXT NOT NULL);
";

    /// A library with two posts, one linked folder, and a reel-runbooks database with one reel.
    fn two_databases(name: &str) -> (PathBuf, PathBuf) {
        let data = test_dir(name);
        let legacy = Connection::open(data.join("library.db")).unwrap();
        legacy.execute_batch(LEGACY).unwrap();
        legacy
            .execute_batch(
                "INSERT INTO posts VALUES (1, 'A', 'u', 'video', 'x', 'miso', '', 5, 1, 0, 0), (2, 'B', 'u', 'photo', 'y', 'git', '', 6, 1, 0, 0);
                 INSERT INTO posts_fts (rowid, caption, creator, hashtags) VALUES (1, 'miso', 'x', ''), (2, 'git', 'y', '');
                 INSERT INTO groups VALUES (7, 'Cooking');
                 INSERT INTO membership VALUES (1, 7, 'import');
                 INSERT INTO folders VALUES ('Food', 7);
                 INSERT INTO imported VALUES (1, 'Food'), (2, 'Food');
                 INSERT INTO comments VALUES (1, 'z', 'yum', 2, 3);
                 INSERT INTO results (post_id, label, prompt, text, transcript) VALUES (2, 'Runbook', 'p', 't', 0);",
            )
            .unwrap();
        let shared = data.join("reel-runbooks.db");
        let reels = Connection::open(&shared).unwrap();
        reels
            .execute_batch("CREATE TABLE reels (shortcode TEXT PRIMARY KEY); INSERT INTO reels VALUES ('A'); PRAGMA user_version = 1;")
            .unwrap();
        (shared, data)
    }

    fn number(conn: &Connection, sql: &str) -> i64 {
        conn.query_row(sql, [], |r| r.get(0)).unwrap()
    }

    fn backups(data: &Path) -> Vec<PathBuf> {
        std::fs::read_dir(data)
            .unwrap()
            .map(|f| f.unwrap().path())
            .filter(|p| {
                let name = p.to_string_lossy();
                name.contains("reel-runbooks.db.bak-")
                    && !name.ends_with("-wal")
                    && !name.ends_with("-shm")
            })
            .collect()
    }

    #[test]
    fn moves_the_old_library_once_and_leaves_the_other_tool_alone() {
        let (shared, data) = two_databases("move");
        let mut db = Db::open(&shared, &data).unwrap();
        assert_eq!(db.groups(Section::Posts).unwrap()[0].name, "Cooking");
        assert_eq!(db.post(1).unwrap().groups, [7]);
        assert_eq!(db.comments(1).unwrap().len(), 1);
        assert_eq!(db.results(2).unwrap().len(), 1);
        let search = Filter {
            text: "miso",
            ..Filter::default()
        };
        assert_eq!(db.posts(&search).unwrap().len(), 1);
        assert_eq!(
            number(
                &db.conn,
                "SELECT count(*) FROM imported i JOIN folders f ON f.id = i.folder_id WHERE f.name = 'Food'"
            ),
            2
        );
        assert_eq!(number(&db.conn, "PRAGMA user_version"), 1);
        assert_eq!(number(&db.conn, "SELECT count(*) FROM reels"), 1);

        let backup = Connection::open(&backups(&data)[0]).unwrap();
        assert_eq!(number(&backup, "SELECT count(*) FROM reels"), 1);
        assert_eq!(
            number(
                &backup,
                "SELECT count(*) FROM sqlite_master WHERE name = 'posts'"
            ),
            0
        );
        let legacy = Connection::open(data.join("library.db")).unwrap();
        assert_eq!(number(&legacy, "SELECT count(*) FROM posts"), 2);

        db.delete_group(7).unwrap();
        drop(db);
        let db = Db::open(&shared, &data).unwrap();
        assert!(db.groups(Section::Posts).unwrap().is_empty());
        assert_eq!(backups(&data).len(), 1);
    }

    #[test]
    fn a_failed_move_leaves_nothing_behind_and_is_tried_again() {
        let (shared, data) = two_databases("move-fails");
        let legacy = Connection::open(data.join("library.db")).unwrap();
        legacy
            .execute_batch(
                "PRAGMA foreign_keys = OFF; INSERT INTO membership VALUES (99, 7, 'owner');",
            )
            .unwrap();
        assert!(Db::open(&shared, &data).is_err());
        let conn = Connection::open(&shared).unwrap();
        assert_eq!(number(&conn, "SELECT count(*) FROM sqlite_master"), 2);
        legacy
            .execute("DELETE FROM membership WHERE post_id = 99", [])
            .unwrap();
        assert_eq!(
            Db::open(&shared, &data)
                .unwrap()
                .posts(&Filter::default())
                .unwrap()
                .len(),
            2
        );
    }

    /// Three posts and the folders Code (1), Food (2) and Music (3), with post 1 in Code and Food and post 2 in Food.
    fn folders(name: &str) -> Db {
        let data = test_dir(name);
        let mut db = Db::open(&data.join("app.db"), &data).unwrap();
        for id in 1..=3 {
            let sql =
                "INSERT INTO posts VALUES (?1, 'P' || ?1, 'u', 'video', 'x', '', '', ?1, 1, 0, 0)";
            db.conn.execute(sql, [id]).unwrap();
        }
        for name in ["Code", "Food", "Music"] {
            db.create_group(name, None, Section::Posts).unwrap();
        }
        db.place(&[1], &[1, 2], &[], false).unwrap();
        db.place(&[2], &[2], &[], false).unwrap();
        db
    }

    fn tree(db: &Db) -> Vec<(String, i64)> {
        let groups = db.groups(Section::Posts).unwrap();
        groups.into_iter().map(|g| (g.path, g.count)).collect()
    }

    fn paths(db: &Db) -> Vec<String> {
        tree(db).into_iter().map(|(path, _)| path).collect()
    }

    #[test]
    fn folders_keep_the_order_the_owner_gives_them() {
        // Code (1), Food (2), Music
        let mut db = folders("order");
        let music = db.groups(Section::Posts).unwrap()[2].id;
        let steps = |db: &Db| number(&db.conn, "SELECT count(*) FROM undo");
        db.order_group(music, None, Some(1)).unwrap();
        assert_eq!(paths(&db), ["Music", "Code", "Food"]);
        assert_eq!(db.undo_label().unwrap().unwrap(), "Moved Music");
        db.order_group(music, None, Some(2)).unwrap();
        assert_eq!(paths(&db), ["Code", "Music", "Food"]);
        // The place where it is already is no change.
        let before = steps(&db);
        db.order_group(music, None, Some(2)).unwrap();
        db.order_group(2, None, None).unwrap();
        assert_eq!(steps(&db), before);
        // A new one comes last, and a new name changes no place.
        let art = db.create_group("Art", None, Section::Posts).unwrap();
        db.rename_group(music, "Zither").unwrap();
        assert_eq!(paths(&db), ["Code", "Zither", "Food", "Art"]);
        // To another level and back between two others.
        db.order_group(music, Some(2), None).unwrap();
        db.order_group(art, Some(2), Some(music)).unwrap();
        assert_eq!(paths(&db), ["Code", "Food", "Food / Art", "Food / Zither"]);
        db.order_group(music, None, Some(2)).unwrap();
        assert_eq!(paths(&db), ["Code", "Zither", "Food", "Food / Art"]);
        db.undo().unwrap();
        db.undo().unwrap();
        assert_eq!(paths(&db), ["Code", "Food", "Food / Zither", "Art"]);
    }

    #[test]
    fn a_folder_goes_only_where_it_can() {
        let mut db = folders("order-refused");
        let inner = db.create_group("Git", Some(1), Section::Posts).unwrap();
        let other = db.create_group("Git", None, Section::Posts).unwrap();
        let before = paths(&db);
        assert!(db.order_group(1, Some(inner), None).is_err());
        assert!(db.order_group(other, Some(1), Some(inner)).is_err());
        assert!(db.order_group(2, None, Some(inner)).is_err());
        let books = db.create_group("Books", None, Section::Runbooks).unwrap();
        assert!(db.order_group(2, None, Some(books)).is_err());
        assert!(db.order_group(2, Some(books), None).is_err());
        assert_eq!(paths(&db), before);
    }

    #[test]
    fn combining_makes_a_parent_that_counts_each_post_once() {
        let mut db = folders("combine");
        let start = tree(&db);
        let both = db.combine_groups(2, 1).unwrap();
        let expected = [
            ("Code and Food", 2),
            ("Code and Food / Code", 1),
            ("Code and Food / Food", 2),
            ("Music", 0),
        ];
        assert_eq!(tree(&db), expected.map(|(p, n)| (p.to_string(), n)));
        let inside = Filter {
            group: Some(Some(both)),
            ..Filter::default()
        };
        assert_eq!(db.posts(&inside).unwrap().len(), 2);
        assert_eq!(db.undo_label().unwrap().unwrap(), "Combined Code and Food");
        db.undo().unwrap();
        assert_eq!(tree(&db), start);
    }

    #[test]
    fn combining_deep_in_the_tree_stays_there_and_finds_a_free_name() {
        let mut db = folders("combine-deep");
        db.move_group(1, Some(3)).unwrap();
        db.create_group("Code and Food", Some(3), Section::Posts)
            .unwrap();
        db.combine_groups(2, 1).unwrap();
        assert_eq!(
            paths(&db),
            [
                "Music",
                "Music / Code and Food",
                "Music / Code and Food 2",
                "Music / Code and Food 2 / Code",
                "Music / Code and Food 2 / Food"
            ]
        );
    }

    #[test]
    fn a_folder_never_goes_inside_itself_or_beside_its_own_name() {
        let mut db = folders("refuse");
        db.move_group(1, Some(2)).unwrap();
        db.move_group(3, Some(1)).unwrap();
        let start = tree(&db);
        assert!(db.move_group(2, Some(2)).is_err());
        assert!(db.move_group(2, Some(3)).is_err());
        assert!(db.combine_groups(2, 3).is_err());
        assert!(db.merge_groups(2, 3).is_err());
        assert!(db.move_group(1, Some(99)).is_err());
        db.create_group("Music", None, Section::Posts).unwrap();
        assert!(
            db.move_group(3, None)
                .unwrap_err()
                .to_string()
                .contains("Music")
        );
        db.undo().unwrap();
        assert_eq!(tree(&db), start);
    }

    #[test]
    fn deleting_and_merging_keep_the_folders_inside() {
        let mut db = folders("delete");
        db.move_group(1, Some(2)).unwrap();
        db.create_group("Code", None, Section::Posts).unwrap();
        db.delete_group(2).unwrap();
        assert_eq!(paths(&db), ["Code", "Code 2", "Music"]);
        assert_eq!(db.post(1).unwrap().groups, [1]);
        db.undo().unwrap();
        db.merge_groups(2, 3).unwrap();
        assert_eq!(paths(&db), ["Code", "Music", "Music / Code"]);
    }

    #[test]
    fn an_icon_survives_a_rename_and_an_undo() {
        let mut db = folders("icon");
        db.set_icon(1, Some("terrain")).unwrap();
        db.rename_group(1, "Hills").unwrap();
        db.rename_group(1, "Peaks").unwrap();
        db.undo().unwrap();
        let icon = |db: &Db| {
            db.groups(Section::Posts)
                .unwrap()
                .into_iter()
                .find(|g| g.id == 1)
                .unwrap()
                .icon
        };
        assert_eq!(icon(&db).as_deref(), Some("terrain"));
        assert!(db.set_icon(1, Some("\"><script>")).is_err());
        db.set_icon(1, None).unwrap();
        assert_eq!(icon(&db), None);
    }

    #[test]
    fn redo_brings_back_each_undone_change_also_after_a_restart() {
        let mut db = folders("redo");
        let file = PathBuf::from(db.conn.path().unwrap());
        let data = file.parent().unwrap().to_path_buf();
        let mut states = vec![tree(&db)];
        db.rename_group(1, "Programming").unwrap();
        states.push(tree(&db));
        db.move_group(3, Some(2)).unwrap();
        states.push(tree(&db));
        db.delete_group(2).unwrap();
        states.push(tree(&db));
        assert_eq!(db.redo_label().unwrap(), None);
        assert!(db.redo().is_err());
        for _ in 0..2 {
            for state in states.iter().rev().skip(1) {
                db.undo().unwrap();
                assert_eq!(&tree(&db), state);
            }
            drop(db);
            db = Db::open(&file, &data).unwrap();
            assert_eq!(db.redo_label().unwrap().unwrap(), "Renamed to Programming");
            for state in &states[1..] {
                db.redo().unwrap();
                assert_eq!(&tree(&db), state);
            }
            assert_eq!(db.redo_label().unwrap(), None);
        }
        db.undo().unwrap();
        db.rename_group(1, "Code").unwrap();
        assert_eq!(db.redo_label().unwrap(), None, "a new change ends redo");
        assert_eq!(db.undo_label().unwrap().unwrap(), "Renamed to Code");
    }

    #[test]
    fn going_back_and_forth_loses_no_step() {
        let mut db = folders("redo-steps");
        let steps = |db: &Db| number(&db.conn, "SELECT count(*) FROM undo");
        for n in 0..UNDO_STEPS {
            db.rename_group(1, &format!("Name {n}")).unwrap();
        }
        assert_eq!(steps(&db), UNDO_STEPS);
        for _ in 0..UNDO_STEPS {
            db.undo().unwrap();
        }
        assert!(db.undo().is_err());
        for _ in 0..UNDO_STEPS {
            db.redo().unwrap();
        }
        db.rename_group(1, "Last").unwrap();
        assert_eq!(steps(&db), UNDO_STEPS);
    }

    #[test]
    fn a_redone_suggestion_is_applied_again_and_not_offered() {
        let mut db = folders("redo-suggestion");
        db.suggest(2, Some(2), "Music").unwrap();
        db.suggest(3, None, "Code").unwrap();
        let ids: Vec<i64> = db.proposals().unwrap().iter().map(|p| p.id).collect();
        db.apply(&ids[..1]).unwrap();
        let applied = db.post(2).unwrap().groups;
        db.undo().unwrap();
        assert_eq!(db.proposals().unwrap().len(), 2);
        db.redo().unwrap();
        assert_eq!(db.post(2).unwrap().groups, applied);
        let left: Vec<i64> = db.proposals().unwrap().iter().map(|p| p.id).collect();
        assert_eq!(left, ids[1..]);
        db.undo().unwrap();
        assert_eq!(db.proposals().unwrap().len(), 2, "undo offers it again");
        db.dismiss(&ids).unwrap();
        db.redo().unwrap();
        assert_eq!(db.post(2).unwrap().groups, applied);
        db.undo().unwrap();
        assert!(
            db.proposals().unwrap().is_empty(),
            "a dismissed one stays away"
        );
    }

    #[test]
    fn redo_leaves_a_newer_suggestion_with_the_same_number() {
        let mut db = folders("redo-number");
        db.suggest(2, Some(2), "Music").unwrap();
        let ids = |db: &Db| -> Vec<i64> { db.proposals().unwrap().iter().map(|p| p.id).collect() };
        let first = ids(&db);
        db.apply(&first).unwrap();
        db.undo().unwrap();
        db.dismiss(&first).unwrap();
        db.suggest(3, None, "Code").unwrap();
        assert_eq!(ids(&db), first, "SQLite gives the number out again");
        db.redo().unwrap();
        assert_eq!(db.proposals().unwrap().len(), 1);
    }

    #[test]
    fn undo_offers_a_suggestion_again_when_its_number_is_taken() {
        let mut db = folders("undo-number");
        db.suggest(2, Some(2), "Music").unwrap();
        let id = db.proposals().unwrap()[0].id;
        db.apply(&[id]).unwrap();
        db.suggest(3, None, "Code").unwrap();
        db.undo().unwrap();
        assert_eq!(db.proposals().unwrap().len(), 2);
    }

    #[test]
    fn upgrades_a_database_of_version_7_and_keeps_its_answers() {
        let db = folders("db-upgrade-7");
        let file = PathBuf::from(db.conn.path().unwrap());
        db.conn
            .execute_batch(
                "ALTER TABLE results DROP COLUMN used; ALTER TABLE questions DROP COLUMN used; ALTER TABLE plans DROP COLUMN used;
                 INSERT INTO results (post_id, label, prompt, text, transcript) VALUES (1, 'Recipe', 'p', 'Soup', 0);
                 INSERT INTO questions (conversation, question, answer)
                   VALUES (1, 'Dinner?', '{\"parts\":[{\"text\":\"Soup\",\"sources\":[1]}],\"enough\":true}');
                 DROP TABLE activity; UPDATE app_schema SET version = 7;",
            )
            .unwrap();
        drop(db);
        let db = Db::open(&file, file.parent().unwrap()).unwrap();
        assert_eq!(number(&db.conn, "SELECT version FROM app_schema"), VERSION);
        let kept = db.results(1).unwrap().remove(0);
        assert_eq!((&*kept.text, kept.used), ("Soup", None));
        let talk = db.conversation(1).unwrap();
        assert_eq!(talk["turns"][0]["parts"][0]["text"], "Soup");
        assert!(talk["turns"][0]["used"].is_null());
        let earlier = db.activity(&Default::default()).unwrap();
        let mut titles: Vec<_> = earlier.iter().map(|e| &*e.title).collect();
        titles.sort_unstable();
        assert_eq!(titles, ["Prompt: Recipe", "Question to Ask AI"]);
        assert!(
            earlier
                .iter()
                .any(|e| e.question.as_ref().is_some_and(|q| q["text"] == "Dinner?"))
        );
    }

    #[test]
    fn upgrades_a_database_of_version_6_and_keeps_its_undo_steps() {
        let mut db = folders("db-upgrade-6");
        let file = PathBuf::from(db.conn.path().unwrap());
        db.rename_group(1, "Programming").unwrap();
        db.conn
            .execute_batch("ALTER TABLE results DROP COLUMN used; ALTER TABLE questions DROP COLUMN used; ALTER TABLE plans DROP COLUMN used;
             ALTER TABLE undo DROP COLUMN redo; DROP TABLE activity; UPDATE app_schema SET version = 6;")
            .unwrap();
        drop(db);
        let mut db = Db::open(&file, file.parent().unwrap()).unwrap();
        assert_eq!(number(&db.conn, "SELECT version FROM app_schema"), VERSION);
        db.undo().unwrap();
        assert_eq!(paths(&db)[0], "Code");
        db.redo().unwrap();
        assert!(paths(&db).contains(&"Programming".to_string()));
    }

    #[test]
    fn a_waiting_suggestion_follows_its_folder() {
        let mut db = folders("follow");
        for (post, into) in [(2, "Music"), (3, "Music / Jazz")] {
            db.suggest(post, None, into).unwrap();
        }
        db.conn
            .execute("UPDATE membership SET placed_by = 'ai'", [])
            .unwrap();
        db.move_group(3, Some(1)).unwrap();
        let ids: Vec<i64> = db.proposals().unwrap().iter().map(|p| p.id).collect();
        assert_eq!(
            db.proposals().unwrap()[0].change,
            "Add folder: Code / Music"
        );
        db.undo().unwrap();
        assert_eq!(db.proposals().unwrap()[0].change, "Add folder: Music");
        db.move_group(3, Some(1)).unwrap();
        assert_eq!(db.apply(&ids).unwrap(), 2);
        assert_eq!(
            paths(&db),
            ["Code", "Code / Music", "Code / Music / Jazz", "Food"]
        );
    }

    #[test]
    fn upgrades_a_database_of_version_1_after_a_backup() {
        let dir = test_dir("db-upgrade");
        let file = dir.join("app.db");
        let mut db = Db::open(&file, &dir).unwrap();
        let food = db.create_group("Food", None, Section::Posts).unwrap();
        db.conn
            .execute_batch(
                "INSERT INTO folders (name, group_id) SELECT name, id FROM groups;
                 ALTER TABLE groups DROP COLUMN position; ALTER TABLE folders DROP COLUMN section; DROP TABLE questions; DROP TABLE plans; DROP TABLE updates; DROP TABLE collection_counts;
                 ALTER TABLE results DROP COLUMN used; ALTER TABLE undo DROP COLUMN redo; DROP TABLE activity; UPDATE app_schema SET version = 1;",
            )
            .unwrap();
        drop(db);
        let mut db = Db::open(&file, &dir).unwrap();
        assert_eq!(number(&db.conn, "SELECT version FROM app_schema"), VERSION);
        assert_eq!(
            number(
                &db.conn,
                "SELECT count(*) FROM folders WHERE section = 'posts'"
            ),
            1
        );
        assert_eq!(db.groups(Section::Posts).unwrap()[0].id, food);
        assert!(
            db.undo().is_err(),
            "older undo steps know no runbook folders"
        );
        let made = std::fs::read_dir(&dir).unwrap();
        let names = made.map(|f| f.unwrap().file_name().into_string().unwrap());
        assert_eq!(names.filter(|n| n.contains(".bak-")).count(), 1);
        Db::open(&file, &dir).unwrap();
    }

    #[test]
    fn upgrades_a_database_of_version_2_and_keeps_its_undo_steps() {
        let dir = test_dir("db-upgrade-2");
        let file = dir.join("app.db");
        let mut db = Db::open(&file, &dir).unwrap();
        let food = db.create_group("Food", None, Section::Posts).unwrap();
        db.rename_group(food, "Meals").unwrap();
        db.conn
            .execute_batch("ALTER TABLE groups DROP COLUMN position; DROP TABLE questions; DROP TABLE plans; DROP TABLE updates; DROP TABLE collection_counts;
                 ALTER TABLE results DROP COLUMN used; ALTER TABLE undo DROP COLUMN redo; DROP TABLE activity; UPDATE app_schema SET version = 2;")
            .unwrap();
        drop(db);
        let mut db = Db::open(&file, &dir).unwrap();
        assert_eq!(number(&db.conn, "SELECT version FROM app_schema"), VERSION);
        assert_eq!(number(&db.conn, "SELECT count(*) FROM updates"), 0);
        assert_eq!(
            number(&db.conn, "SELECT count(*) FROM collection_counts"),
            0
        );
        db.undo().unwrap();
        assert_eq!(db.groups(Section::Posts).unwrap()[0].name, "Food");
        let made = std::fs::read_dir(&dir).unwrap();
        let names = made.map(|f| f.unwrap().file_name().into_string().unwrap());
        assert_eq!(names.filter(|n| n.contains(".bak-")).count(), 1);
    }

    #[test]
    fn an_upgrade_from_version_3_drops_waiting_merges_and_keeps_the_rest() {
        let dir = test_dir("db-upgrade-3");
        let file = dir.join("app.db");
        let mut db = Db::open(&file, &dir).unwrap();
        let food = db.create_group("Food", None, Section::Posts).unwrap();
        db.rename_group(food, "Meals").unwrap();
        db.conn
            .execute_batch(
                "INSERT INTO posts VALUES (1, 'P1', '', 'video', '', '', '', 0, 1, 0, 0);
                 INSERT INTO proposals (post_id, from_group, into_group) VALUES (NULL, 1, 'Home'), (1, NULL, 'Meals');
                 ALTER TABLE groups DROP COLUMN position; DROP TABLE questions; DROP TABLE plans; ALTER TABLE results DROP COLUMN used; ALTER TABLE undo DROP COLUMN redo; DROP TABLE activity; UPDATE app_schema SET version = 3;",
            )
            .unwrap();
        drop(db);
        let mut db = Db::open(&file, &dir).unwrap();
        assert_eq!(number(&db.conn, "SELECT version FROM app_schema"), VERSION);
        assert_eq!(number(&db.conn, "SELECT count(*) FROM plans"), 0);
        assert_eq!(db.proposals().unwrap()[0].change, "Unsorted → Meals");
        assert_eq!(db.proposals().unwrap().len(), 1);
        db.undo().unwrap();
        assert_eq!(db.groups(Section::Posts).unwrap()[0].name, "Food");
    }

    #[test]
    fn upgrades_a_database_of_version_5_and_keeps_its_plan() {
        let dir = test_dir("db-upgrade-5");
        let file = dir.join("app.db");
        let mut db = Db::open(&file, &dir).unwrap();
        db.create_group("Food", None, Section::Posts).unwrap();
        db.conn
            .execute_batch(
                "INSERT INTO plans (section, state, note) VALUES ('posts', 'ready', 'mine');
                 DROP TABLE questions; ALTER TABLE plans DROP COLUMN used; ALTER TABLE results DROP COLUMN used; ALTER TABLE undo DROP COLUMN redo; DROP TABLE activity; UPDATE app_schema SET version = 5;",
            )
            .unwrap();
        drop(db);
        let mut db = Db::open(&file, &dir).unwrap();
        assert_eq!(number(&db.conn, "SELECT version FROM app_schema"), VERSION);
        assert!(db.conversations().unwrap().is_empty());
        assert_eq!(number(&db.conn, "SELECT count(*) FROM plans"), 1);
        db.undo().unwrap();
        assert!(db.groups(Section::Posts).unwrap().is_empty());
    }

    #[test]
    fn undoing_an_older_step_does_not_bring_back_a_merge_suggestion() {
        let dir = test_dir("db-old-merge");
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        db.create_group("Food", None, Section::Posts).unwrap();
        let sql =
            "UPDATE undo SET state = json_set(state, '$.used', json('[[7, null, 1, \"Home\"]]'))";
        db.conn.execute(sql, []).unwrap();
        db.undo().unwrap();
        assert_eq!(number(&db.conn, "SELECT count(*) FROM proposals"), 0);
    }

    #[test]
    fn refuses_a_database_from_a_newer_app() {
        let data = test_dir("newer");
        let shared = data.join("new/reel-runbooks.db");
        let db = Db::open(&shared, &data).unwrap();
        db.conn
            .execute("UPDATE app_schema SET version = 99", [])
            .unwrap();
        assert!(Db::open(&shared, &data).is_err());
    }
}
