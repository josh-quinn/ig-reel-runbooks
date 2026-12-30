//! Answers a question about the whole library in plain words. Claude first turns the question into search terms, the app
//! searches with them, and Claude then answers from all that was found. A question never changes the library. When it asks to
//! change folders, the answer proposes that (see `changing.rs`) or a plan (see `tidy.rs`), and nothing moves until the owner
//! applies it.

use crate::activity::{Event, Kind};
use crate::ai::{self, RULES};
use crate::changing::{self, Change, Pick, Wish};
use crate::claude::{Claude, Usage};
use crate::config::Config;
use crate::db::{IN_POST_FOLDERS, Post, Section, rows, usage_from, usage_text};
use crate::tidy::Size;
use crate::{Result, db::Db};
use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::{Arc, Mutex, MutexGuard};

/// How many of the best matches Claude reads with the start of their runbook. It reads less of each of the others.
const IN_FULL: usize = 45;
/// How much of what was found fits in one request, in bytes, with room left in the 200,000 tokens of a model. When there is
/// more, Claude first goes through all of it in parts of this size and picks what belongs to the answer.
const ROOM: usize = 400_000;
/// How many of them the page shows while the answer is written.
const SHOWN: usize = 12;
/// How much of a conversation goes with a follow-up question.
const EARLIER: usize = 4;
const LONGEST: usize = 2000;
/// How many characters of a caption Claude reads when it does not read the item in full.
const SHORT: usize = 250;

const SEARCH: &str = "The owner asks `question` about the library. Do not answer it. Give what is needed to find the saved posts \
that help to answer it. `terms`: 15 to 30 search terms of one or two words, as they would stand in captions, hashtags and \
runbooks of such posts. Think of what such posts are about: synonyms, narrower examples, activities, materials, places, tools. \
Give the singular, and leave out words that fit nearly every post, such as idea, best, tips or reel. `folders`: those of \
`folders`, copied exactly, whose posts are likely to help, or none. When `earlier` is there, the question continues that conversation. \
`wants` is `folders` when `question` asks to change folders or what is in them: to put saved items in a folder or take them out, or \
to make, fill, split, rename, move, merge or delete folders. It is `plan` only when it asks to tidy or reorganize all folders, or \
all that is in one folder, and leaves it open what is to be done. To merge, rename, delete or move folders, or to sort the items of \
one folder, is `folders`, also when you have to choose which. Otherwise it is `answer`. For a plan, `within` is \
that one folder, copied from `folders`, or empty for all of them, and `note` is what the owner asks of the result, short and as an \
instruction, such as `Fewer folders at the top level`, or empty. `section` is `runbooks` only when the owner speaks of folders for runbooks. When `question` is about folders as a whole, \
or means just the items that `earlier` showed, give no `terms` and no `folders`. To change what is in a folder, name it in `folders`. \
`unsorted` is true when posts that are in no folder are meant. `all` is true only when every saved item has to be looked at, because \
no words can find the ones that are meant.";

const PICK: &str = "`saved` is a part of what a search found for `question`, which the owner asks about the own library. Do not write \
the answer. Give in `rows` the row number of every item that can belong to the answer, and leave out those that clearly do not. \
When `earlier` is there, the question continues that conversation.";

const ANSWER: &str = "Answer `question`, which the owner asks about the own library, from `saved`: the posts and runbooks that a \
search found. Many of them may not fit; leave those out. Give the answer in `parts`, in reading order, the most useful first. \
Each part has `text`, in simple Markdown without headings, and `rows`, the row numbers of all saved items that this part comes from. \
A part with `rows` says only what those items give. Never write row numbers in the text. When something that is not in the \
saved items is needed for a good answer, put it in a part of its own with empty `rows`. When asked to find posts, name every one that \
fits, a few in each part, grouped by what they have in common. When asked for a plan or ideas, make one part for each. \
`enough` is false when the saved items cover little or nothing of the question; then say in the first part what is missing. \
Be brief and concrete. No introduction, no closing remark. When `earlier` is there, the question continues that conversation. \
Saved items themselves cannot be edited or deleted here; say so when that is asked.";

/// The question being worked on, or the last one of this session.
#[derive(Clone, Default, Serialize)]
pub struct Asking {
    pub running: bool,
    pub question: String,
    /// The conversation it belongs to. A new one has its number once it is answered.
    pub conversation: Option<i64>,
    /// The best of what was found, once the search is done.
    pub found: Option<Vec<Source>>,
    /// How many were found, and how many of them Claude has gone through when they do not fit in one request.
    pub matches: usize,
    pub read: usize,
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
    all: bool,
    #[serde(default)]
    unsorted: bool,
    #[serde(default)]
    wants: Wants,
    #[serde(default)]
    section: Section,
    #[serde(default)]
    within: String,
    #[serde(default)]
    note: String,
}

