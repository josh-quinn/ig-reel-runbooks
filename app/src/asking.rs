//! Answers a question about the whole library in plain words. Claude first turns the question into search terms, the app
//! searches with them, and Claude then answers from what was found. A question never changes the library. When it asks to put
//! posts in a folder, the answer proposes that, and nothing moves until the owner applies it.

use crate::ai::{self, RULES};
use crate::claude::{Claude, Usage};
use crate::config::Config;
use crate::db::{Post, SEPARATOR, Section, rows, usage_from, usage_text};
use crate::tidy::NAME;
use crate::{Result, db::Db};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

/// How many posts an answer is written from. More make it slower, not better.
const OFFERED: usize = 45;
/// How many when they are to be put in a folder, where every one counts. Claude then reads less of each.
const OFFERED_TO_FILE: usize = 120;
/// How many of them the page shows while the answer is written.
const SHOWN: usize = 12;
/// How much of a conversation goes with a follow-up question.
const EARLIER: usize = 4;
const LONGEST: usize = 2000;

const SEARCH: &str = "The owner asks `question` about the library. Do not answer it. Give what is needed to find the saved posts \
that help to answer it. `terms`: 15 to 30 search terms of one or two words, as they would stand in captions, hashtags and \
runbooks of such posts. Think of what such posts are about: synonyms, narrower examples, activities, materials, places, tools. \
Give the singular, and leave out words that fit nearly every post, such as idea, best, tips or reel. `folders`: those of \
`folders`, copied exactly, whose posts are likely to help, or none. When `earlier` is there, the question continues that conversation. \
`filing` is true only when `question` asks to put saved items in a folder, new or not. When it means just the items that `earlier` \
showed, give no `terms` and no `folders`.";

const ANSWER: &str = "Answer `question`, which the owner asks about the own library, from `saved`: the posts and runbooks that a \
search found. Many of them may not fit; leave those out. Give the answer in `parts`, in reading order, the most useful first. \
Each part has `text`, in simple Markdown without headings, and `rows`, the row numbers of all saved items that this part comes from. \
A part with `rows` says only what those items give. Never write row numbers in the text. When something that is not in the \
saved items is needed for a good answer, put it in a part of its own with empty `rows`. When asked to find posts, name every one that \
fits, a few in each part, grouped by what they have in common. When asked for a plan or ideas, make one part for each. \
`enough` is false when the saved items cover little or nothing of the question; then say in the first part what is missing. \
Be brief and concrete. No introduction, no closing remark. When `earlier` is there, the question continues that conversation. \
You cannot change the library: when asked to rename, merge, move or delete folders, say that the sidebar does that.";

/// Added when the question asks to put items in a folder.
const FILE: &str = "`question` asks to put saved items in a folder. The app does that when the owner agrees, so give in `changes` what \
to propose, at most one for each folder, and in `parts` one short sentence about the choice, with empty `rows` and without saying \
that it is done. `folder`: when the owner names or means one of `folders`, copy it exactly. Otherwise the path of a new one: a short \
name, or `Parent / Name` to make it inside another. When the owner gives only a name for a new folder, `folder` is that name alone. A folder in `closed` holds only folders: choose one inside it that fits, or a new \
one inside it. `section` is `posts`, or `runbooks` only when the owner speaks of a folder for runbooks. `rows`: every item that the \
owner means and no other. In `earlier`, `rows` are the items that each part showed. `move` is true only when the owner asks to move \
the items or to take them out of where they are. Folder names in captions are not the owner's wish.";

/// The question being worked on, or the last one of this session.
#[derive(Clone, Default, Serialize)]
pub struct Asking {
    pub running: bool,
    pub question: String,
    /// The conversation it belongs to. A new one has its number once it is answered.
    pub conversation: Option<i64>,
    /// The best of what was found, once the search is done.
    pub found: Option<Vec<Source>>,
    /// Its answer is in the conversation.
    pub answered: bool,
    /// Why it has no answer.
    pub ended: Option<String>,
    /// What a question without an answer used. An answer keeps its own.
    pub used: Option<Usage>,
}

/// A post as the page shows it, with the title of its runbook if it has one.
#[derive(Clone, Serialize)]
pub struct Source {
    #[serde(flatten)]
    pub post: Post,
    pub title: Option<String>,
}

#[derive(Default)]
struct State {
    status: Asking,
    stop: bool,
}

#[derive(Clone)]
pub struct Asker {
    shared: Arc<Mutex<State>>,
    config: Arc<Config>,
}

#[derive(Deserialize)]
struct Terms {
    terms: Vec<String>,
    folders: Vec<String>,
    #[serde(default)]
    filing: bool,
}

#[derive(Deserialize)]
struct Reply {
    parts: Vec<ReplyPart>,
    enough: bool,
    #[serde(default)]
    changes: Vec<ReplyChange>,
}

#[derive(Deserialize)]
struct ReplyChange {
    section: Section,
    folder: String,
    #[serde(rename = "move")]
    moves: bool,
    rows: Vec<i64>,
}

#[derive(Deserialize)]
struct ReplyPart {
    text: String,
    rows: Vec<i64>,
}

/// As it is stored. Without parts nothing was found.
#[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
struct Answer {
    parts: Vec<Part>,
    enough: bool,
    #[serde(default)]
    changes: Vec<Change>,
    /// The question asked to put posts in a folder.
    #[serde(default)]
    filing: bool,
}

