//! What happened in the app: changes to folders, imports, AI work and runbooks, with what went wrong. It holds no prompts, captions or
//! answers. Those stay with their post or conversation, which an entry names by its id.

use crate::claude::Usage;
use crate::db::{Db, usage_from, usage_text};
use crate::{Error, Result};
use rusqlite::{Connection, params};
use serde::Serialize;
use serde_json::{Value, json};

/// New in version 9. Post and question have no foreign key: what happened stays true when they are gone.
pub const ACTIVITY: &str = "
CREATE TABLE activity (
  id INTEGER PRIMARY KEY, at INTEGER NOT NULL DEFAULT (unixepoch()), kind TEXT NOT NULL, title TEXT NOT NULL,
  detail TEXT NOT NULL DEFAULT '', failed INTEGER NOT NULL DEFAULT 0, used TEXT, post_id INTEGER, question_id INTEGER);
CREATE INDEX activity_post ON activity (post_id);
";

/// What earlier versions kept with their answers and updates.
pub const EARLIER: &str = "
INSERT INTO activity (at, kind, title, detail, used, post_id, question_id)
SELECT * FROM (
  SELECT asked_at AS at, 'question', 'Question to Ask AI', '', used, NULL, id FROM questions
  UNION ALL SELECT created_at, 'prompt', 'Prompt: ' || label, '', used, post_id, NULL FROM results
  UNION ALL SELECT finished_at, 'import', 'Update from Instagram', new_posts || ' new, ' || placed || ' put in folders', NULL, NULL, NULL FROM updates
) ORDER BY at;
";

pub const STOPPED: &str = "You stopped it.";
/// Entries for one screen and a bit. The page asks for more when the owner gets there.
const PAGE: usize = 60;
const KINDS: [(&str, &str); 4] = [
    ("folders", "'folders'"),
    ("imports", "'import'"),
    ("ai", "'question', 'prompt', 'plan', 'filing', 'runbook'"),
    ("runbooks", "'runbook'"),
];

#[derive(Clone, Copy)]
pub enum Kind {
    Folders,
    Import,
    Question,
    Prompt,
    Plan,
    Filing,
    Runbook,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Folders => "folders",
            Kind::Import => "import",
            Kind::Question => "question",
            Kind::Prompt => "prompt",
            Kind::Plan => "plan",
            Kind::Filing => "filing",
            Kind::Runbook => "runbook",
        }
    }
}

/// One thing that happened, before it is written down.
pub struct Event {
    kind: Kind,
    title: String,
    detail: String,
    failed: bool,
    used: Option<Usage>,
    post: Option<i64>,
    question: Option<i64>,
}

impl Event {
    /// The title names the work, not how it ended.
    pub fn new(kind: Kind, title: impl Into<String>) -> Event {
        Event {
            kind,
            title: title.into(),
            detail: String::new(),
            failed: false,
            used: None,
            post: None,
            question: None,
        }
    }

    pub fn detail(mut self, detail: impl Into<String>) -> Event {
        self.detail = detail.into();
        self
    }

    pub fn used(mut self, used: Option<Usage>) -> Event {
        self.used = used;
        self
    }

    pub fn post(mut self, post: i64) -> Event {
        self.post = Some(post);
        self
    }

    pub fn question(mut self, question: Option<i64>) -> Event {
        self.question = question;
        self
    }

    /// How it ended. Stopping something on purpose is no failure.
    pub fn ended<T>(mut self, done: &std::result::Result<T, Error>, stopped: bool) -> Event {
        if let Err(why) = done {
            self.failed = !stopped;
            self.detail = if stopped {
                STOPPED.into()
            } else {
                why.to_string()
            };
        }
        self
    }

    pub fn write(self, conn: &Connection) -> Result<()> {
        conn.execute(
            "INSERT INTO activity (kind, title, detail, failed, used, post_id, question_id) VALUES (?, ?, ?, ?, ?, ?, ?)",
            params![
                self.kind.name(), self.title, self.detail, self.failed, usage_text(self.used)?, self.post, self.question
            ],
        )?;
        Ok(())
    }
}

#[derive(Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub at: i64,
    pub kind: String,
    pub title: String,
    pub detail: String,
    pub failed: bool,
    pub used: Option<Usage>,
    /// The post it was about, while it is in the library.
    pub post: Option<Value>,
    /// The question and its conversation, until the owner deletes that.
    pub question: Option<Value>,
}