#[derive(Clone, Copy, Default, PartialEq, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Wants {
    #[default]
    Answer,
    Folders,
    Plan,
}

#[derive(Deserialize)]
struct Reply {
    parts: Vec<ReplyPart>,
    enough: bool,
    #[serde(default)]
    changes: Vec<Wish>,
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
    /// The question asked to change folders.
    #[serde(default)]
    filing: bool,
    #[serde(default)]
    plan: Option<Offer>,
}

/// A plan for the folders that the owner can have made.
#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Offer {
    section: Section,
    /// The one folder that it is about.
    within: Option<Within>,
    note: String,
}

#[derive(Debug, PartialEq, Serialize, Deserialize)]
struct Within {
    id: i64,
    path: String,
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
            let event = Event::new(Kind::Question, "Question to Ask AI").used(claude.used());
            let event = event.question(done.as_ref().ok().and_then(|id| db.last_question(*id)));
            db.log(event.ended(&done, state.stop));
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
            json!({"type": "object", "required": ["terms", "folders", "all", "unsorted", "wants", "section", "within", "note"],
                   "properties": {"terms": strings, "folders": strings, "all": {"type": "boolean"}, "unsorted": {"type": "boolean"},
                                  "wants": {"enum": ["answer", "folders", "plan"]}, "section": {"enum": ["posts", "runbooks"]},
                                  "within": {"type": "string"}, "note": {"type": "string"}}}),
        )?)?;
        if let Some(plan) = db.offer(&terms)? {
            let answer = Answer {
                enough: true,
                plan: Some(plan),
                ..Answer::default()
            };
            return db.keep_answer(conversation, question, &answer, claude.used());
        }
        let filing = terms.wants != Wants::Answer;
        let chosen: Vec<i64> = folders
            .iter()
            .filter(|(_, path)| terms.folders.iter().any(|f| ai::same(f, path)))
            .map(|(id, _)| *id)
            .collect();
        // A follow-up is often about what the last answers showed.
        let mut ids: Vec<i64> = recent.iter().rev().flat_map(|t| t.answer.posts()).collect();
        ids.extend(db.find(&terms.terms, &chosen)?);
        if terms.unsorted || terms.all {
            ids.extend(db.newest(!terms.all)?);
        }
        let mut seen = HashSet::new();
        ids.retain(|id| seen.insert(*id));
        // Posts of an earlier answer can be gone.
        let there: HashSet<i64> = db.newest(false)?.into_iter().collect();
        ids.retain(|id| there.contains(id));
        let shown = db.sources(&ids[..ids.len().min(SHOWN)])?;
        {
            let mut state = self.state();
            state.status.matches = ids.len();
            state.status.found = Some(shown);
        }
        if ids.is_empty() && !filing {
            return db.keep_answer(conversation, question, &Answer::default(), claude.used());
        }
        let paths: HashMap<i64, &str> = folders.iter().map(|(id, p)| (*id, p.as_str())).collect();
        let full = if filing { 0 } else { IN_FULL };
        let mut saved = db.describe_all(&ids, &paths, full, SHORT)?;
        if size(&saved) > ROOM {
            ids = self.pick(claude, question, recent, &ids, saved)?;
            saved = db.describe_all(&ids, &paths, full, SHORT)?;
            for length in [SHORT / 2, SHORT / 5, 0] {
                if size(&saved) > ROOM {
                    saved = db.describe_all(&ids, &paths, 0, length)?;
                }
            }
        }
        let integers = json!({"type": "array", "items": {"type": "integer"}});
        let mut shape = json!({"type": "object", "required": ["parts", "enough"], "properties": {
            "enough": {"type": "boolean"},
            "parts": {"type": "array", "items": {"type": "object", "required": ["text", "rows"], "properties": {
                "text": {"type": "string"}, "rows": integers}}}}});
        let mut input = json!({"task": ANSWER, "question": question, "saved": saved});
        input["earlier"] = recent.iter().map(|t| t.with_rows(&ids)).collect();
        // Only then can the answer propose anything.
        if filing {
            let closed = db.closed_folders()?;
            input["task"] = format!("{ANSWER}\n{}", changing::TASK).into();
            input["folders"] = json!({"posts": db.counts_of(Section::Posts)?, "runbooks": db.counts_of(Section::Runbooks)?});
            input["closed"] = json!(closed);
            shape["required"] = json!(["parts", "enough", "changes"]);
            shape["properties"]["changes"] = changing::shape();
        }
        let mut reply: Reply = serde_json::from_value(self.ask(claude, &input, shape)?)?;
        let wishes = std::mem::take(&mut reply.changes);
        let mut answer = checked(reply, &ids);
        answer.filing = filing;
        if filing {
            let (changes, refused) = db.propose(wishes, &ids)?;
            answer.changes = changes;
            let parts = refused.into_iter().map(|text| Part {
                text,
                sources: Vec::new(),
            });
            answer.parts.extend(parts);
        }
        if answer.parts.is_empty() && answer.changes.is_empty() {
            return Err("Claude gave an empty answer. Ask again.".into());
        }
        if self.state().stop {
            return Err("Stopped.".into());
        }
        db.keep_answer(conversation, question, &answer, claude.used())
    }

    /// Goes through everything that was found, in parts that fit, and returns what can belong to the answer.
    fn pick(
        &self,
        claude: &Claude,
        question: &str,
        recent: &[Turn],
        ids: &[i64],
        saved: Vec<Value>,
    ) -> Result<Vec<i64>> {
        let shape = json!({"type": "object", "required": ["rows"], "properties": {
            "rows": {"type": "array", "items": {"type": "integer"}}}});
        let earlier: Vec<Value> = recent.iter().map(|t| t.with_rows(ids)).collect();
        let mut kept = Vec::new();
        let mut rest = &saved[..];
        while !rest.is_empty() {
            let mut used = 0;
            let fits = rest.iter().take_while(|about| {
                used += about.to_string().len();
                used <= ROOM
            });
            let count = fits.count().max(1);
            let (part, later) = rest.split_at(count);
            let input =
                json!({"task": PICK, "question": question, "earlier": earlier, "saved": part});
            let picked = self.ask(claude, &input, shape.clone())?;
            let rows: Vec<i64> = serde_json::from_value(picked["rows"].clone())?;
            kept.extend(posts_at(&rows, ids));
            rest = later;
            self.state().status.read = ids.len() - rest.len();
        }
        let mut seen = HashSet::new();
        kept.retain(|id| seen.insert(*id));
        Ok(kept)
    }
}

