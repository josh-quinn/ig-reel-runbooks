//! Brings new posts and placements from Instagram into the library. A program outside the app reads Instagram, because it has
//! the login; it leaves an export folder that holds only what is new. Nothing is imported before that folder is complete.

use crate::activity::{Event, Kind};
use crate::config::{Config, path};
use crate::import::{self, Done};
use crate::{Result, ai, db::Db};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

/// A full update of a few thousand posts takes about ten minutes.
const LIMIT: Duration = Duration::from_secs(3600);

#[derive(Clone, Default, Serialize)]
pub struct Updating {
    pub running: bool,
    pub full: bool,
    pub step: String,
    /// New posts found so far.
    pub found: usize,
    /// What the last run of this session added: posts, and placements in folders.
    pub added: Option<(usize, usize)>,
    /// Why the last run of this session ended early.
    pub ended: Option<String>,
    /// The command that renews the login, when that is what is needed.
    pub login: Option<String>,
}

#[derive(Default)]
struct State {
    status: Updating,
    stop: bool,
}

#[derive(Clone)]
pub struct Updater {
    shared: Arc<Mutex<State>>,
    config: Arc<Config>,
}

impl Updater {
    pub(crate) fn new(config: Arc<Config>) -> Updater {
        Updater {
            shared: Arc::default(),
            config,
        }
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    pub fn status(&self) -> Updating {
        let mut status = self.state().status.clone();
        if status.running
            && let Ok(text) = std::fs::read(self.folder().join("export/progress.json"))
            && let Ok(progress) = serde_json::from_slice::<Value>(&text)
        {
            status.step = progress["step"].as_str().unwrap_or_default().into();
            status.found = progress["new"].as_u64().unwrap_or(0) as usize;
        }
        status
    }

    /// Why there is no program to run: none is named, or a file the command names is not there.
    pub fn unavailable(&self) -> Option<String> {
        let file = self.config.file.display();
        let mut words = self.config.update_command.split_whitespace();
        let Some(program) = words.next() else {
            return Some(format!("Set update_command in {file} first."));
        };
        let found = if program.contains('/') {
            Path::new(program).exists()
        } else {
            std::env::var_os("PATH")
                .is_some_and(|dirs| std::env::split_paths(&dirs).any(|d| d.join(program).is_file()))
        };
        let gone = (!found)
            .then_some(program)
            .or_else(|| words.find(|w| w.starts_with('/') && !Path::new(w).exists()))?;
        Some(format!(
            "{gone}, named by update_command in {file}, is not there."
        ))
    }

    pub fn settings_file(&self) -> String {
        self.config.file.display().to_string()
    }

    /// Imports Instagram's own `saved_posts.json`, with `saved_collections.json` when it is given. It is not recorded as an update, so the program, if one
    /// comes later, does not take it for its last run.
    pub fn from_file(&self, db: &mut Db, chosen: &Value) -> Result<Done> {
        let posts = &chosen["posts"];
        let is_post = |post: &Value| {
            let values = post["label_values"].as_array().into_iter().flatten();
            values.into_iter().any(|v| {
                v["label"] == "URL"
                    && v["value"]
                        .as_str()
                        .is_some_and(|url| url.starts_with("https://www.instagram.com/"))
            })
        };
        if !posts.as_array().is_some_and(|all| all.iter().any(is_post)) {
            return Err("That file holds no saved posts. Choose saved_posts.json.".into());
        }
        let folder = self.config.data_dir.join("chosen");
        std::fs::create_dir_all(&folder)?;
        std::fs::write(folder.join("saved_posts.json"), posts.to_string())?;
        if chosen["collections"].is_array() {
            let listed = chosen["collections"].to_string();
            std::fs::write(folder.join("saved_collections.json"), listed)?;
        }
        let done = import::run(db, &folder);
        std::fs::remove_dir_all(&folder)?;
        if done.is_err() {
            db.log(Event::new(Kind::Import, "Import from a file").ended(&done, false));
        }
        done
    }

    /// Starts an update. A full one reads everything instead of stopping at what is known.
    pub fn start(&self, full: bool) -> Result<()> {
        if let Some(why) = self.unavailable() {
            return Err(why.into());
        }
        let mut state = self.state();
        if state.status.running {
            return Err("An update is already running.".into());
        }
        let mut db = Db::open(&self.config.database, &self.config.data_dir)?;
        state.stop = false;
        state.status = Updating {
            running: true,
            full,
            ..Updating::default()
        };
        let own = self.clone();
        std::thread::spawn(move || {
            let done = own.run(&mut db, full);
            let _ = std::fs::remove_dir_all(own.folder());
            let mut state = own.state();
            // An update that ended well is recorded with what it brought.
            if done.is_err() {
                let event = Event::new(Kind::Import, "Update from Instagram");
                db.log(event.ended(&done, state.stop));
            }
            state.status.running = false;
            match done {
                Ok(done) => state.status.added = Some((done.new, done.placed)),
                // Ending it on purpose is no failure.
                Err(_) if state.stop => {}
                Err(why) => state.status.ended = Some(why.to_string()),
            }
        });
        Ok(())
    }

    pub fn stop(&self) {
        self.state().stop = true;
    }

    /// Holds the request and what the program finds, during an update only.
    fn folder(&self) -> PathBuf {
        self.config.data_dir.join("update")
    }

    fn run(&self, db: &mut Db, full: bool) -> Result<Done> {
        let started_at = db.conn.query_row("SELECT unixepoch()", [], |r| r.get(0))?;
        let (request, export) = (
            self.folder().join("request.json"),
            self.folder().join("export"),
        );
        let _ = std::fs::remove_dir_all(self.folder());
        std::fs::create_dir_all(&export)?;
        std::fs::write(&request, db.update_request(full)?.to_string())?;
        let mut words = self.config.update_command.split_whitespace();
        let program = path(words.next().unwrap_or_default().into())?;
        let mut command = Command::new(program);
        for word in words {
            command.arg(path(word.into())?);
        }
        command
            .arg("--update")
            .arg(request)
            .arg("--out")
            .arg(&export)
            .process_group(0);
        let done = ai::output(command, String::new(), LIMIT, || self.state().stop)?;
        match done.code {
            Some(0) if self.state().stop => Err("Stopped.".into()),
            Some(0) => import::update(db, &export, full, started_at),
            Some(3) => {
                let login = format!("{} --login", self.config.update_command);
                self.state().status.login = Some(login);
                Err("Your Instagram login has expired.".into())
            }
            Some(4) => Err("Instagram limits requests for now. Try again in a few hours.".into()),
            _ => Err(ai::last_line(&done.err).into()),
        }
    }
}

impl Db {
    /// When the last update and the last full one finished.
    pub fn last_updates(&self) -> Result<Value> {
        let sql = "SELECT max(finished_at), max(iif(full, finished_at, NULL)) FROM updates";
        let (any, full): (Option<i64>, Option<i64>) = self
            .conn
            .query_row(sql, [], |r| Ok((r.get(0)?, r.get(1)?)))?;
        Ok(json!({"any": any, "full": full}))
    }

