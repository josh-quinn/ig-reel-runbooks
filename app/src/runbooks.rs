//! Reads the runbooks that reel-runbooks keeps in the shared database, and files them in folders of their own.
//! That tool alone writes `reels`, `extractions` and `notes`. A runbook is known here by the id of its post.

use crate::Result;
use crate::db::{
    Db, GROUPS_OF, Section, catch_up, group_rows, match_words, parse_ids, unused_group_id,
};
use rusqlite::{Connection, OptionalExtension, Transaction, params, params_from_iter};
use serde::Serialize;

/// The label of the fuller versions among the saved AI answers.
pub const FULLER: &str = "Fuller runbook";

#[derive(Serialize)]
pub struct Runbook {
    pub id: i64,
    pub shortcode: String,
    pub title: String,
    pub summary: String,
    #[serde(rename = "type")]
    pub form: String,
    pub topics: Vec<String>,
    pub tags: Vec<String>,
    pub creator: String,
    pub kind: String,
    pub saved_at: i64,
    pub saved_exact: bool,
    pub has_picture: bool,
    pub groups: Vec<i64>,
}

#[derive(Serialize)]
pub struct Text {
    pub overview: String,
    /// Markdown, with one `### Tab: <name>` heading per action.
    pub steps: String,
    pub links: Vec<String>,
    pub transcript: String,
    pub on_screen: String,
}

const UNFILED: &str = "FROM notes n JOIN posts p USING (shortcode) WHERE NOT EXISTS (
    SELECT 1 FROM imported i JOIN folders f ON f.id = i.folder_id WHERE i.post_id = p.id AND f.section = 'runbooks')";

impl Db {
    /// Without reel-runbooks the file has none of its tables.
    pub fn has_runbooks(&self) -> Result<bool> {
        let sql = "SELECT 1 FROM sqlite_master WHERE name = 'notes'";
        Ok(self.conn.prepare(sql)?.exists([])?)
    }