/// Which entries to show. Empty shows all.
#[derive(Default)]
pub struct Asked<'a> {
    /// `folders`, `imports`, `ai`, `runbooks` or `problems`.
    pub only: &'a str,
    pub post: Option<i64>,
    /// Only entries older than this one.
    pub before: Option<i64>,
}

impl Db {
    /// For work that is done: a problem with writing it down does not undo it.
    pub fn log(&self, event: Event) {
        if let Err(error) = event.write(&self.conn) {
            eprintln!("The activity could not be recorded: {error}");
        }
    }

    /// The newest first.
    pub fn activity(&self, asked: &Asked) -> Result<Vec<Entry>> {
        let only = match asked.only {
            "" => "1".into(),
            "problems" => "failed".into(),
            name => {
                let kinds = KINDS.iter().find(|(known, _)| *known == name);
                format!("a.kind IN ({})", kinds.ok_or("unknown kind of activity")?.1)
            }
        };
        let sql = format!(
            "SELECT a.id, at, a.kind, title, detail, failed, a.used, p.id, p.creator, p.caption, q.conversation, q.question FROM activity a
             LEFT JOIN posts p ON p.id = a.post_id LEFT JOIN questions q ON q.id = a.question_id
             WHERE {only} AND (?1 IS NULL OR a.post_id = ?1) AND (?2 IS NULL OR a.id < ?2) ORDER BY a.id DESC LIMIT ?3"
        );
        let mut statement = self.conn.prepare(&sql)?;
        let rows = statement.query_map(params![asked.post, asked.before, PAGE as i64], |r| {
            let post: Option<i64> = r.get(7)?;
            let (creator, caption): (Option<String>, Option<String>) = (r.get(8)?, r.get(9)?);
            let (talk, text): (Option<i64>, Option<String>) = (r.get(10)?, r.get(11)?);
            Ok(Entry {
                id: r.get(0)?,
                at: r.get(1)?,
                kind: r.get(2)?,
                title: r.get(3)?,
                detail: r.get(4)?,
                failed: r.get(5)?,
                used: usage_from(r.get(6)?),
                post: post.map(|id| json!({"id": id, "creator": creator, "caption": caption})),
                question: talk.map(|id| json!({"conversation": id, "text": text})),
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Tokens and requests by kind of AI work: today, the last 7 and 30 days, and in all.
    pub fn activity_totals(&self) -> Result<Vec<Value>> {
        let since = [
            "unixepoch('now', 'localtime', 'start of day', 'utc')",
            "unixepoch('now', '-7 days')",
            "unixepoch('now', '-30 days')",
            "0",
        ];
        let sums: Vec<String> = since
            .iter()
            .flat_map(|since| {
                ["requests", "input", "output"].map(|what| {
                    format!("sum(iif(at >= {since}, json_extract(used, '$.{what}'), 0))")
                })
            })
            .collect();
        let sql = format!(
            "SELECT kind, {} FROM activity WHERE used IS NOT NULL GROUP BY kind ORDER BY sum(json_extract(used, '$.input')) DESC",
            sums.join(", ")
        );
        let mut statement = self.conn.prepare(&sql)?;
        let rows = statement.query_map([], |r| {
            let mut spans = Vec::new();
            for span in 0..since.len() {
                let at = |what: usize| r.get::<_, i64>(1 + span * 3 + what);
                spans.push(json!({"requests": at(0)?, "input": at(1)?, "output": at(2)?}));
            }
            Ok(json!({"kind": r.get::<_, String>(0)?, "spans": spans}))
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The newest question of a conversation.
    pub fn last_question(&self, conversation: i64) -> Option<i64> {
        let sql = "SELECT max(id) FROM questions WHERE conversation = ?";
        self.conn
            .query_row(sql, [conversation], |r| r.get(0))
            .ok()?
    }

    /// Removes entries older than this many days.
    pub fn forget_activity(&self, days: u32) -> Result<()> {
        let sql = "DELETE FROM activity WHERE at < unixepoch() - ? * 86400";
        self.conn.execute(sql, [days])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Section, sample, test_dir};

    fn db(name: &str) -> Db {
        let dir = test_dir(name);
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        crate::import::run(&mut db, &dir.join("export")).unwrap();
        db.conn.execute("DELETE FROM activity", []).unwrap();
        db
    }

    fn used(input: u64) -> Option<Usage> {
        Some(Usage {
            input,
            output: 5,
            requests: 1,
            ..Usage::default()
        })
    }

    fn titles(db: &Db, only: &str) -> Vec<String> {
        let asked = Asked {
            only,
            ..Asked::default()
        };
        let found = db.activity(&asked).unwrap();
        found.into_iter().map(|e| e.title).collect()
    }

    #[test]
    fn records_folder_changes_with_undo_and_redo() {
        let mut db = db("activity-folders");
        db.create_group("Boats", None, Section::Posts).unwrap();
        let label = db.undo_label().unwrap().unwrap();
        db.undo().unwrap();
        db.redo().unwrap();
        let wanted = [format!("Redo: {label}"), format!("Undo: {label}"), label];
        assert_eq!(titles(&db, "folders"), wanted);
        assert!(db.create_group("Boats", None, Section::Posts).is_err());
        assert_eq!(
            titles(&db, "").len(),
            3,
            "nothing happened, so nothing is recorded"
        );
    }

    #[test]
    fn shows_what_was_asked_for() {
        let db = db("activity-filter");
        db.log(Event::new(Kind::Import, "one"));
        db.log(Event::new(Kind::Runbook, "two").post(1).used(used(10)));
        let failed: Result<()> = Err("no network".into());
        db.log(
            Event::new(Kind::Prompt, "three")
                .post(1)
                .ended(&failed, false),
        );
        db.log(Event::new(Kind::Plan, "four").ended(&failed, true));
        db.log(Event::new(Kind::Prompt, "five").post(99_999));
        assert_eq!(titles(&db, ""), ["five", "four", "three", "two", "one"]);
        assert_eq!(titles(&db, "imports"), ["one"]);
        assert_eq!(titles(&db, "ai"), ["five", "four", "three", "two"]);
        assert_eq!(titles(&db, "problems"), ["three"]);
        assert!(
            db.activity(&Asked {
                only: "'); DROP",
                ..Asked::default()
            })
            .is_err()
        );
        let of_post = Asked {
            post: Some(1),
            ..Asked::default()
        };
        let found = db.activity(&of_post).unwrap();
        assert_eq!((found.len(), &*found[0].detail), (2, "no network"));
        assert_eq!(found[1].post.as_ref().unwrap()["id"], 1);
        let all = db.activity(&Asked::default()).unwrap();
        assert!(all[0].post.is_none(), "a post that is gone");
        assert_eq!((all[1].failed, &*all[1].detail), (false, STOPPED));
    }

    #[test]
    fn gives_long_lists_in_parts() {
        let db = db("activity-parts");
        for number in 0..PAGE + 5 {
            db.log(Event::new(Kind::Import, number.to_string()));
        }
        let first = db.activity(&Asked::default()).unwrap();
        let rest = Asked {
            before: first.last().map(|e| e.id),
            ..Asked::default()
        };
        let rest = db.activity(&rest).unwrap();
        assert_eq!((first.len(), rest.len(), &*rest[4].title), (PAGE, 5, "0"));
    }

    #[test]
    fn adds_up_tokens_by_kind_and_time_and_forgets_old_entries() {
        let db = db("activity-totals");
        db.log(Event::new(Kind::Question, "now").used(used(10)));
        db.log(Event::new(Kind::Question, "old").used(used(100)));
        db.log(Event::new(Kind::Plan, "plan").used(used(1)));
        db.log(Event::new(Kind::Import, "no tokens"));
        let old = "UPDATE activity SET at = unixepoch('now', '-20 days') WHERE title = 'old'";
        db.conn.execute(old, []).unwrap();
        let totals = db.activity_totals().unwrap();
        let input = |row: usize| -> Vec<i64> {
            let spans = totals[row]["spans"].as_array().unwrap();
            spans.iter().map(|s| s["input"].as_i64().unwrap()).collect()
        };
        assert_eq!((totals.len(), &totals[0]["kind"]), (2, &json!("question")));
        assert_eq!(
            (input(0), input(1)),
            (vec![10, 10, 110, 110], vec![1, 1, 1, 1])
        );
        db.forget_activity(10).unwrap();
        assert_eq!(titles(&db, "ai"), ["plan", "now"]);
    }
}