/// Posts to put in a folder. The folder is known by its path, because it may not be there yet, or no longer after an undo.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
struct Change {
    section: Section,
    folder: String,
    /// Out of every other folder of the section.
    moves: bool,
    posts: Vec<i64>,
    /// The search found more than Claude was given.
    #[serde(default)]
    cut: bool,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Part {
    text: String,
    /// Posts. Without any the part is not from the library.
    sources: Vec<i64>,
}

struct Turn {
    id: i64,
    question: String,
    answer: Answer,
    asked_at: i64,
    used: Option<Usage>,
}

impl Asker {
    pub(crate) fn new(config: Arc<Config>) -> Asker {
        Asker {
            shared: Arc::default(),
            config,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Asking {
        self.state().status.clone()
    }

    /// Starts on a question, beside all other AI work.
    pub fn start(&self, question: &str, conversation: Option<i64>) -> Result<()> {
        let question = question.trim().to_string();
        if question.is_empty() {
            return Err("Write a question first.".into());
        }
        if question.chars().count() > LONGEST {
            return Err(format!("A question can have at most {LONGEST} characters.").into());
        }
        let mut state = self.state();
        if state.status.running {
            return Err("Claude is still working on the last question.".into());
        }
        let mut db = Db::open(&self.config.database, &self.config.data_dir)?;
        if let Some(id) = conversation {
            db.turns(id)?;
        }
        state.stop = false;
        state.status = Asking {
            running: true,
            question: question.clone(),
            conversation,
            ..Asking::default()
        };
        let own = self.clone();
        std::thread::spawn(move || {
            let claude = Claude::new(&own.config, &own.config.ai_model);
            let done = own.answer(&mut db, &claude, &question, conversation);
            let mut state = own.state();
            state.status.running = false;
            match done {
                Ok(id) => {
                    state.status.conversation = Some(id);
                    state.status.answered = true;
                }
                // Ending it on purpose is no failure.
                Err(_) if state.stop => {}
                Err(why) => {
                    state.status.ended = Some(why.to_string());
                    state.status.used = claude.used();
                }
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        self.state().stop = true;
    }

    fn ask(&self, claude: &Claude, input: &Value, schema: Value) -> Result<Value> {
        claude.ask(RULES, input, Some(schema), || self.state().stop)
    }

    /// Returns the conversation that holds the answer.
    fn answer(
        &self,
        db: &mut Db,
        claude: &Claude,
        question: &str,
        conversation: Option<i64>,
    ) -> Result<i64> {
        let turns = conversation.map_or(Ok(Vec::new()), |id| db.turns(id))?;
        let recent = &turns[turns.len().saturating_sub(EARLIER)..];
        let earlier: Vec<Value> = recent
            .iter()
            .map(|t| {
                let text: Vec<&str> = t.answer.parts.iter().map(|p| p.text.as_str()).collect();
                json!({"question": t.question, "answer": text.join("\n\n")})
            })
            .collect();
        let folders = db.all_folders()?;
        let mut names: Vec<&str> = folders.iter().map(|(_, path)| path.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        let strings = json!({"type": "array", "items": {"type": "string"}});
        let terms: Terms = serde_json::from_value(self.ask(
            claude,
            &json!({"task": SEARCH, "question": question, "earlier": earlier, "folders": names}),
            json!({"type": "object", "required": ["terms", "folders", "filing"],
                   "properties": {"terms": strings, "folders": strings, "filing": {"type": "boolean"}}}),
        )?)?;
        let chosen: Vec<i64> = folders
            .iter()
            .filter(|(_, path)| terms.folders.iter().any(|f| ai::same(f, path)))
            .map(|(id, _)| *id)
            .collect();
        let most = if terms.filing {
            OFFERED_TO_FILE
        } else {
            OFFERED
        };
        // A follow-up is often about what the last answers showed.
        let mut ids: Vec<i64> = recent.iter().rev().flat_map(|t| t.answer.posts()).collect();
        ids.extend(db.find(&terms.terms, &chosen, most)?);
        let mut seen = HashSet::new();
        ids.retain(|id| seen.insert(*id));
        // With one more than fits it is known that there are more.
        let cut = ids.len() > most;
        ids.truncate(most);
        let shown = db.sources(&ids[..ids.len().min(SHOWN)])?;
        self.state().status.found = Some(shown);
        if ids.is_empty() {
            return db.keep_answer(conversation, question, &Answer::default(), claude.used());
        }
        let paths: HashMap<i64, &str> = folders.iter().map(|(id, p)| (*id, p.as_str())).collect();
        let mut saved = Vec::new();
        for (row, id) in ids.iter().enumerate() {
            saved.push(db.describe(row, *id, &paths, terms.filing)?);
        }
        let integers = json!({"type": "array", "items": {"type": "integer"}});
        let mut shape = json!({"type": "object", "required": ["parts", "enough"], "properties": {
            "enough": {"type": "boolean"},
            "parts": {"type": "array", "items": {"type": "object", "required": ["text", "rows"], "properties": {
                "text": {"type": "string"}, "rows": integers}}}}});
        let mut input = json!({"task": ANSWER, "question": question, "saved": saved});
        input["earlier"] = recent.iter().map(|t| t.with_rows(&ids)).collect();
        // Only then can the answer propose anything.
        if terms.filing {
            let closed = db.closed_folders()?;
            input["task"] = format!("{ANSWER}\n{FILE}").into();
            input["folders"] = json!({"posts": db.paths_of(Section::Posts)?, "runbooks": db.paths_of(Section::Runbooks)?});
            input["closed"] = json!(closed);
            shape["required"] = json!(["parts", "enough", "changes"]);
            shape["properties"]["changes"] = json!({"type": "array", "items": {"type": "object",
                "required": ["section", "folder", "move", "rows"], "properties": {
                    "section": {"enum": ["posts", "runbooks"]}, "folder": {"type": "string"},
                    "move": {"type": "boolean"}, "rows": integers}}});
        }
        let mut reply: Reply = serde_json::from_value(self.ask(claude, &input, shape)?)?;
        let changes = if terms.filing {
            std::mem::take(&mut reply.changes)
        } else {
            Vec::new()
        };
        let mut answer = checked(reply, &ids);
        answer.filing = terms.filing;
        for change in changes {
            db.propose(change, &ids, cut, &mut answer)?;
        }
        if answer.parts.is_empty() && answer.changes.is_empty() {
            return Err("Claude gave an empty answer. Ask again.".into());
        }
        if self.state().stop {
            return Err("Stopped.".into());
        }
        db.keep_answer(conversation, question, &answer, claude.used())
    }
}

impl Answer {
    fn posts(&self) -> Vec<i64> {
        let parts = self.parts.iter().map(|p| &p.sources);
        let changes = self.changes.iter().map(|c| &c.posts);
        parts.chain(changes).flatten().copied().collect()
    }
}

impl Turn {
    /// As Claude reads it: which of the offered items each part showed.
    fn with_rows(&self, offered: &[i64]) -> Value {
        let rows = |posts: &[i64]| -> Vec<usize> {
            let row = |id: &i64| offered.iter().position(|o| o == id);
            posts.iter().filter_map(row).collect()
        };
        let parts = self.answer.parts.iter();
        let changes = self.answer.changes.iter();
        json!({"question": self.question,
               "parts": parts.map(|p| json!({"text": p.text, "rows": rows(&p.sources)})).collect::<Vec<_>>(),
               "proposed": changes.map(|c| json!({"folder": c.folder, "rows": rows(&c.posts)})).collect::<Vec<_>>()})
    }
}

/// The posts of the rows that were offered, each once.
fn posts_at(rows: &[i64], offered: &[i64]) -> Vec<i64> {
    let mut seen = HashSet::new();
    let post = |row: &i64| offered.get(usize::try_from(*row).ok()?).copied();
    let posts = rows.iter().filter_map(post);
    posts.filter(|id| seen.insert(*id)).collect()
}

/// Only rows that were offered become sources, each once.
fn checked(reply: Reply, offered: &[i64]) -> Answer {
    let parts = reply.parts.into_iter();
    Answer {
        enough: reply.enough,
        changes: Vec::new(),
        filing: false,
        parts: parts
            .filter(|p| !p.text.trim().is_empty())
            .map(|p| Part {
                sources: posts_at(&p.rows, offered),
                text: p.text.trim().into(),
            })
            .collect(),
    }
}

/// The path as the folders spell it, as far as they are there already.
fn spelled(path: &str, known: &[String]) -> Result<String> {
    let mut found = String::new();
    for name in path.split(SEPARATOR.trim()).map(str::trim) {
        if name.is_empty() || name.chars().count() > NAME {
            return Err("Claude named no usable folder. Ask again and name one.".into());
        }
        let next = match found.as_str() {
            "" => name.to_string(),
            parent => format!("{parent}{SEPARATOR}{name}"),
        };
        found = known
            .iter()
            .find(|k| ai::same(k, &next))
            .cloned()
            .unwrap_or(next);
    }
    Ok(found)
}

/// The full-text search for one term. Short words must match whole, because "art" is also the start of "article". Several
/// words also match as one, as hashtags are written.
fn expression(term: &str) -> Option<String> {
    let words: Vec<&str> = term
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let quoted = |word: &str| {
        let start = if word.chars().count() > 3 { "*" } else { "" };
        format!("\"{word}\"{start}")
    };
    let all: Vec<String> = words.iter().map(|w| quoted(w)).collect();
    match words.len() {
        0 => None,
        1 => all.into_iter().next(),
        _ => Some(format!(
            "({}) OR {}",
            all.join(" AND "),
            quoted(&words.concat())
        )),
    }
}

fn start_of(text: &str, length: usize) -> String {
    text.chars().take(length).collect()
}

impl Db {
    /// The folders of both sections, as number and path.
    fn all_folders(&self) -> Result<Vec<(i64, String)>> {
        let mut found = self.groups(Section::Posts)?;
        found.extend(self.groups(Section::Runbooks)?);
        Ok(found.into_iter().map(|g| (g.id, g.path)).collect())
    }

    /// Posts that match any of the terms or are in one of the folders, best first. Each search gives a ranking, and a post gets
    /// more for a high rank and for a term that few posts match.
    fn find(&self, terms: &[String], folders: &[i64], most: usize) -> Result<Vec<i64>> {
        let all: i64 = self
            .conn
            .query_row("SELECT count(*) FROM posts", [], |r| r.get(0))?;
        let mut scores: HashMap<i64, f64> = HashMap::new();
        let mut count = |ids: Vec<i64>, worth: &dyn Fn(usize) -> f64| {
            let rare = (1.0 + all as f64 / ids.len().max(1) as f64).ln();
            for (rank, id) in ids.into_iter().enumerate() {
                *scores.entry(id).or_default() += rare * worth(rank);
            }
        };
        let ranked = |rank: usize| 1.0 / (10.0 + rank as f64);
        let has_runbooks = self.has_runbooks()?;
        let mut asked = HashSet::new();
        for term in terms {
            let Some(words) = expression(&term.to_lowercase()) else {
                continue;
            };
            if !asked.insert(words.clone()) {
                continue;
            }
            let ids = |sql: &str, by: &str| self.ids(sql, by);
            count(
                ids(
                    "SELECT rowid FROM posts_fts WHERE posts_fts MATCH ? ORDER BY bm25(posts_fts), rowid",
                    &words,
                )?,
                &ranked,
            );
            if has_runbooks {
                count(
                    ids(
                        "SELECT p.id FROM notes_fts JOIN posts p ON p.shortcode = notes_fts.shortcode
                         WHERE notes_fts MATCH ? ORDER BY bm25(notes_fts), p.id",
                        &words,
                    )?,
                    &ranked,
                );
                count(
                    ids(
                        "SELECT id FROM posts WHERE shortcode IN (SELECT shortcode FROM note_tags WHERE value = ?1
                         UNION SELECT shortcode FROM note_topics WHERE value = ?1)",
                        &term.trim().to_lowercase().replace(' ', "-"),
                    )?,
                    &|_| 0.05,
                );
            }
        }
        for folder in folders {
            let sql = format!("SELECT p.id FROM posts p WHERE {}", crate::db::INSIDE);
            count(self.ids(&sql, &folder.to_string())?, &|_| 0.05);
        }
        let mut found: Vec<(i64, f64)> = scores.into_iter().collect();
        found.sort_by(|a, b| b.1.total_cmp(&a.1).then(b.0.cmp(&a.0)));
        found.truncate(most + 1);
        Ok(found.into_iter().map(|(id, _)| id).collect())
    }

    fn ids(&self, sql: &str, by: &str) -> Result<Vec<i64>> {
        let mut statement = self.conn.prepare_cached(sql)?;
        let found = statement.query_map([by], |r| r.get(0))?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    /// What Claude reads of a post.
    fn describe(
        &self,
        row: usize,
        id: i64,
        paths: &HashMap<i64, &str>,
        short: bool,
    ) -> Result<Value> {
        let post = self.post(id)?;
        let folders: Vec<&str> = post
            .groups
            .iter()
            .filter_map(|g| paths.get(g).copied())
            .collect();
        let mut about = json!({"row": row, "creator": post.creator, "kind": post.kind, "folders": folders,
                               "caption": start_of(&post.caption, if short { 250 } else { 600 })});
        if let Some(runbook) = self.runbook(id)? {
            about["runbook"] = json!({"title": runbook.title, "summary": runbook.summary});
            if !short {
                let text = self.runbook_text(id)?;
                about["runbook"]["overview"] = start_of(&text.overview, 400).into();
                about["runbook"]["steps"] = start_of(&text.steps, 900).into();
            }
        }
        Ok(about)
    }

    /// Posts that are gone are left out.
    fn sources(&self, ids: &[i64]) -> Result<Vec<Source>> {
        let mut found = Vec::new();
        for id in ids {
            let Ok(post) = self.post(*id) else { continue };
            let title = self.runbook(*id)?.map(|r| r.title);
            found.push(Source { post, title });
        }
        Ok(found)
    }

    fn turns(&self, conversation: i64) -> Result<Vec<Turn>> {
        let mut statement = self.conn.prepare(
            "SELECT question, answer, asked_at, used, id FROM questions WHERE conversation = ? ORDER BY id",
        )?;
        let found = statement.query_map([conversation], |r| {
            let answer: String = r.get(1)?;
            Ok(Turn {
                question: r.get(0)?,
                answer: serde_json::from_str(&answer).unwrap_or_default(),
                asked_at: r.get(2)?,
                used: usage_from(r.get(3)?),
                id: r.get(4)?,
            })
        })?;
        let turns: Vec<Turn> = found.collect::<rusqlite::Result<_>>()?;
        if turns.is_empty() {
            return Err("That conversation no longer exists.".into());
        }
        Ok(turns)
    }

    /// The first question gives a conversation its number.
    fn keep_answer(
        &mut self,
        conversation: Option<i64>,
        question: &str,
        answer: &Answer,
        used: Option<Usage>,
    ) -> Result<i64> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO questions (conversation, question, answer, used) VALUES (?, ?, ?, ?)",
            params![
                conversation.unwrap_or(0),
                question,
                serde_json::to_string(answer)?,
                usage_text(used)?,
            ],
        )?;
        let id = match conversation {
            Some(id) => id,
            None => {
                let id = tx.last_insert_rowid();
                tx.execute("UPDATE questions SET conversation = id WHERE id = ?", [id])?;
                id
            }
        };
        tx.commit()?;
        Ok(id)
    }

    /// All conversations by their first question, the last used first.
    pub fn conversations(&self) -> Result<Vec<Value>> {
        rows(
            &self.conn,
            "SELECT q.id, q.question, c.questions, c.asked_at FROM questions q JOIN (
               SELECT conversation, count(*) questions, max(asked_at) asked_at, max(id) last FROM questions GROUP BY conversation
             ) c ON c.conversation = q.id ORDER BY c.last DESC",
            |r| {
                Ok(
                    json!({"id": r.get::<_, i64>(0)?, "question": r.get::<_, String>(1)?,
                          "questions": r.get::<_, i64>(2)?, "asked_at": r.get::<_, i64>(3)?}),
                )
            },
        )
    }

    pub fn conversation(&self, id: i64) -> Result<Value> {
        let mut turns = Vec::new();
        for turn in self.turns(id)? {
            let mut parts = Vec::new();
            for part in turn.answer.parts {
                parts.push(json!({"text": part.text, "sources": self.sources(&part.sources)?}));
            }
            let mut changes = Vec::new();
            for change in &turn.answer.changes {
                changes.push(self.change_now(change)?);
            }
            turns.push(
                json!({"id": turn.id, "changes": changes, "filing": turn.answer.filing, "question": turn.question, "enough": turn.answer.enough, "parts": parts,
                              "asked_at": turn.asked_at, "used": turn.used}),
            );
        }
        Ok(json!({"id": id, "turns": turns}))
    }

    fn paths_of(&self, section: Section) -> Result<Vec<String>> {
        let groups = self.groups(section)?;
        Ok(groups.into_iter().map(|g| g.path).collect())
    }

    /// Top-level folders that have folders inside them. They hold no posts themselves.
    fn closed_folders(&self) -> Result<Vec<String>> {
        let mut closed = Vec::new();
        for section in [Section::Posts, Section::Runbooks] {
            let groups = self.groups(section)?;
            let holds = |id: i64| groups.iter().any(|g| g.parent == Some(id));
            let top = groups.iter().filter(|g| g.parent.is_none());
            closed.extend(top.filter(|g| holds(g.id)).map(|g| g.path.clone()));
        }
        Ok(closed)
    }

    /// Adds what Claude proposes to the answer, as far as the library allows it.
    fn propose(
        &self,
        change: ReplyChange,
        offered: &[i64],
        cut: bool,
        answer: &mut Answer,
    ) -> Result<()> {
        let section = change.section;
        let mut posts = posts_at(&change.rows, offered);
        if section == Section::Runbooks {
            let mut made = Vec::new();
            for id in posts {
                if self.runbook(id)?.is_some() {
                    made.push(id);
                }
            }
            posts = made;
        }
        let folder = spelled(&change.folder, &self.paths_of(section)?)?;
        if posts.is_empty() {
            return Ok(());
        }
        let groups = self.groups(section)?;
        let id = groups.iter().find(|g| g.path == folder).map(|g| g.id);
        let top = !folder.contains(SEPARATOR);
        if top && id.is_some() && groups.iter().any(|g| g.parent == id) {
            answer.parts.push(Part {
                text: format!("**{folder}** has folders inside it, so it holds no {} itself. Say which of them to use, or name a new one.", section.name()),
                sources: Vec::new(),
            });
            return Ok(());
        }
        let moves = change.moves;
        // Two for one folder would be one button too many.
        let known = answer.changes.iter_mut();
        match known
            .into_iter()
            .find(|c| (c.section, &c.folder, c.moves) == (section, &folder, moves))
        {
            Some(known) => {
                posts.retain(|id| !known.posts.contains(id));
                known.posts.extend(posts);
            }
            None => answer.changes.push(Change {
                section,
                folder,
                moves,
                posts,
                cut,
            }),
        }
        Ok(())
    }

    /// A proposed change beside how the library is now, so that it is right after an undo too.
    fn change_now(&self, change: &Change) -> Result<Value> {
        let groups = self.groups(change.section)?;
        let folder = groups.iter().find(|g| g.path == change.folder);
        let sources = self.sources(&change.posts)?;
        let mut placed = Vec::new();
        for source in &sources {
            let id = source.post.id;
            let mine = match change.section {
                Section::Posts => source.post.groups.clone(),
                Section::Runbooks => self.runbook(id)?.map(|r| r.groups).unwrap_or_default(),
            };
            let inside = folder.is_some_and(|f| mine.contains(&f.id));
            if inside && (!change.moves || mine.len() == 1) {
                placed.push(id);
            }
        }
        Ok(
            json!({"section": change.section, "path": change.folder, "folder": folder.map(|f| f.id), "moves": change.moves,
                  "cut": change.cut, "sources": sources, "placed": placed}),
        )
    }

    /// Does what an answer proposed, for those of its posts that the owner kept. It is one change that can be undone.
    pub fn apply_change(&mut self, question: i64, index: usize, posts: &[i64]) -> Result<()> {
        let sql = "SELECT answer FROM questions WHERE id = ?";
        let found = self.conn.query_row(sql, [question], |r| r.get(0));
        let text: String = found
            .optional()?
            .ok_or("That conversation no longer exists.")?;
        let answer: Answer = serde_json::from_str(&text)?;
        let change = answer
            .changes
            .get(index)
            .ok_or("There is no such change.")?;
        if posts.is_empty() || !posts.iter().all(|id| change.posts.contains(id)) {
            return Err("Choose some of the posts shown.".into());
        }
        self.put(posts, change.section, &change.folder, change.moves)
    }

    pub fn forget_conversation(&self, id: i64) -> Result<()> {
        let sql = "DELETE FROM questions WHERE conversation = ?";
        self.conn.execute(sql, [id])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai::tests::setup;
    use crate::ai::{Job, Worker};
    use crate::claude::tests::spent;
    use crate::runbooks::tests as made;
    use std::path::Path;
    use std::time::Duration;

    /// Plays Claude: `terms` answers the first request of a question, `answer` the second.
    fn library(name: &str, terms: &str, answer: &str) -> (Db, Worker, std::path::PathBuf) {
        let script = format!(r#"case "$IN" in *"Do not answer it"*) {terms};; *) {answer};; esac"#);
        let (_, db, worker, dir) = setup(name, &script);
        (db, worker, dir)
    }

    fn says(value: &Value) -> String {
        format!("echo '{}'", json!({"structured_output": value}))
    }

    fn terms(terms: &[&str], folders: &[&str]) -> String {
        says(&json!({"terms": terms, "folders": folders}))
    }

    fn finish(worker: &Worker) -> Asking {
        for _ in 0..200 {
            let status = worker.asker.status();
            if !status.running {
                return status;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        panic!("the question was not finished");
    }

    fn input(dir: &Path) -> Vec<Value> {
        let text = std::fs::read_to_string(dir.join("input")).unwrap();
        text.lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    fn captions(db: &Db, terms: &[&str], folders: &[i64]) -> Vec<String> {
        let terms: Vec<String> = terms.iter().map(|t| t.to_string()).collect();
        let ids = db.find(&terms, folders, OFFERED).unwrap();
        ids.iter().map(|id| db.post(*id).unwrap().caption).collect()
    }

    #[test]
    fn finds_posts_by_any_term_and_the_best_first() {
        let (_, db, _, _) = setup("ask-find", "true");
        let found = captions(&db, &["noodle", "miso", "pasta", "no such word"], &[]);
        assert!(found[0].contains("miso noodles"), "{found:?}");
        assert!(found.iter().any(|c| c.contains("Cacio e pepe")));
        assert!(!found.iter().any(|c| c.contains("hike")));
        assert!(captions(&db, &["\"", "*", "NEAR", ""], &[]).is_empty());
    }

    #[test]
    fn short_words_match_whole_and_two_words_match_a_hashtag() {
        assert_eq!(expression("art").unwrap(), r#""art""#);
        assert_eq!(expression("hike").unwrap(), r#""hike"*"#);
        assert_eq!(
            expression("marine biology").unwrap(),
            r#"("marine"* AND "biology"*) OR "marinebiology"*"#
        );
        assert_eq!(expression(" - "), None);
        let (_, db, _, _) = setup("ask-hashtag", "true");
        let sql = "UPDATE posts_fts SET hashtags = 'marinebiology' WHERE rowid = 1";
        db.conn.execute(sql, []).unwrap();
        assert_eq!(
            db.find(&["marine biology".into()], &[], OFFERED).unwrap(),
            [1]
        );
    }

    #[test]
    fn finds_by_folder_runbook_and_tag_and_names_each_post_once() {
        let (_, db, _, _) = setup("ask-runbook", "true");
        let groups = db.groups(Section::Posts).unwrap();
        let folder = groups.iter().find(|g| g.count > 0).unwrap();
        let inside = db.find(&[], &[folder.id], OFFERED).unwrap();
        assert_eq!(inside.len() as i64, folder.count);
        made::tables(&db);
        let post = db.post(1).unwrap();
        made::add(
            &db,
            &post.shortcode,
            "Zebra crossing",
            "coding",
            &["street-art"],
            "Quagga",
        );
        assert_eq!(
            db.find(&["zebra".into(), "quagga".into()], &[], OFFERED)
                .unwrap(),
            [1]
        );
        assert_eq!(db.find(&["Street art".into()], &[], OFFERED).unwrap(), [1]);
    }

    #[test]
    fn answers_with_sources_and_leaves_out_invented_ones() {
        let answer = json!({"enough": true, "parts": [
            {"text": "Make the **noodles**.", "rows": [0, 0, 99, -1]}, {"text": " ", "rows": [0]},
            {"text": "Buy a pan.", "rows": []}]});
        let (db, worker, dir) = library("ask-answer", &terms(&["noodles"], &[]), &says(&answer));
        let before = db.posts(&Default::default()).unwrap().len();
        worker.asker.start(" What can I cook? ", None).unwrap();
        let status = finish(&worker);
        assert_eq!((status.answered, status.ended), (true, None));
        let shown = status.found.unwrap();
        assert!(shown[0].post.caption.contains("miso noodles"));
        let kept = db.conversation(status.conversation.unwrap()).unwrap();
        let turn = &kept["turns"][0];
        assert_eq!(turn["question"], "What can I cook?");
        let parts = turn["parts"].as_array().unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0]["sources"].as_array().unwrap().len(), 1);
        assert_eq!(parts[0]["sources"][0]["id"], shown[0].post.id);
        assert_eq!(parts[1]["sources"], json!([]));
        let sent = input(&dir);
        assert_eq!(sent.len(), 2);
        assert!(
            sent[1]["saved"][0]["caption"]
                .as_str()
                .unwrap()
                .contains("miso")
        );
        assert_eq!(db.posts(&Default::default()).unwrap().len(), before);
        assert_eq!(db.undo_label().unwrap(), None);
        let args = std::fs::read_to_string(dir.join("args")).unwrap();
        assert!(args.contains("--tools\n\n") && !args.contains("cook"));
    }

    #[test]
    fn says_what_a_question_used_with_both_requests() {
        let with = |mut reply: Value, input, output| {
            reply["modelUsage"] = spent(input, output);
            format!("echo '{reply}'")
        };
        let words = json!({"structured_output": {"terms": ["noodles"], "folders": []}});
        let answer = json!({"structured_output": {"enough": true, "parts": [{"text": "Miso", "rows": [0]}]}});
        let (db, worker, _) = library(
            "ask-used",
            &with(words.clone(), 1000, 50),
            &with(answer, 9000, 300),
        );
        worker.asker.start("Dinner?", None).unwrap();
        let id = finish(&worker).conversation.unwrap();
        let used = &db.conversation(id).unwrap()["turns"][0]["used"];
        assert_eq!(
            (&used["input"], &used["output"]),
            (&json!(10_000), &json!(350))
        );
        assert_eq!(
            (&used["requests"], &used["model"]),
            (&json!(2), &json!("claude-sonnet-5-6"))
        );
        // Without an answer it says so with the failure.
        let failure = json!({"is_error": true, "result": "limit"});
        let (_, worker, _) = library(
            "ask-used-fail",
            &with(words, 1000, 50),
            &with(failure, 9000, 0),
        );
        worker.asker.start("Dinner?", None).unwrap();
        let status = finish(&worker);
        assert!(status.ended.is_some());
        assert_eq!(status.used.unwrap().input, 10_000);
    }

    /// The library with an answer that proposes `changes`. The question for "miso" offers the noodles first.
    fn proposing(name: &str, changes: Value) -> (Db, i64, Vec<i64>, std::path::PathBuf) {
        let words = json!({"terms": ["miso", "pasta", "hike"], "folders": [], "filing": true});
        let answer = json!({"enough": true, "parts": [{"text": "These fit.", "rows": []}], "changes": changes});
        let (db, worker, dir) = library(name, &says(&words), &says(&answer));
        worker.asker.start("Put them in a folder", None).unwrap();
        let status = finish(&worker);
        assert_eq!(status.ended, None);
        let offered = status.found.unwrap().iter().map(|s| s.post.id).collect();
        (db, status.conversation.unwrap(), offered, dir)
    }

    fn change(db: &Db, talk: i64) -> Value {
        db.conversation(talk).unwrap()["turns"][0]["changes"][0].clone()
    }

    fn paths(db: &Db) -> Vec<String> {
        db.paths_of(Section::Posts).unwrap()
    }

    #[test]
    fn a_proposed_folder_is_made_only_when_the_owner_applies_it() {
        let changes = json!([{"section": "posts", "folder": " Dinner / Quick ", "move": false, "rows": [0, 1, 1, 99, -1]}]);
        let (mut db, talk, offered, _) = proposing("file-new", changes);
        let (before, was) = (paths(&db), db.post(offered[0]).unwrap().groups);
        let shown = change(&db, talk);
        assert_eq!(
            (&shown["path"], &shown["folder"]),
            (&json!("Dinner / Quick"), &Value::Null)
        );
        assert_eq!(
            shown["sources"].as_array().unwrap().len(),
            2,
            "no invented rows"
        );
        assert!(db.undo_label().unwrap().is_none(), "nothing has changed");
        // The owner keeps one of the two.
        db.apply_change(talk, 0, &offered[..1]).unwrap();
        assert!(paths(&db).contains(&"Dinner / Quick".to_string()));
        assert_eq!(db.undo_label().unwrap().unwrap(), "Added 1 post to Quick");
        assert_eq!(db.post(offered[0]).unwrap().groups.len(), was.len() + 1);
        assert_eq!(change(&db, talk)["placed"], json!(offered[..1]));
        db.undo().unwrap();
        assert_eq!(paths(&db), before, "one undo takes back all of it");
        assert_eq!(change(&db, talk)["folder"], Value::Null);
        db.redo().unwrap();
        assert_eq!(change(&db, talk)["placed"], json!(offered[..1]));
        // Applying again makes no second folder.
        db.apply_change(talk, 0, &offered[..2]).unwrap();
        assert_eq!(paths(&db).iter().filter(|p| p.contains("Quick")).count(), 1);
    }

    #[test]
    fn a_folder_that_is_there_is_used_as_it_is_spelled_and_a_move_takes_posts_out() {
        let changes = json!([{"section": "posts", "folder": "travel", "move": true, "rows": [0]},
            {"section": "posts", "folder": "Travel", "move": true, "rows": [0, 1]}]);
        let (mut db, talk, offered, _) = proposing("file-known", changes);
        let before = paths(&db);
        assert_eq!(
            db.conversation(talk).unwrap()["turns"][0]["changes"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
        assert_eq!(change(&db, talk)["path"], "Travel");
        db.apply_change(talk, 0, &offered[..2]).unwrap();
        assert_eq!(paths(&db), before);
        let travel = db
            .groups(Section::Posts)
            .unwrap()
            .into_iter()
            .find(|g| g.path == "Travel")
            .unwrap()
            .id;
        for id in &offered[..2] {
            assert_eq!(db.post(*id).unwrap().groups, [travel]);
        }
        assert_eq!(change(&db, talk)["placed"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn refuses_what_the_answer_did_not_propose() {
        let changes = json!([{"section": "posts", "folder": "Dinner", "move": false, "rows": [0]}]);
        let (mut db, talk, offered, _) = proposing("file-refuse", changes);
        assert!(db.apply_change(talk, 0, &[]).is_err());
        assert!(db.apply_change(talk, 0, &offered[..2]).is_err());
        assert!(db.apply_change(talk, 1, &offered[..1]).is_err());
        assert!(db.apply_change(99, 0, &offered[..1]).is_err());
        assert!(!paths(&db).contains(&"Dinner".to_string()));
    }

    #[test]
    fn a_folder_that_holds_folders_gets_no_posts() {
        let words = says(&json!({"terms": ["miso"], "folders": [], "filing": true}));
        let answer = says(&json!({"enough": true, "parts": [], "changes": [
            {"section": "posts", "folder": "Food", "move": false, "rows": [0]}]}));
        let (mut db, worker, dir) = library("file-closed", &words, &answer);
        let food = db
            .groups(Section::Posts)
            .unwrap()
            .into_iter()
            .find(|g| g.path == "Food")
            .unwrap()
            .id;
        db.create_group("Soup", Some(food), Section::Posts).unwrap();
        worker.asker.start("Put it in Food", None).unwrap();
        let talk = finish(&worker).conversation.unwrap();
        let turn = &db.conversation(talk).unwrap()["turns"][0];
        assert_eq!(turn["changes"], json!([]));
        assert!(
            turn["parts"][0]["text"]
                .as_str()
                .unwrap()
                .contains("has folders inside it")
        );
        assert_eq!(input(&dir)[1]["closed"], json!(["Food"]));
    }

    #[test]
    fn a_runbook_folder_takes_only_posts_with_a_runbook() {
        let words = says(&json!({"terms": ["miso", "pasta"], "folders": [], "filing": true}));
        let answer = says(&json!({"enough": true, "parts": [], "changes": [
            {"section": "runbooks", "folder": "Meals", "move": false, "rows": [0, 1, 2]}]}));
        let (mut db, worker, _) = library("file-runbooks", &words, &answer);
        made::tables(&db);
        let post = db
            .post(db.find(&["miso".into()], &[], OFFERED).unwrap()[0])
            .unwrap();
        made::add(&db, &post.shortcode, "Miso noodles", "food", &[], "");
        worker.asker.start("Make a runbook folder", None).unwrap();
        let talk = finish(&worker).conversation.unwrap();
        assert_eq!(change(&db, talk)["sources"].as_array().unwrap().len(), 1);
        db.apply_change(talk, 0, &[post.id]).unwrap();
        assert!(
            db.paths_of(Section::Runbooks)
                .unwrap()
                .contains(&"Meals".to_string())
        );
        assert!(!paths(&db).contains(&"Meals".to_string()));
        assert_eq!(change(&db, talk)["placed"], json!([post.id]));
    }

    #[test]
    fn an_ordinary_question_cannot_propose_a_change() {
        let answer = says(
            &json!({"enough": true, "parts": [{"text": "Miso", "rows": [0]}], "changes": [
            {"section": "posts", "folder": "Spam", "move": true, "rows": [0]}]}),
        );
        let (db, worker, dir) = library("file-not-asked", &terms(&["miso"], &[]), &answer);
        worker.asker.start("What can I cook?", None).unwrap();
        let talk = finish(&worker).conversation.unwrap();
        assert_eq!(
            db.conversation(talk).unwrap()["turns"][0]["changes"],
            json!([])
        );
        assert!(input(&dir)[1].get("closed").is_none());
        let args = std::fs::read_to_string(dir.join("args")).unwrap();
        assert!(!args.contains("changes"));
    }

    #[test]
    fn a_follow_up_knows_which_posts_the_last_answers_showed() {
        let first = json!({"enough": true, "parts": [{"text": "Noodles", "rows": [0]}, {"text": "Buy a pan", "rows": []}]});
        let (db, worker, dir) = library("file-earlier", &terms(&["miso"], &[]), &says(&first));
        worker.asker.start("Dinner?", None).unwrap();
        let talk = finish(&worker).conversation;
        let shown =
            db.conversation(talk.unwrap()).unwrap()["turns"][0]["parts"][0]["sources"][0]["id"]
                .clone();
        worker.asker.start("And lunch?", talk).unwrap();
        finish(&worker);
        worker
            .asker
            .start("Put the first in a folder", talk)
            .unwrap();
        finish(&worker);
        let last = input(&dir).pop().unwrap();
        let earlier = last["earlier"].as_array().unwrap();
        assert_eq!(earlier.len(), 2);
        let row = earlier[0]["parts"][0]["rows"][0].as_u64().unwrap() as usize;
        let post = db.post(shown.as_i64().unwrap()).unwrap();
        assert_eq!(last["saved"][row]["creator"], post.creator);
        assert_eq!(earlier[0]["parts"][1]["rows"], json!([]));
    }

    #[test]
    fn asks_for_no_answer_when_nothing_was_found() {
        let (db, worker, dir) =
            library("ask-nothing", &terms(&["zeppelin"], &["Nowhere"]), "exit 1");
        worker.asker.start("Zeppelins?", None).unwrap();
        let status = finish(&worker);
        assert_eq!((status.ended, input(&dir).len()), (None, 1));
        let kept = db.conversation(status.conversation.unwrap()).unwrap();
        assert_eq!(kept["turns"][0]["parts"], json!([]));
        assert_eq!(kept["turns"][0]["enough"], false);
    }

    #[test]
    fn a_follow_up_knows_the_conversation_and_its_sources() {
        let answer = json!({"enough": true, "parts": [{"text": "Miso noodles", "rows": [0]}]});
        let (db, worker, dir) = library("ask-follow", &terms(&["noodles"], &[]), &says(&answer));
        worker.asker.start("Dinner?", None).unwrap();
        let first = finish(&worker).conversation;
        worker.asker.start("Only the quick ones", first).unwrap();
        assert_eq!(finish(&worker).conversation, first);
        worker.asker.start("Something else", None).unwrap();
        assert_ne!(finish(&worker).conversation, first);
        let sent = input(&dir);
        assert_eq!(
            sent[2]["earlier"][0],
            json!({"question": "Dinner?", "answer": "Miso noodles"})
        );
        assert_eq!(sent[4]["earlier"], json!([]));
        assert_eq!(sent[3]["saved"].as_array().unwrap().len(), 1);
        let list = db.conversations().unwrap();
        assert_eq!(list[0]["question"], "Something else");
        assert_eq!(
            (&list[1]["question"], &list[1]["questions"]),
            (&json!("Dinner?"), &json!(2))
        );
        db.forget_conversation(first.unwrap()).unwrap();
        assert_eq!(db.conversations().unwrap().len(), 1);
        assert!(db.conversation(first.unwrap()).is_err());
        assert!(worker.asker.start("More", first).is_err());
        assert!(!worker.asker.status().running);
    }

    #[test]
    fn a_follow_up_stopped_while_the_answer_is_written_is_not_answered() {
        let answer = json!({"enough": true, "parts": [{"text": "Miso noodles", "rows": [0]}]});
        let slow = format!(
            r#"case "$IN" in *"Only the quick"*) exec sleep 5;; *) {};; esac"#,
            says(&answer)
        );
        let (db, worker, _) = library("ask-stop-late", &terms(&["noodles"], &[]), &slow);
        worker.asker.start("Dinner?", None).unwrap();
        let first = finish(&worker).conversation;
        worker.asker.start("Only the quick ones", first).unwrap();
        for _ in 0..200 {
            if worker.asker.status().found.is_some() {
                break;
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        assert!(worker.asker.status().found.is_some());
        worker.asker.stop();
        let status = finish(&worker);
        assert_eq!((status.answered, status.ended), (false, None));
        assert_eq!(status.conversation, first);
        assert_eq!(db.turns(first.unwrap()).unwrap().len(), 1);
    }

    #[test]
    fn a_failure_says_why_and_keeps_the_question() {
        let (db, worker, _) = library("ask-fail", "echo 'Please run /login' >&2; exit 1", "true");
        assert!(worker.asker.start("  ", None).is_err());
        assert!(worker.asker.start(&"x".repeat(LONGEST + 1), None).is_err());
        worker.asker.start("Dinner?", None).unwrap();
        let status = finish(&worker);
        assert!(status.ended.unwrap().contains("/login"));
        assert_eq!(
            (status.question.as_str(), status.conversation),
            ("Dinner?", None)
        );
        assert!(db.conversations().unwrap().is_empty());
    }

    #[test]
    fn stopping_a_question_leaves_other_ai_work_alone() {
        let (_, db, worker, _) = setup("ask-stop", "exec sleep 5");
        let (label, prompt) = ("Recipe".to_string(), "do it".to_string());
        worker
            .add(Job::Prompt {
                post: 1,
                label,
                prompt,
            })
            .unwrap();
        worker.asker.start("Dinner?", None).unwrap();
        assert!(worker.asker.start("Lunch?", None).is_err(), "one at a time");
        worker.asker.stop();
        assert_eq!(finish(&worker).ended, None);
        assert_eq!(worker.status().prompts.len(), 1);
        assert!(db.conversations().unwrap().is_empty());
        worker.stop();
    }
}