    /// Best match first with a search text, else newest save first. Each word is in the text, a tag or a topic; runbooks that
    /// only a tag or topic completes come last. The filter means the same as for posts.
    pub fn runbooks(&self, text: &str, group: Option<Option<i64>>) -> Result<Vec<Runbook>> {
        if !self.has_runbooks()? {
            return Ok(Vec::new());
        }
        let (mut from, mut wheres, mut args) = ("", Vec::new(), Vec::new());
        // A loose sign such as & is in no text and no tag.
        let has_letters = |word: &&str| word.contains(char::is_alphanumeric);
        let words: Vec<&str> = text.split_whitespace().filter(has_letters).collect();
        if words.is_empty() && !text.trim().is_empty() {
            return Ok(Vec::new());
        }
        if !words.is_empty() {
            from = "LEFT JOIN (SELECT shortcode AS found, bm25(notes_fts) AS score FROM notes_fts WHERE notes_fts MATCH ?)
                    ON found = n.shortcode";
            args.push(match_words(&words.join(" ")));
            for word in words {
                wheres.push(
                    "(n.shortcode IN (SELECT shortcode FROM notes_fts WHERE notes_fts MATCH ?)
                      OR n.shortcode IN (SELECT shortcode FROM note_tags WHERE instr('-' || lower(value), '-' || ?) > 0)
                      OR n.shortcode IN (SELECT shortcode FROM note_topics WHERE instr('-' || lower(value), '-' || ?) > 0))",
                );
                let tag = word
                    .trim_matches(|c: char| !c.is_alphanumeric())
                    .to_lowercase();
                args.extend([match_words(word), tag.clone(), tag]);
            }
        }
        match group {
            Some(Some(group)) => {
                wheres.push(crate::db::INSIDE);
                args.push(group.to_string());
            }
            Some(None) => wheres.push(UNSORTED),
            None => {}
        }
        let order = if from.is_empty() {
            "p.saved_at DESC, p.id"
        } else {
            "score IS NULL, score, p.saved_at DESC, p.id"
        };
        self.list(from, &wheres, &args, order)
    }

    fn list(
        &self,
        from: &str,
        wheres: &[&str],
        args: &[String],
        order: &str,
    ) -> Result<Vec<Runbook>> {
        let wheres = match wheres {
            [] => String::new(),
            some => format!("WHERE {}", some.join(" AND ")),
        };
        let values = |table: &str| {
            format!(
                "(SELECT group_concat(value, char(31)) FROM (SELECT value FROM {table} t
                  WHERE t.shortcode = n.shortcode ORDER BY t.rowid))"
            )
        };
        let sql = format!(
            "SELECT p.id, p.shortcode, n.title, n.summary, n.type, {}, {}, p.creator, p.kind, p.saved_at, p.saved_exact,
             p.has_picture, {GROUPS_OF} 'runbooks')
             FROM notes n JOIN posts p USING (shortcode) {from} {wheres} ORDER BY {order}",
            values("note_topics"),
            values("note_tags"),
        );
        let split = |list: Option<String>| -> Vec<String> {
            let list = list.unwrap_or_default();
            list.split('\u{1f}')
                .filter(|v| !v.is_empty())
                .map(String::from)
                .collect()
        };
        let mut statement = self.conn.prepare(&sql)?;
        let found = statement.query_map(params_from_iter(args), |r| {
            Ok(Runbook {
                id: r.get(0)?,
                shortcode: r.get(1)?,
                title: r.get(2)?,
                summary: r.get(3)?,
                form: r.get(4)?,
                topics: split(r.get(5)?),
                tags: split(r.get(6)?),
                creator: r.get(7)?,
                kind: r.get(8)?,
                saved_at: r.get(9)?,
                saved_exact: r.get(10)?,
                has_picture: r.get(11)?,
                groups: parse_ids(r.get(12)?),
            })
        })?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    /// The runbook of a post, if it has one.
    pub fn runbook(&self, post: i64) -> Result<Option<Runbook>> {
        if !self.has_runbooks()? {
            return Ok(None);
        }
        let wheres = ["p.id = CAST(? AS INTEGER)"];
        Ok(self.list("", &wheres, &[post.to_string()], "p.id")?.pop())
    }

    pub fn runbook_text(&self, post: i64) -> Result<Text> {
        let sql = "SELECT n.overview, n.runbook, n.repo_links, coalesce(e.transcript, ''), coalesce(e.ocr_text, '')
             FROM posts p JOIN notes n USING (shortcode) LEFT JOIN extractions e USING (shortcode) WHERE p.id = ?";
        let found = self.conn.query_row(sql, [post], |r| {
            let links: Option<String> = r.get(2)?;
            Ok(Text {
                overview: r.get(0)?,
                steps: r.get(1)?,
                links: serde_json::from_str(&links.unwrap_or_default()).unwrap_or_default(),
                transcript: r.get(3)?,
                on_screen: r.get(4)?,
            })
        });
        Ok(found.optional()?.ok_or("That post has no runbook.")?)
    }

    /// How many runbooks there are, and how many of them are in no folder.
    pub fn runbook_totals(&self) -> Result<(i64, i64)> {
        if !self.has_runbooks()? {
            return Ok((0, 0));
        }
        let count = |wheres: &str| {
            let sql =
                format!("SELECT count(*) FROM notes n JOIN posts p USING (shortcode) {wheres}");
            self.conn.query_row(&sql, [], |r| r.get(0))
        };
        Ok((count("")?, count(&format!("WHERE {UNSORTED}"))?))
    }

    /// Puts every runbook that is new here in the folder of its area and first topic. Each is filed only once, so one that
    /// the owner moved or took out stays as it is.
    pub fn file_runbooks(&mut self) -> Result<usize> {
        if !self.has_runbooks()? {
            return Ok(0);
        }
        // Asked first without a lock, because the page asks each time it loads.
        let no_post = "SELECT 1 FROM notes WHERE shortcode NOT IN (SELECT shortcode FROM posts)";
        let new = self
            .conn
            .prepare(&format!("SELECT 1 {UNFILED}"))?
            .exists([])?;
        if !new && !self.conn.prepare(no_post)?.exists([])? {
            return Ok(0);
        }
        let tx = self.conn.transaction()?;
        let (before, mut seen) = (group_rows(&tx)?, Vec::new());
        add_missing_posts(&tx)?;
        let unfiled: Vec<(i64, String, Option<String>)> = {
            let mut statement = tx.prepare(&format!(
                "SELECT p.id, n.area,
                 (SELECT value FROM note_topics t WHERE t.shortcode = n.shortcode ORDER BY t.rowid LIMIT 1) {UNFILED} ORDER BY p.id"
            ))?;
            let found = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?;
            found.collect::<rusqlite::Result<_>>()?
        };
        for (post, area, topic) in &unfiled {
            let (mut link, mut folder) = link(&tx, area, area, None)?;
            if let (Some(topic), Some(parent)) = (topic, folder) {
                let own = self::link(&tx, &format!("{area}/{topic}"), topic, Some(parent))?;
                (link, folder) = (own.0, own.1.or(folder));
            } else if let Some(topic) = topic {
                // The owner deleted the folder of the area, but may have kept the one of the topic.
                folder = known(&tx, &format!("{area}/{topic}"))?.and_then(|(_, folder)| folder);
            }
            tx.execute(
                "INSERT OR IGNORE INTO imported VALUES (?, ?)",
                [*post, link],
            )?;
            seen.push((*post, link));
            if let Some(folder) = folder {
                let sql = "INSERT OR IGNORE INTO membership VALUES (?, ?, 'import')";
                tx.execute(sql, [*post, folder])?;
            }
        }
        catch_up(&tx, &before, &seen)?;
        tx.commit()?;
        Ok(unfiled.len())
    }
}