    /// What the program needs to know to find only what is new. docs/adr/0009 describes the fields.
    fn update_request(&self, full: bool) -> Result<Value> {
        let since = "SELECT max(ifnull((SELECT max(saved_at) FROM posts), 0), ifnull((SELECT max(started_at) FROM updates), 0))";
        let since: i64 = self.conn.query_row(since, [], |r| r.get(0))?;
        let mut known = self.conn.prepare("SELECT shortcode FROM posts")?;
        let known: Vec<String> = known
            .query_map([], |r| r.get(0))?
            .collect::<rusqlite::Result<_>>()?;
        let numbers = |sql: &str| -> Result<BTreeMap<String, i64>> {
            let mut statement = self.conn.prepare(sql)?;
            let rows = statement.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
            Ok(rows.collect::<rusqlite::Result<_>>()?)
        };
        Ok(json!({
            "full": full, "known": known, "since": since,
            "counts": numbers("SELECT source_id, count FROM collection_counts")?,
            "placed": numbers("SELECT f.name, count(*) FROM imported i JOIN folders f ON f.id = i.folder_id
                               WHERE f.section = 'posts' GROUP BY f.name")?,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Filter, sample, test_dir};
    use std::os::unix::fs::PermissionsExt;

    /// Stands in for the program that reads Instagram: finds one new post in the collection Food.
    const FAKE: &str = r##"#!/bin/sh
D=@DIR@
[ "$1 $2 $4" = "me --update --out" ] || { echo "wrong arguments $*" >&2; exit 9; }
cp "$3" $D/request
mkdir -p "$5/folders"
echo '{"step": "Reading posts", "new": 1}' > "$5/progress.json"
while [ -e $D/slow ]; do sleep 0.05; done
if [ -e $D/refuse ]; then echo "12 lines before" >&2; echo "Stopped: some reason." >&2; exit $(cat $D/refuse); fi
echo '[{"timestamp": 2000000000, "label_values": [{"label": "URL", "value": "https://www.instagram.com/p/NEW1/"}]}]' > "$5/saved_posts.json"
echo '{"shortcode": "NEW1", "saved_at_exact": false, "media": {}}' > "$5/metadata.jsonl"
cp "$5/saved_posts.json" "$5/folders/Food.json"
echo '[{"name": "Food", "ids": ["17"], "file": "Food.json", "counts": {"17": 9}}]' > "$5/collections.json"
"##;

    struct Setup {
        dir: PathBuf,
        db: Db,
        updater: Updater,
    }

    fn setup(name: &str) -> Setup {
        let dir = test_dir(name);
        sample::write(&dir.join("export")).unwrap();
        let fake = dir.join("fake");
        std::fs::write(&fake, FAKE.replace("@DIR@", &dir.display().to_string())).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let config = Config {
            update_command: format!("{} me", fake.display()),
            ..Config::for_tests(&dir)
        };
        Setup {
            updater: Updater::new(Arc::new(config)),
            dir,
            db,
        }
    }

    impl Setup {
        fn finish(&self) -> Updating {
            self.wait(|s| !s.running)
        }

        fn wait(&self, until: impl Fn(&Updating) -> bool) -> Updating {
            for _ in 0..400 {
                let status = self.updater.status();
                if until(&status) {
                    return status;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("the update did not get there");
        }

        fn posts(&self) -> usize {
            self.db.posts(&Filter::default()).unwrap().len()
        }

        fn request(&self) -> Value {
            serde_json::from_str(&std::fs::read_to_string(self.dir.join("request")).unwrap())
                .unwrap()
        }
    }

    #[test]
    fn adds_what_is_new_and_remembers_it_for_the_next_time() {
        let t = setup("updating");
        assert_eq!(
            t.db.last_updates().unwrap(),
            json!({"any": null, "full": null})
        );
        t.updater.start(false).unwrap();
        let status = t.finish();
        assert_eq!((status.added, status.ended), (Some((1, 1)), None));
        assert_eq!(t.posts(), 13);
        let request = t.request();
        assert_eq!(request["known"].as_array().unwrap().len(), 12);
        assert_eq!(
            request["since"], 1_790_000_000,
            "the newest date in the library"
        );
        assert_eq!(
            (&request["full"], &request["counts"]),
            (&json!(false), &json!({}))
        );
        assert_eq!(request["placed"]["Food"], 3);
        assert!(
            !t.dir.join("update").exists(),
            "the folder in between is gone"
        );

        t.updater.start(true).unwrap();
        assert_eq!(t.finish().added, Some((0, 0)));
        let request = t.request();
        assert_eq!(
            (&request["full"], &request["counts"]),
            (&json!(true), &json!({"17": 9}))
        );
        let last = t.db.last_updates().unwrap();
        assert!(
            last["any"].as_i64() > Some(1_700_000_000) && last["full"] == last["any"],
            "{last}"
        );
    }

    #[test]
    fn says_why_it_was_refused_and_changes_nothing() {
        let t = setup("updating-refused");
        let run = |code: &str| {
            std::fs::write(t.dir.join("refuse"), code).unwrap();
            t.updater.start(false).unwrap();
            t.finish()
        };
        let login = run("3");
        assert_eq!(
            login.login,
            Some(format!("{}/fake me --login", t.dir.display()))
        );
        assert!(login.ended.unwrap().contains("login"));
        let limit = run("4");
        assert_eq!(limit.login, None);
        assert!(limit.ended.unwrap().contains("hours"));
        assert_eq!(run("1").ended.unwrap(), "Stopped: some reason.");
        assert_eq!(t.posts(), 12);
        assert_eq!(t.db.last_updates().unwrap()["any"], Value::Null);
    }

    #[test]
    fn one_at_a_time_shows_progress_and_stops() {
        let t = setup("updating-stop");
        std::fs::write(t.dir.join("slow"), "").unwrap();
        t.updater.start(false).unwrap();
        let status = t.wait(|s| s.found == 1);
        assert_eq!(
            (status.running, status.step.as_str()),
            (true, "Reading posts")
        );
        assert!(t.updater.start(false).is_err());
        t.updater.stop();
        let status = t.finish();
        assert_eq!(
            (status.added, status.ended),
            (None, None),
            "a stop is no failure"
        );
        assert_eq!(t.posts(), 12);
        std::fs::remove_file(t.dir.join("slow")).unwrap();
        t.updater.start(false).unwrap();
        assert_eq!(t.finish().added, Some((1, 1)));
    }

    #[test]
    fn a_program_whose_file_is_gone_is_not_there() {
        let dir = test_dir("updating-gone");
        let script = dir.join("mine.py");
        let with = |command: String| {
            let mut config = Config::for_tests(&dir);
            config.update_command = command;
            Updater::new(Arc::new(config))
        };
        let gone = with(format!("/bin/sh {} me", script.display()));
        let why = gone.start(false).unwrap_err().to_string();
        assert!(why.contains("mine.py"), "{why}");
        assert!(
            with("no-such-program-anywhere".into())
                .unavailable()
                .is_some()
        );
        std::fs::write(&script, "").unwrap();
        assert_eq!(gone.unavailable(), None);
        assert_eq!(with("sh -c true".into()).unavailable(), None);
    }

    #[test]
    fn explains_the_setting_when_there_is_none() {
        let dir = test_dir("updating-none");
        let updater = Updater::new(Arc::new(Config::for_tests(&dir)));
        let why = updater.start(false).unwrap_err().to_string();
        assert!(
            why.contains("update_command") && why.contains("config.yaml"),
            "{why}"
        );
        assert!(!updater.status().running);
    }
}