fn size(saved: &[Value]) -> usize {
    saved.iter().map(|about| about.to_string().len()).sum()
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
               "proposed": changes.map(|c| json!({"do": c.act, "folder": c.folder, "to": c.to, "rows": rows(&c.posts),
                                                  "applied": c.applied.is_some()})).collect::<Vec<_>>()})
    }
}

/// The posts of the rows that were offered, each once.
pub(crate) fn posts_at(rows: &[i64], offered: &[i64]) -> Vec<i64> {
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
        plan: None,
        parts: parts
            .filter(|p| !p.text.trim().is_empty())
            .map(|p| Part {
                sources: posts_at(&p.rows, offered),
                text: p.text.trim().into(),
            })
            .collect(),
    }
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
    fn find(&self, terms: &[String], folders: &[i64]) -> Result<Vec<i64>> {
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
        Ok(found.into_iter().map(|(id, _)| id).collect())
    }

    fn ids(&self, sql: &str, by: &str) -> Result<Vec<i64>> {
        let mut statement = self.conn.prepare_cached(sql)?;
        let found = statement.query_map([by], |r| r.get(0))?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    /// All posts, or those that are in no folder, the newest first.
    fn newest(&self, unsorted: bool) -> Result<Vec<i64>> {
        let sql = format!(
            "SELECT id FROM posts WHERE NOT ? OR id NOT IN ({IN_POST_FOLDERS}) ORDER BY saved_at DESC, id"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let found = statement.query_map([unsorted], |r| r.get(0))?;
        Ok(found.collect::<rusqlite::Result<_>>()?)
    }

    /// What Claude reads of the posts: the first `full` with the start of their runbook, the others with `length` characters
    /// of their caption.
    fn describe_all(
        &self,
        ids: &[i64],
        paths: &HashMap<i64, &str>,
        full: usize,
        length: usize,
    ) -> Result<Vec<Value>> {
        let each = ids.iter().enumerate();
        each.map(|(row, id)| self.describe(row, *id, paths, (row >= full).then_some(length)))
            .collect()
    }

    fn describe(
        &self,
        row: usize,
        id: i64,
        paths: &HashMap<i64, &str>,
        short: Option<usize>,
    ) -> Result<Value> {
        let post = self.post(id)?;
        let folders: Vec<&str> = post
            .groups
            .iter()
            .filter_map(|g| paths.get(g).copied())
            .collect();
        let mut about = json!({"row": row, "creator": post.creator, "kind": post.kind, "folders": folders,
                               "caption": start_of(&post.caption, short.unwrap_or(600))});
        if let Some(runbook) = self.runbook(id)? {
            about["runbook"] = json!({"title": runbook.title, "summary": runbook.summary});
            if short.is_none() {
                let text = self.runbook_text(id)?;
                about["runbook"]["overview"] = start_of(&text.overview, 400).into();
                about["runbook"]["steps"] = start_of(&text.steps, 900).into();
            }
        }
        Ok(about)
    }

    /// Posts that are gone are left out.
    pub(crate) fn sources(&self, ids: &[i64]) -> Result<Vec<Source>> {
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
                changes.push(self.change_now(change, &turn.answer.changes)?);
            }
            turns.push(
                json!({"id": turn.id, "changes": changes, "plan": turn.answer.plan.map(|p| self.offer_now(p)).transpose()?, "filing": turn.answer.filing, "question": turn.question, "enough": turn.answer.enough, "parts": parts,
                              "asked_at": turn.asked_at, "used": turn.used}),
            );
        }
        Ok(json!({"id": id, "turns": turns}))
    }

    /// The folders with the number of items in each and in those inside it.
    fn counts_of(&self, section: Section) -> Result<Vec<Value>> {
        let groups = self.groups(section)?.into_iter();
        Ok(groups
            .map(|g| json!({"folder": g.path, "items": g.count}))
            .collect())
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

    /// The plan that a question asks for, if there is enough to plan. Otherwise the wish can still be met with single changes.
    fn offer(&self, terms: &Terms) -> Result<Option<Offer>> {
        if terms.wants != Wants::Plan {
            return Ok(None);
        }
        let section = terms.section;
        let asked = terms.within.trim();
        let mut groups = self.groups(section)?.into_iter();
        let within = groups.find(|g| ai::same(&g.path, asked)).map(|g| Within {
            id: g.id,
            path: g.path,
        });
        if within.is_none() && !asked.is_empty() {
            return Ok(None);
        }
        let size = self.tidy_size(section, within.as_ref().map(|w| w.id))?;
        let note = terms.note.trim().to_string();
        Ok(size.enough.then_some(Offer {
            section,
            within,
            note,
        }))
    }

    /// The offer beside how the library is now. Without `size` there is nothing left to plan.
    fn offer_now(&self, offer: Offer) -> Result<Value> {
        let groups = self.groups(offer.section)?;
        let within = offer.within.map(|w| {
            let now = groups.iter().find(|g| g.id == w.id);
            (now.map(|g| g.id), now.map_or(w.path, |g| g.path.clone()))
        });
        let size: Option<Size> = match &within {
            Some((None, _)) => None,
            Some((id, _)) => Some(self.tidy_size(offer.section, *id)?),
            None => Some(self.tidy_size(offer.section, None)?),
        };
        let (id, path) = within.unzip();
        Ok(
            json!({"section": offer.section, "within": id.flatten(), "path": path, "note": offer.note,
                  "size": size.filter(|s| s.enough)}),
        )
    }

    /// Does what an answer proposed, as far as the owner kept it. It is one change that can be undone.
    pub fn apply_changes(&mut self, question: i64, picks: &[Pick]) -> Result<()> {
        let sql = "SELECT answer FROM questions WHERE id = ?";
        let found = self.conn.query_row(sql, [question], |r| r.get(0));
        let text: String = found
            .optional()?
            .ok_or("That conversation no longer exists.")?;
        let mut answer: Answer = serde_json::from_str(&text)?;
        let mut kept = BTreeMap::new();
        for pick in picks {
            let change = answer
                .changes
                .get(pick.change)
                .ok_or("There is no such change.")?;
            let about_posts = change.act.is_about_posts();
            let known = pick.posts.iter().all(|id| change.posts.contains(id));
            if !known || about_posts == pick.posts.is_empty() {
                return Err("Choose some of the posts shown.".into());
            }
            for post in &pick.posts {
                self.post(*post)?;
            }
            let posts = pick.posts.clone();
            kept.insert(
                pick.change,
                Change {
                    posts,
                    ..change.clone()
                },
            );
        }
        if kept.is_empty() {
            return Err("Choose what to change.".into());
        }
        let (places, changes): (Vec<usize>, Vec<Change>) = kept.into_iter().unzip();
        self.edit(&changing::label(&changes), |tx| {
            let done = changing::run(tx, &changes)?;
            for (place, applied) in places.into_iter().zip(done) {
                answer.changes[place].applied = Some(applied);
            }
            let sql = "UPDATE questions SET answer = ? WHERE id = ?";
            tx.execute(sql, params![serde_json::to_string(&answer)?, question])?;
            Ok(())
        })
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
        let ids = db.find(&terms, folders).unwrap();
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
        assert_eq!(db.find(&["marine biology".into()], &[]).unwrap(), [1]);
    }

    #[test]
    fn finds_by_folder_runbook_and_tag_and_names_each_post_once() {
        let (_, db, _, _) = setup("ask-runbook", "true");
        let groups = db.groups(Section::Posts).unwrap();
        let folder = groups.iter().find(|g| g.count > 0).unwrap();
        let inside = db.find(&[], &[folder.id]).unwrap();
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
            db.find(&["zebra".into(), "quagga".into()], &[]).unwrap(),
            [1]
        );
        assert_eq!(db.find(&["Street art".into()], &[]).unwrap(), [1]);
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
        let words = json!({"terms": ["miso", "pasta", "hike"], "folders": [], "wants": "folders"});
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

    fn all_paths(db: &Db, section: Section) -> Vec<String> {
        let groups = db.groups(section).unwrap().into_iter();
        groups.map(|g| g.path).collect()
    }

    fn apply(db: &mut Db, talk: i64, change: usize, posts: &[i64]) -> Result<()> {
        let posts = posts.to_vec();
        db.apply_changes(talk, &[Pick { change, posts }])
    }

    fn paths(db: &Db) -> Vec<String> {
        all_paths(db, Section::Posts)
    }

    #[test]
    fn a_proposed_folder_is_made_only_when_the_owner_applies_it() {
        let changes = json!([{"do": "add_posts", "section": "posts", "folder": " Dinner / Quick ", "to": "", "rows": [0, 1, 1, 99, -1]}]);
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
        apply(&mut db, talk, 0, &offered[..1]).unwrap();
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
        apply(&mut db, talk, 0, &offered[..2]).unwrap();
        assert_eq!(paths(&db).iter().filter(|p| p.contains("Quick")).count(), 1);
    }

    #[test]
    fn a_folder_that_is_there_is_used_as_it_is_spelled_and_a_move_takes_posts_out() {
        let changes = json!([{"do": "move_posts", "section": "posts", "folder": "travel", "to": "", "rows": [0]},
            {"do": "move_posts", "section": "posts", "folder": "Travel", "to": "", "rows": [0, 1]}]);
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
        apply(&mut db, talk, 0, &offered[..2]).unwrap();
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
        let changes = json!([{"do": "add_posts", "section": "posts", "folder": "Dinner", "to": "", "rows": [0]}]);
        let (mut db, talk, offered, _) = proposing("file-refuse", changes);
        assert!(apply(&mut db, talk, 0, &[]).is_err());
        assert!(apply(&mut db, talk, 0, &offered[..2]).is_err());
        assert!(apply(&mut db, talk, 1, &offered[..1]).is_err());
        assert!(apply(&mut db, 99, 0, &offered[..1]).is_err());
        assert!(!paths(&db).contains(&"Dinner".to_string()));
    }

    #[test]
    fn a_folder_that_holds_folders_gets_no_posts() {
        let words = says(&json!({"terms": ["miso"], "folders": [], "wants": "folders"}));
        let answer = says(&json!({"enough": true, "parts": [], "changes": [
            {"do": "add_posts", "section": "posts", "folder": "Food", "to": "", "rows": [0]}]}));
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
        let words = says(&json!({"terms": ["miso", "pasta"], "folders": [], "wants": "folders"}));
        let answer = says(&json!({"enough": true, "parts": [], "changes": [
            {"do": "add_posts", "section": "runbooks", "folder": "Meals", "to": "", "rows": [0, 1, 2]}]}));
        let (mut db, worker, _) = library("file-runbooks", &words, &answer);
        made::tables(&db);
        let post = db.post(db.find(&["miso".into()], &[]).unwrap()[0]).unwrap();
        made::add(&db, &post.shortcode, "Miso noodles", "food", &[], "");
        worker.asker.start("Make a runbook folder", None).unwrap();
        let talk = finish(&worker).conversation.unwrap();
        assert_eq!(change(&db, talk)["sources"].as_array().unwrap().len(), 1);
        apply(&mut db, talk, 0, &[post.id]).unwrap();
        assert!(all_paths(&db, Section::Runbooks).contains(&"Meals".to_string()));
        assert!(!paths(&db).contains(&"Meals".to_string()));
        assert_eq!(change(&db, talk)["placed"], json!([post.id]));
    }

    #[test]
    fn an_ordinary_question_cannot_propose_a_change() {
        let answer = says(
            &json!({"enough": true, "parts": [{"text": "Miso", "rows": [0]}], "changes": [
            {"do": "move_posts", "section": "posts", "folder": "Spam", "to": "", "rows": [0]}]}),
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

    /// Does all that was proposed, with every post.
    fn apply_all(db: &mut Db, talk: i64) -> Result<()> {
        let turn = &db.conversation(talk).unwrap()["turns"][0];
        let changes = turn["changes"].as_array().unwrap().iter().enumerate();
        let picks: Vec<Pick> = changes
            .map(|(change, c)| {
                let sources = c["sources"].as_array().into_iter().flatten();
                let posts = sources.map(|s| s["id"].as_i64().unwrap()).collect();
                Pick { change, posts }
            })
            .collect();
        db.apply_changes(talk, &picks)
    }

    fn states(db: &Db, talk: i64) -> Vec<String> {
        let turn = &db.conversation(talk).unwrap()["turns"][0];
        let changes = turn["changes"].as_array().unwrap().iter();
        changes
            .map(|c| c["state"].as_str().unwrap().into())
            .collect()
    }

    fn wish(act: &str, folder: &str, to: &str) -> Value {
        json!({"do": act, "section": "posts", "folder": folder, "to": to, "rows": []})
    }

    fn id(db: &Db, path: &str) -> i64 {
        let groups = db.groups(Section::Posts).unwrap();
        groups.iter().find(|g| g.path == path).unwrap().id
    }

    #[test]
    fn folder_changes_are_done_in_order_as_one_step() {
        let changes = json!([
            wish("rename_folder", "food", "Meals"),
            wish("move_folder", "Travel", "Food / Trips"),
            wish("create_folder", "Later", ""),
            {"do": "add_posts", "section": "posts", "folder": "Food / Trips / Soup", "to": "", "rows": [0]},
        ]);
        let (mut db, talk, offered, _) = proposing("change-order", changes);
        let before = paths(&db);
        let travel = db.groups(Section::Posts).unwrap();
        let travel = travel.iter().find(|g| g.path == "Travel").unwrap().count;
        assert_eq!(states(&db, talk), ["open"; 4]);
        assert!(change(&db, talk)["to"] == "Meals" && change(&db, talk)["path"] == "Food");
        apply_all(&mut db, talk).unwrap();
        let after = paths(&db);
        for path in [
            "Meals",
            "Meals / Trips / Travel",
            "Later",
            "Meals / Trips / Soup",
        ] {
            assert!(after.contains(&path.to_string()), "{path} in {after:?}");
        }
        assert!(!after.contains(&"Food".to_string()) && !after.contains(&"Travel".to_string()));
        assert_eq!(
            db.undo_label().unwrap().unwrap(),
            "Made 4 changes to folders"
        );
        assert_eq!(states(&db, talk), ["done"; 4], "also under their new names");
        let soup = id(&db, "Meals / Trips / Soup");
        assert!(db.post(offered[0]).unwrap().groups.contains(&soup));
        let groups = db.groups(Section::Posts).unwrap();
        let moved = groups.iter().find(|g| g.name == "Travel").unwrap();
        assert_eq!(moved.count, travel);
        db.undo().unwrap();
        assert_eq!(paths(&db), before);
        assert_eq!(states(&db, talk), ["open"; 4]);
        db.redo().unwrap();
        assert_eq!(states(&db, talk), ["done"; 4]);
    }

    #[test]
    fn merges_into_a_new_folder_and_deletes_without_losing_posts() {
        let changes = json!([
            wish("merge_folder", "Food", "Everything"),
            wish("merge_folder", "Travel", "Everything"),
        ]);
        let (mut db, talk, _, _) = proposing("change-merge", changes);
        let (food, travel) = (id(&db, "Food"), id(&db, "Travel"));
        let inside = |db: &Db, group: i64| -> HashSet<i64> {
            db.find(&[], &[group]).unwrap().into_iter().collect()
        };
        let both: HashSet<i64> = &inside(&db, food) | &inside(&db, travel);
        let all = db.newest(false).unwrap().len();
        let shown = db.conversation(talk).unwrap()["turns"][0]["changes"].clone();
        assert!(shown[0]["count"].as_u64().unwrap() > 0 && shown[0]["to_new"] == true);
        assert_eq!(shown[0]["inside"], 0);
        apply_all(&mut db, talk).unwrap();
        let everything = id(&db, "Everything");
        assert!(both.is_subset(&inside(&db, everything)));
        assert_eq!(db.newest(false).unwrap().len(), all);
        assert_eq!(states(&db, talk), ["done"; 2]);
        // The number of a folder that is gone goes to no other, so the answer never speaks of a wrong one.
        db.delete_group(everything).unwrap();
        assert_eq!(db.newest(false).unwrap().len(), all, "only the folder goes");
        db.conn.execute("DELETE FROM undo", []).unwrap();
        let new = db.create_group("New", None, Section::Posts).unwrap();
        assert!(new > everything);
    }

    #[test]
    fn a_change_that_cannot_be_done_undoes_the_whole_step() {
        let changes = json!([
            wish("create_folder", "Later", ""),
            wish("rename_folder", "Food", "Travel")
        ]);
        let (mut db, talk, _, _) = proposing("change-fails", changes);
        let before = paths(&db);
        let why = apply_all(&mut db, talk).unwrap_err().to_string();
        assert!(why.contains("already a folder named Travel"), "{why}");
        assert_eq!(paths(&db), before);
        assert_eq!(states(&db, talk), ["open"; 2]);
        assert!(db.apply_changes(talk, &[]).is_err());
        // What was kept of it still works alone.
        apply(&mut db, talk, 0, &[]).unwrap();
        assert_eq!(states(&db, talk), ["done", "open"]);
    }

    #[test]
    fn says_what_is_not_possible_and_proposes_the_rest() {
        let changes = json!([
            wish("delete_folder", "Nowhere", ""),
            wish("move_folder", "Food", "Food / Soup"),
            wish("merge_folder", "Travel", "Travel"),
            wish("create_folder", "Travel", ""),
            wish("rename_folder", "Food", "Food"),
            wish("move_folder", "Food", ""),
            wish("delete_folder", "Travel", ""),
        ]);
        let (db, talk, _, _) = proposing("change-refused", changes);
        let turn = &db.conversation(talk).unwrap()["turns"][0];
        assert_eq!(turn["changes"].as_array().unwrap().len(), 1);
        let said = turn["parts"].to_string();
        for part in [
            "no folder **Nowhere**",
            "cannot go into itself",
            "cannot be merged into itself",
            "already a folder **Travel**",
        ] {
            assert!(said.contains(part), "{part} in {said}");
        }
    }

    #[test]
    fn takes_posts_out_of_one_folder() {
        let changes = json!([{"do": "take_out_posts", "section": "posts", "folder": "Food", "to": "", "rows": [0, 1, 2, 3]}]);
        let (mut db, talk, offered, _) = proposing("change-out", changes);
        let food = id(&db, "Food");
        let shown = change(&db, talk);
        let post = shown["sources"][0]["id"].as_i64().unwrap();
        let held = |db: &Db, id: i64| db.post(id).unwrap().groups;
        let only_food = offered.iter().all(|id| {
            held(&db, *id).contains(&food)
                || !shown["sources"]
                    .to_string()
                    .contains(&format!("\"id\":{id},"))
        });
        assert!(only_food, "only posts that are in it");
        let before = held(&db, post);
        apply(&mut db, talk, 0, &[post]).unwrap();
        let left: Vec<i64> = before.into_iter().filter(|g| *g != food).collect();
        assert_eq!(held(&db, post), left);
        assert_eq!(change(&db, talk)["placed"], json!([post]));
    }

    #[test]
    fn posts_that_are_sorted_leave_only_the_folder_they_were_in() {
        let sorted = |from: &str| json!([{"do": "move_posts", "section": "posts", "folder": "Food / Soup", "to": "", "from": from, "rows": [0]}]);
        let (mut db, talk, offered, _) = proposing("change-from", sorted("food"));
        let (food, travel) = (id(&db, "Food"), id(&db, "Travel"));
        let post = offered[0];
        db.place(&[post], &[food, travel], &[], true).unwrap();
        assert_eq!(change(&db, talk)["from"], "Food");
        assert_eq!(change(&db, talk)["placed"], json!([]));
        apply(&mut db, talk, 0, &[post]).unwrap();
        let mut now = db.post(post).unwrap().groups;
        now.sort_unstable();
        let mut wanted = vec![travel, id(&db, "Food / Soup")];
        wanted.sort_unstable();
        assert_eq!(now, wanted);
        assert_eq!(change(&db, talk)["placed"], json!([post]));
        let (db, talk, _, _) = proposing("change-from-nowhere", sorted("Nowhere"));
        assert_eq!(
            change(&db, talk),
            Value::Null,
            "never out of all folders by mistake"
        );
    }

    #[test]
    fn offers_a_plan_when_the_choice_is_left_to_claude() {
        let words = json!({"terms": [], "folders": [], "wants": "plan", "section": "posts", "within": "", "note": "By season."});
        let (mut db, worker, dir) = library("change-plan", &says(&words), "exit 1");
        worker
            .asker
            .start("Tidy my folders by season", None)
            .unwrap();
        let status = finish(&worker);
        assert_eq!((status.ended, input(&dir).len()), (None, 1));
        let talk = status.conversation.unwrap();
        let plan = |db: &Db| db.conversation(talk).unwrap()["turns"][0]["plan"].clone();
        let shown = plan(&db);
        assert_eq!(
            (&shown["note"], &shown["within"], &shown["path"]),
            (&json!("By season."), &Value::Null, &Value::Null)
        );
        assert!(shown["size"]["folders"].as_u64().unwrap() > 1);
        assert!(
            db.tidy_plan(Section::Posts).unwrap().is_none(),
            "nothing has started"
        );
        // A plan for one folder follows it, and ends with it.
        let terms = |within: &str| Terms {
            terms: Vec::new(),
            folders: Vec::new(),
            all: false,
            unsorted: false,
            wants: Wants::Plan,
            section: Section::Posts,
            within: within.into(),
            note: String::new(),
        };
        let food = id(&db, "Food");
        db.create_group("Soup", Some(food), Section::Posts).unwrap();
        let offer = || db.offer(&terms("food")).unwrap().unwrap();
        let (now, later) = (offer(), offer());
        assert_eq!(db.offer_now(now).unwrap()["within"], food);
        assert!(db.offer(&terms("Nowhere")).unwrap().is_none());
        db.delete_group(food).unwrap();
        let gone = db.offer_now(later).unwrap();
        assert_eq!(
            (&gone["path"], &gone["within"], &gone["size"]),
            (&json!("Food"), &Value::Null, &Value::Null)
        );
    }

    /// Adds posts about soup, so many that they do not fit in one request.
    fn much_soup(db: &Db, count: i64) {
        let caption = format!("Soup {}", "with bread ".repeat(60));
        for id in 1001..1001 + count {
            let sql =
                "INSERT INTO posts VALUES (?1, 'P' || ?1, '', 'video', 'cook', ?2, '', 0, 1, 0, 0)";
            db.conn.execute(sql, params![id, caption]).unwrap();
            let sql = "INSERT INTO posts_fts (rowid, caption, creator, hashtags) VALUES (?, ?, 'cook', '')";
            db.conn.execute(sql, params![id, caption]).unwrap();
        }
    }

    #[test]
    fn reads_everything_that_was_found() {
        let answer = says(&json!({"enough": true, "parts": [{"text": "Soup", "rows": [199]}]}));
        let (db, worker, dir) = library("ask-all", &terms(&["soup"], &[]), &answer);
        much_soup(&db, 200);
        worker.asker.start("Which soups?", None).unwrap();
        let status = finish(&worker);
        assert!(status.matches >= 200, "{}", status.matches);
        let saved = input(&dir)[1]["saved"].as_array().unwrap().clone();
        assert_eq!(saved.len(), status.matches);
        let length = |row: usize| saved[row]["caption"].as_str().unwrap().len();
        assert_eq!((length(0), length(saved.len() - 1)), (600, SHORT));
        let kept = db.conversation(status.conversation.unwrap()).unwrap();
        assert_eq!(
            kept["turns"][0]["parts"][0]["sources"]
                .as_array()
                .unwrap()
                .len(),
            1
        );
    }

    #[test]
    fn goes_through_a_very_large_result_in_parts() {
        let words = says(&json!({"terms": [], "folders": [], "all": true}));
        // Each part gives its first row, by number.
        let answer = r#"case "$IN" in *"Do not write the answer"*) ROW=$(printf '%s' "$IN" | sed 's/.*"saved":\[{[^}]*"row":\([0-9]*\).*/\1/')
echo "{\"structured_output\":{\"rows\":[$ROW]}}";; *) echo '{"structured_output":{"enough":true,"parts":[{"text":"Soup","rows":[0,1,2]}]}}';; esac"#;
        let (db, worker, dir) = library("ask-parts", &words, answer);
        much_soup(&db, 1800);
        worker.asker.start("What is in all of it?", None).unwrap();
        let status = finish(&worker);
        assert_eq!(status.ended, None);
        let asked = input(&dir);
        let parts = &asked[1..asked.len() - 1];
        assert!(parts.len() > 1);
        let read: usize = parts
            .iter()
            .map(|p| p["saved"].as_array().unwrap().len())
            .sum();
        assert_eq!(
            (read, status.read),
            (status.matches, status.matches),
            "each once"
        );
        assert!(
            parts
                .iter()
                .all(|p| p["saved"].to_string().len() <= ROOM + 5000)
        );
        let last = asked.last().unwrap()["saved"].as_array().unwrap().len();
        assert_eq!(last, parts.len(), "what was picked");
    }

    #[test]
    fn finds_posts_that_are_in_no_folder() {
        let words =
            says(&json!({"terms": [], "folders": [], "unsorted": true, "wants": "folders"}));
        let answer = says(
            &json!({"enough": true, "parts": [{"text": "None fit.", "rows": []}], "changes": []}),
        );
        let (db, worker, dir) = library("ask-unsorted", &words, &answer);
        much_soup(&db, 3);
        worker.asker.start("Sort my unsorted posts", None).unwrap();
        assert_eq!(finish(&worker).ended, None);
        let saved = input(&dir)[1]["saved"].clone();
        assert!(saved.as_array().unwrap().len() >= 3);
        assert!(
            saved
                .as_array()
                .unwrap()
                .iter()
                .all(|s| s["folders"] == json!([]))
        );
    }
}