const UNSORTED: &str = "p.id NOT IN (
    SELECT m.post_id FROM membership m JOIN groups g ON g.id = m.group_id WHERE g.section = 'runbooks')";

/// A reel can have a runbook without being in any imported export.
fn add_missing_posts(tx: &Transaction) -> Result<()> {
    tx.execute_batch(
        "INSERT INTO posts (shortcode, url, kind, creator, caption, hashtags, saved_at, saved_exact, duration)
         SELECT r.shortcode, r.url, 'video', coalesce(r.author, ''), coalesce(r.caption, ''), '',
           coalesce(unixepoch(r.saved_date), 0), 0, 0
         FROM reels r JOIN notes USING (shortcode) WHERE r.shortcode NOT IN (SELECT shortcode FROM posts);
         INSERT INTO posts_fts (rowid, caption, creator, hashtags)
         SELECT id, caption, creator, hashtags FROM posts WHERE id NOT IN (SELECT rowid FROM posts_fts);",
    )?;
    Ok(())
}

/// A link and the folder it feeds, which is `None` once the owner deleted that folder.
type Link = (i64, Option<i64>);

fn known(conn: &Connection, key: &str) -> Result<Option<Link>> {
    let sql = "SELECT id, group_id FROM folders WHERE section = 'runbooks' AND source_id = ?";
    Ok(conn
        .query_row(sql, [key], |r| Ok((r.get(0)?, r.get(1)?)))
        .optional()?)
}

/// The link of an area or topic. The first time, its folder is made inside `parent`, or found there by name.
fn link(tx: &Transaction, key: &str, word: &str, parent: Option<i64>) -> Result<Link> {
    if let Some(link) = known(tx, key)? {
        return Ok(link);
    }
    let name = title(word);
    let sql = "SELECT id FROM groups WHERE section = 'runbooks' AND parent_id IS ? AND name = ?";
    let there = tx
        .query_row(sql, params![parent, name], |r| r.get(0))
        .optional()?;
    let folder: i64 = match there {
        Some(id) => id,
        None => {
            let id = unused_group_id(tx)?;
            let sql =
                "INSERT INTO groups (id, name, parent_id, section) VALUES (?, ?, ?, 'runbooks')";
            tx.execute(sql, params![id, name, parent])?;
            id
        }
    };
    tx.execute(
        "INSERT INTO folders (name, source_id, group_id, section) VALUES (?, ?, ?, ?)",
        params![name, key, folder, Section::Runbooks.name()],
    )?;
    Ok((tx.last_insert_rowid(), Some(folder)))
}

/// `ai-adoption` becomes `AI adoption`.
fn title(word: &str) -> String {
    let words: Vec<String> = word
        .split(['-', '_'])
        .enumerate()
        .map(|(i, part)| match part {
            "ai" | "ux" | "ui" | "sdlc" | "api" | "sql" => part.to_uppercase(),
            _ if i > 0 => part.to_string(),
            _ => {
                let mut letters = part.chars();
                let first = letters.next().map(|c| c.to_uppercase().to_string());
                first.unwrap_or_default() + letters.as_str()
            }
        })
        .collect();
    words.join(" ")
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::db::Filter;
    use crate::{import, sample, test_dir};

    /// The tables of reel-runbooks, as far as this app reads them.
    const THEIRS: &str = "
        CREATE TABLE reels (shortcode TEXT PRIMARY KEY, url TEXT, author TEXT, caption TEXT, saved_date TEXT, status TEXT);
        CREATE TABLE extractions (shortcode TEXT PRIMARY KEY, transcript TEXT, ocr_text TEXT, thumbnail BLOB);
        CREATE TABLE notes (shortcode TEXT PRIMARY KEY, tool TEXT, title TEXT, summary TEXT, area TEXT, type TEXT,
          overview TEXT, runbook TEXT, repo_links TEXT, updated_at TEXT);
        CREATE TABLE note_topics (shortcode TEXT NOT NULL, value TEXT NOT NULL);
        CREATE TABLE note_tags (shortcode TEXT NOT NULL, value TEXT NOT NULL);
        CREATE VIRTUAL TABLE notes_fts USING fts5(shortcode UNINDEXED, title, summary, author, overview, runbook);";

    pub fn add(db: &Db, shortcode: &str, title: &str, area: &str, topics: &[&str], steps: &str) {
        let url = format!("https://www.instagram.com/reel/{shortcode}/");
        let c = &db.conn;
        c.execute(
            "INSERT INTO reels VALUES (?, ?, 'devsnacks', 'A caption', '2026-05-12', 'noted')",
            [shortcode, &url],
        )
        .unwrap();
        c.execute(
            "INSERT INTO extractions VALUES (?, 'Spoken words', 'Words on screen', NULL)",
            [shortcode],
        )
        .unwrap();
        c.execute(
            "INSERT INTO notes VALUES (?1, 'x', ?2, 'In short', ?3, 'guide', '- Why', ?4, '[\"https://example.com/repo\"]', '')",
            [shortcode, title, area, steps],
        )
        .unwrap();
        c.execute(
            "INSERT INTO notes_fts VALUES (?, ?, 'In short', 'devsnacks', '- Why', ?)",
            [shortcode, title, steps],
        )
        .unwrap();
        for topic in topics {
            c.execute("INSERT INTO note_topics VALUES (?, ?)", [shortcode, topic])
                .unwrap();
        }
        c.execute("INSERT INTO note_tags VALUES (?, 'reflog')", [shortcode])
            .unwrap();
    }

    pub fn tables(db: &Db) {
        db.conn.execute_batch(THEIRS).unwrap();
    }

    /// Two runbooks of posts in the library and one of a reel that is not.
    fn library(name: &str) -> Db {
        let dir = test_dir(name);
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        tables(&db);
        let posts = db.posts(&Filter::default()).unwrap();
        let steps = "### Tab: Find\n1. Run `git reflog`";
        add(
            &db,
            &posts[0].shortcode,
            "Undo a mistake",
            "coding",
            &["git", "tools"],
            steps,
        );
        add(
            &db,
            &posts[1].shortcode,
            "Adopt AI",
            "coding",
            &["ai-adoption"],
            "### Tab: Go\n1. Undo it, undo all, undo more",
        );
        add(
            &db,
            "NotSaved1",
            "Bleed a radiator",
            "home",
            &[],
            "### Tab: Go\n1. Turn it",
        );
        db
    }

    fn tree(db: &Db) -> Vec<(String, i64)> {
        let groups = db.groups(Section::Runbooks).unwrap();
        groups.into_iter().map(|g| (g.path, g.count)).collect()
    }

    fn folder(db: &Db, path: &str) -> i64 {
        let groups = db.groups(Section::Runbooks).unwrap();
        groups.iter().find(|g| g.path == path).unwrap().id
    }

    fn titles(found: Vec<Runbook>) -> Vec<String> {
        found.into_iter().map(|r| r.title).collect()
    }

    #[test]
    fn the_first_opening_files_every_runbook_by_area_and_first_topic() {
        let mut db = library("rb-first");
        let posts_before = db.groups(Section::Posts).unwrap().len();
        assert_eq!(db.file_runbooks().unwrap(), 3);
        let wanted = [
            ("Coding", 2),
            ("Coding / AI adoption", 1),
            ("Coding / Git", 1),
            ("Home", 1),
        ];
        assert_eq!(tree(&db), wanted.map(|(p, n)| (p.to_string(), n)));
        assert_eq!(db.runbook_totals().unwrap(), (3, 0));
        assert_eq!(db.runbooks("", None).unwrap().len(), 3);
        assert_eq!(db.groups(Section::Posts).unwrap().len(), posts_before);
        assert_eq!(db.file_runbooks().unwrap(), 0);
    }

    #[test]
    fn undoing_after_new_runbooks_equals_filing_them_after_the_undo() {
        let ready = |name: &str| {
            let mut db = library(name);
            db.file_runbooks().unwrap();
            let (git, home) = (folder(&db, "Coding / Git"), folder(&db, "Home"));
            db.rename_group(git, "Versions").unwrap();
            db.delete_group(home).unwrap();
            db
        };
        let new = |db: &mut Db| {
            add(db, "Later1", "Rebase", "coding", &["git"], "");
            add(db, "Later2", "Fix a tap", "home", &[], "");
            add(db, "Later3", "Prune roses", "garden", &["roses"], "");
            assert_eq!(db.file_runbooks().unwrap(), 3);
        };
        for steps in 1..=2 {
            let mut late = ready(&format!("rb-undo-late-{steps}"));
            new(&mut late);
            let mut early = ready(&format!("rb-undo-early-{steps}"));
            for _ in 0..steps {
                late.undo().unwrap();
                early.undo().unwrap();
            }
            new(&mut early);
            assert_eq!(tree(&late), tree(&early), "{steps} steps");
            assert!(tree(&late).contains(&("Garden / Roses".into(), 1)));
        }
    }

    #[test]
    fn a_new_runbook_follows_a_renamed_and_moved_folder() {
        let mut db = library("rb-follow");
        db.file_runbooks().unwrap();
        let (git, home) = (folder(&db, "Coding / Git"), folder(&db, "Home"));
        db.rename_group(git, "Versions").unwrap();
        db.move_group(git, Some(home)).unwrap();
        let filed = db.runbooks("", Some(Some(git))).unwrap()[0].id;
        db.place(&[filed], &[], &[git], false).unwrap();
        add(&db, "Later1", "Rebase", "coding", &["git"], "");
        assert_eq!(db.file_runbooks().unwrap(), 1);
        assert_eq!(
            titles(db.runbooks("", Some(Some(git))).unwrap()),
            ["Rebase"]
        );
        // The one that the owner took out is not filed again.
        assert_eq!(
            titles(db.runbooks("", Some(None)).unwrap()),
            ["Undo a mistake"]
        );
    }

    #[test]
    fn a_new_runbook_lands_in_the_tidied_folder() {
        let mut db = library("rb-tidy");
        db.file_runbooks().unwrap();
        let ids =
            ["Coding", "Coding / AI adoption", "Coding / Git", "Home"].map(|p| folder(&db, p));
        let tree_of = [("work", "Work", ""), ("code", "Versions", "work")];
        let homes: [(i64, &str, &[&str]); 4] = [
            (ids[0], "work", &[]),
            (ids[1], "work", &[]),
            (ids[2], "code", &[]),
            (ids[3], "work", &[]),
        ];
        db.start_plan(Section::Runbooks, "", None).unwrap();
        let plan = crate::tidy::tests::plan(&tree_of, &homes);
        db.save_plan(Section::Runbooks, "", &plan).unwrap();
        db.plan_state(Section::Runbooks, crate::tidy::State::Ready, None)
            .unwrap();
        let posts_before = db.groups(Section::Posts).unwrap().len();
        db.tidy(Section::Runbooks).unwrap();
        let tidied = [("Work", 3), ("Work / Versions", 1)];
        assert_eq!(tree(&db), tidied.map(|(p, n)| (p.to_string(), n)));
        add(&db, "Later1", "Rebase", "coding", &["git"], "");
        add(&db, "Later2", "Fix a tap", "home", &[], "");
        add(
            &db,
            "Later3",
            "Pick a model",
            "coding",
            &["ai-adoption"],
            "",
        );
        assert_eq!(db.file_runbooks().unwrap(), 3);
        let grown = [("Work", 6), ("Work / Versions", 2)];
        assert_eq!(tree(&db), grown.map(|(p, n)| (p.to_string(), n)));
        assert_eq!(db.groups(Section::Posts).unwrap().len(), posts_before);
        // Undo brings the former folders back, with the new runbooks where they would have gone.
        db.undo().unwrap();
        let back = [
            ("Coding", 4),
            ("Coding / AI adoption", 2),
            ("Coding / Git", 2),
            ("Home", 2),
        ];
        assert_eq!(tree(&db), back.map(|(p, n)| (p.to_string(), n)));
    }

    #[test]
    fn a_plan_for_runbooks_is_made_from_their_titles_and_topics() {
        let mut db = library("rb-subjects");
        db.file_runbooks().unwrap();
        let id = db
            .runbooks("", Some(Some(folder(&db, "Coding / Git"))))
            .unwrap()[0]
            .id;
        let own = &db.subjects(Section::Runbooks).unwrap()[&id];
        assert_eq!(own.caption, "Undo a mistake\nIn short");
        assert_eq!(own.hashtags, "git tools");
        let post = &db.subjects(Section::Posts).unwrap()[&id];
        assert_eq!(post.caption, db.post(id).unwrap().caption);
    }

    #[test]
    fn a_deleted_folder_does_not_come_back() {
        let mut db = library("rb-deleted");
        db.file_runbooks().unwrap();
        db.delete_group(folder(&db, "Coding / Git")).unwrap();
        db.delete_group(folder(&db, "Home")).unwrap();
        add(&db, "Later1", "Rebase", "coding", &["git"], "");
        add(&db, "Later2", "Fix a tap", "home", &["plumbing"], "");
        db.file_runbooks().unwrap();
        let wanted = [("Coding", 2), ("Coding / AI adoption", 1)];
        assert_eq!(tree(&db), wanted.map(|(p, n)| (p.to_string(), n)));
        assert_eq!(db.runbooks("", Some(None)).unwrap().len(), 3);
    }

    #[test]
    fn filing_a_runbook_leaves_its_post_where_it_is() {
        let mut db = library("rb-apart");
        db.file_runbooks().unwrap();
        let runbook = db.runbooks("reflog", None).unwrap()[0].id;
        let before = db.post(runbook).unwrap().groups;
        let unsorted = |db: &Db| {
            let filter = Filter {
                group: Some(None),
                ..Filter::default()
            };
            db.posts(&filter).unwrap().len()
        };
        let loose = unsorted(&db);
        let home = folder(&db, "Home");
        db.place(&[runbook], &[home], &[], true).unwrap();
        assert_eq!(db.undo_label().unwrap().unwrap(), "Moved 1 runbook");
        assert_eq!(db.runbook(runbook).unwrap().unwrap().groups, [home]);
        assert_eq!(db.post(runbook).unwrap().groups, before);
        assert_eq!(unsorted(&db), loose);
        // The other way round, and the same name in both sections.
        let own = db.create_group("Home", None, Section::Posts).unwrap();
        db.place(&[runbook], &[own], &[], true).unwrap();
        assert_eq!(db.runbook(runbook).unwrap().unwrap().groups, [home]);
        assert!(db.move_group(own, Some(home)).is_err());
        assert!(db.merge_groups(home, own).is_err());
        assert!(db.combine_groups(own, home).is_err());
        db.undo().unwrap();
        db.undo().unwrap();
        db.undo().unwrap();
        assert_eq!(tree(&db).len(), 4);
        assert_eq!(db.post(runbook).unwrap().groups, before);
    }

    #[test]
    fn searches_the_steps_and_puts_the_best_match_first() {
        let db = library("rb-search");
        assert_eq!(
            titles(db.runbooks("git reflog", None).unwrap()),
            ["Undo a mistake"]
        );
        // The older one says it more often.
        assert_eq!(
            titles(db.runbooks("undo", None).unwrap()),
            ["Adopt AI", "Undo a mistake"]
        );
        assert_eq!(
            titles(db.runbooks("radiat", None).unwrap()).len(),
            0,
            "its post is not made yet"
        );
        assert_eq!(db.runbooks("\" OR *", None).unwrap().len(), 0);
    }

    #[test]
    fn searches_tags_and_topics_too() {
        let db = library("rb-search-tags");
        let find = |words: &str| titles(db.runbooks(words, None).unwrap());
        assert_eq!(find("adoption"), ["Adopt AI"], "a word inside a topic");
        assert_eq!(find("ai-adopt"), ["Adopt AI"]);
        assert_eq!(find("Tools"), ["Undo a mistake"]);
        assert_eq!(
            find("mistake tools"),
            ["Undo a mistake"],
            "one word in each"
        );
        assert!(find("adopt tools").is_empty(), "words of two runbooks");
        assert!(find("option").is_empty(), "the middle of a word");
        // Both have the tag. The one that also has it in its text comes first.
        assert_eq!(find("reflog"), ["Undo a mistake", "Adopt AI"]);
        for odd in ["%", "_", "'", "\"", "- -"] {
            db.runbooks(odd, None).unwrap();
        }
    }

    #[test]
    fn a_search_stays_in_its_folder_and_ignores_loose_signs() {
        let mut db = library("rb-search-folder");
        db.file_runbooks().unwrap();
        let git = folder(&db, "Coding / Git");
        let find = |db: &Db, words: &str, group| titles(db.runbooks(words, group).unwrap());
        assert_eq!(find(&db, "undo", Some(Some(git))), ["Undo a mistake"]);
        assert_eq!(
            find(&db, "tools reflog", Some(Some(git))),
            ["Undo a mistake"]
        );
        assert!(find(&db, "adoption", Some(Some(git))).is_empty());
        assert!(find(&db, "reflog", Some(None)).is_empty());
        let id = db.runbooks("reflog", None).unwrap()[0].id;
        db.place(&[id], &[], &[git], false).unwrap();
        assert_eq!(find(&db, "reflog", Some(None)), ["Undo a mistake"]);
        assert_eq!(find(&db, "undo & mistake", None), ["Undo a mistake"]);
        assert_eq!(find(&db, "#tools, - mistake", None), ["Undo a mistake"]);
        assert!(find(&db, "&", None).is_empty());
    }

    #[test]
    fn reads_the_text_of_a_runbook() {
        let db = library("rb-text");
        let found = db.runbooks("reflog", None).unwrap().remove(0);
        assert_eq!(found.topics, ["git", "tools"]);
        assert_eq!(found.tags, ["reflog"]);
        let text = db.runbook_text(found.id).unwrap();
        assert_eq!(text.steps, "### Tab: Find\n1. Run `git reflog`");
        assert_eq!(text.links, ["https://example.com/repo"]);
        assert_eq!(
            (&*text.transcript, &*text.on_screen),
            ("Spoken words", "Words on screen")
        );
        let other = db.posts(&Filter::default()).unwrap()[5].id;
        assert!(db.runbook(other).unwrap().is_none());
        assert!(db.runbook_text(other).is_err());
    }

    #[test]
    fn a_library_without_the_other_tool_has_no_runbooks() {
        let dir = test_dir("rb-none");
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        assert_eq!(db.file_runbooks().unwrap(), 0);
        assert!(db.runbooks("x", None).unwrap().is_empty());
        assert_eq!(db.runbook_totals().unwrap(), (0, 0));
        assert!(db.runbook(1).unwrap().is_none());
    }
}
