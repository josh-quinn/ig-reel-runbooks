//! Makes runbooks from saved videos. reel-runbooks downloads, transcribes, checks and stores; a small model without tools
//! writes the text in between. It works on one reel at a time, so a stop or a limit keeps everything that is finished.

use crate::activity::{Event, Kind};
use crate::ai::{self, Output, last_line};
use crate::claude::{Claude, Usage};
use crate::db::{Filter, Post};
use crate::{Error, Result, config::Config, db::Db};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::collections::BTreeMap;
use std::os::unix::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Between the starts of two downloads, so that Instagram is not rushed.
const PAUSE: Duration = Duration::from_secs(if cfg!(test) { 0 } else { 20 });
/// For one command of reel-runbooks. Transcribing a long reel takes minutes.
const LIMIT: Duration = Duration::from_secs(900);

const WRITER: &str = "`rules` says what to write and in which format, and `brief` holds the reel. You have no tools: where the \
rules say to read or write a file, use `brief`, and let your whole reply be the body file. Start with its `---` line and write \
nothing before or after it. When `problems` is given, `last_answer` was refused for those reasons: reply with it corrected.";

/// The saved videos that have no runbook.
#[derive(Clone, Copy, PartialEq, Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Unmade {
    Waiting,
    /// Instagram shows these only to people who are logged in.
    Unavailable,
    /// These have no speech and no text on screen.
    Skipped,
}

/// What a choice of posts comes to.
#[derive(Default, Serialize)]
pub struct Plan {
    pub reels: Vec<i64>,
    pub made: usize,
    pub skipped: usize,
    /// Photos and carousels.
    pub others: Vec<i64>,
}

#[derive(Clone, Default, Serialize)]
pub struct Making {
    /// The reels still to do. The first one is being made.
    pub queue: Vec<i64>,
    pub step: &'static str,
    pub made: Vec<i64>,
    pub failed: BTreeMap<i64, String>,
    /// Why the run ended before its last reel.
    pub ended: Option<String>,
    /// What the texts of this run used.
    pub used: Option<Usage>,
}

#[derive(Serialize, PartialEq, Debug)]
pub struct Missing {
    pub name: String,
    pub install: String,
}

impl Unmade {
    /// Without reel-runbooks the file has none of its tables, and every video waits.
    fn condition(self, has_runbooks: bool) -> &'static str {
        match (self, has_runbooks) {
            (Unmade::Waiting, true) => {
                "kind = 'video' AND shortcode NOT IN (SELECT shortcode FROM notes) AND shortcode NOT IN
                 (SELECT shortcode FROM reels WHERE status IN ('unavailable', 'skipped'))"
            }
            (Unmade::Waiting, false) => "kind = 'video'",
            (Unmade::Unavailable, true) => {
                "shortcode IN (SELECT shortcode FROM reels WHERE status = 'unavailable')"
            }
            (Unmade::Skipped, true) => {
                "shortcode IN (SELECT shortcode FROM reels WHERE status = 'skipped')"
            }
            (_, false) => "0",
        }
    }
}

impl Db {
    pub fn unmade(&self, which: Unmade, text: &str) -> Result<Vec<Post>> {
        self.posts(&Filter {
            text,
            also: which.condition(self.has_runbooks()?),
            ..Filter::default()
        })
    }

    pub fn unmade_count(&self, which: Unmade) -> Result<i64> {
        let condition = which.condition(self.has_runbooks()?);
        let sql = format!("SELECT count(*) FROM posts WHERE {condition}");
        Ok(self.conn.query_row(&sql, [], |r| r.get(0))?)
    }

    pub fn plan(&self, posts: &[i64]) -> Result<Plan> {
        let has = self.has_runbooks()?;
        let sql = format!(
            "SELECT kind = 'video', {}, {} FROM posts WHERE id = ?",
            Unmade::Skipped.condition(has),
            if has {
                "shortcode IN (SELECT shortcode FROM notes)"
            } else {
                "0"
            },
        );
        let mut statement = self.conn.prepare(&sql)?;
        let mut plan = Plan::default();
        for post in posts {
            match statement.query_row([post], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))? {
                (_, _, true) => plan.made += 1,
                (_, true, _) => plan.skipped += 1,
                (false, _, _) => plan.others.push(*post),
                _ => plan.reels.push(*post),
            }
        }
        Ok(plan)
    }

    /// How far reel-runbooks came with a reel. Empty when it does not know it.
    pub fn reel_status(&self, shortcode: &str) -> Result<String> {
        if !self.has_runbooks()? {
            return Ok(String::new());
        }
        let sql = "SELECT status FROM reels WHERE shortcode = ?";
        let found = self.conn.query_row(sql, [shortcode], |r| r.get(0));
        Ok(found.optional()?.unwrap_or_default())
    }
}

/// Why no runbook came out.
enum Failure {
    Reel(Error),
    /// Every other reel would fail in the same way now.
    Run(&'static str),
}

impl From<Error> for Failure {
    fn from(error: Error) -> Failure {
        Failure::Reel(error)
    }
}

#[derive(Default)]
struct State {
    status: Making,
    running: bool,
    stop: bool,
}

#[derive(Clone)]
pub struct Maker {
    shared: Arc<Mutex<State>>,
    config: Arc<Config>,
}

impl Maker {
    pub(crate) fn new(config: Arc<Config>) -> Maker {
        Maker {
            shared: Arc::default(),
            config,
        }
    }

    pub fn status(&self) -> Making {
        self.state().status.clone()
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.shared.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The programs that are needed and not there, by the check of reel-runbooks itself.
    pub fn missing(&self) -> Result<Vec<Missing>> {
        let Ok(report) = self.tool(&["doctor"]) else {
            return Ok(vec![Missing {
                name: "reel-runbooks".into(),
                install: "in the ig-reel-runbooks folder: ./scripts/install.sh".into(),
            }]);
        };
        let missing = report.out.lines().filter_map(|line| {
            let claude = line.strip_prefix("optional, missing claude");
            let (name, install) = match claude {
                Some(rest) => ("claude", rest),
                None => line.strip_prefix("MISSING ")?.split_once(' ')?,
            };
            Some(Missing {
                name: name.into(),
                install: install.trim_start_matches([' ', '-', '>']).into(),
            })
        });
        Ok(missing.collect())
    }

    /// Starts a run, or adds to the one that is going on.
    pub fn make(&self, reels: Vec<i64>) -> Result<()> {
        if let [first, ..] = &self.missing()?[..] {
            return Err(format!("{} is missing. Install it: {}", first.name, first.install).into());
        }
        let mut state = self.state();
        if state.stop {
            return Err("The last run is still stopping. Try again in a moment.".into());
        }
        if !state.running {
            state.status = Making::default();
        }
        for reel in reels {
            state.status.failed.remove(&reel);
            if !state.status.queue.contains(&reel) {
                state.status.queue.push(reel);
            }
        }
        if !state.running {
            let mut db = Db::open(&self.config.database, &self.config.data_dir)?;
            state.running = true;
            let own = self.clone();
            std::thread::spawn(move || own.run(&mut db));
        }
        Ok(())
    }

    /// Drops everything waiting and ends the running step. The next run carries on from the last finished step.
    pub fn stop(&self) {
        let mut state = self.state();
        state.stop = state.running;
        state.status.queue.clear();
    }

    fn run(&self, db: &mut Db) {
        let mut last_download = None;
        loop {
            let mut made = false;
            while let Some(id) = self.first() {
                let before = self.state().status.used.clone();
                let done = self.one(db, id, &mut last_download);
                self.log(db, id, before, &done);
                made |= done.is_ok();
                self.done(id, done);
            }
            let built = if made {
                self.tool_ok(&["build"]).map(|_| ())
            } else {
                Ok(())
            };
            let mut state = self.state();
            if let (Err(error), false) = (built, state.stop) {
                state.status.ended = Some(format!(
                    "The runbooks are made, but the notes folder is not updated. {error}"
                ));
            }
            if state.stop || state.status.queue.is_empty() {
                state.running = false;
                state.stop = false;
                return;
            }
        }
    }

    /// `before` is what the run had used until this reel.
    fn log(
        &self,
        db: &Db,
        id: i64,
        before: Option<Usage>,
        done: &std::result::Result<(), Failure>,
    ) {
        let state = self.state();
        let used = state.status.used.clone();
        let used = used.and_then(|all| all.since(before.as_ref()));
        let ended = match done {
            Ok(()) => Ok(()),
            Err(Failure::Reel(why)) => Err(why.to_string().into()),
            Err(Failure::Run(why)) => Err((*why).into()),
        };
        let event = Event::new(Kind::Runbook, "New runbook").post(id).used(used);
        db.log(event.ended(&ended, state.stop));
    }

    fn first(&self) -> Option<i64> {
        self.state().status.queue.first().copied()
    }

    fn done(&self, id: i64, done: std::result::Result<(), Failure>) {
        let mut state = self.state();
        // A stop has emptied the queue, and ending a step on purpose is no failure.
        if done.is_ok() {
            state.status.made.push(id);
        } else if state.stop {
            return;
        }
        state.status.queue.retain(|other| *other != id);
        match done {
            Ok(()) => {}
            Err(Failure::Reel(error)) => {
                state.status.failed.insert(id, error.to_string());
            }
            Err(Failure::Run(why)) => {
                state.status.queue.clear();
                state.status.ended = Some(why.into());
            }
        }
    }

    fn one(
        &self,
        db: &mut Db,
        id: i64,
        last_download: &mut Option<Instant>,
    ) -> std::result::Result<(), Failure> {
        let post = db.post(id)?;
        let code = post.shortcode.as_str();
        let before = db.reel_status(code)?;
        if before == "noted" {
            return Ok(()); // made outside the app meanwhile
        }
        if before != "extracted" {
            self.hand_over(&post)?;
            self.pause(*last_download)?;
            *last_download = Some(Instant::now());
            self.step("Downloading and transcribing");
        }
        let fetched = self.tool(&["fetch", "--", code])?;
        if fetched.code == Some(3) {
            return Err(Failure::Run(
                "Instagram limits downloads for now. Finished runbooks are kept. Try the rest again in an hour or so.",
            ));
        }
        let status = db.reel_status(code)?;
        let why = match status.as_str() {
            "extracted" => {
                self.write(code, &fetched.out)?;
                db.file_runbooks()?;
                return Ok(());
            }
            "unavailable" => "Instagram shows this video only to people who are logged in.".into(),
            "skipped" => "There is no speech and no text on screen to write from.".into(),
            _ => failure(&fetched, code),
        };
        Err(Failure::Reel(why.into()))
    }

    /// Gives a post to reel-runbooks in the form of an Instagram export. One it already has stays as it is.
    fn hand_over(&self, post: &Post) -> Result<()> {
        let url = format!("https://www.instagram.com/reel/{}/", post.shortcode);
        let export = json!([{"timestamp": post.saved_at, "label_values": [
            {"label": "URL", "value": url}, {"label": "Username", "value": post.creator},
            {"label": "Caption", "value": post.caption}]}]);
        let file = self.config.data_dir.join("reel-runbooks-app.json");
        std::fs::write(&file, export.to_string())?;
        let imported = self.tool_ok(&["import", "--reels-only", &file.display().to_string()]);
        std::fs::remove_file(&file)?;
        imported.map(|_| ())
    }

    fn pause(&self, last_download: Option<Instant>) -> Result<()> {
        self.step("Waiting before the next download");
        while last_download.is_some_and(|last| last.elapsed() < PAUSE) {
            if self.state().stop {
                return Err("Stopped.".into());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        Ok(())
    }

    fn write(&self, code: &str, fetched: &str) -> Result<()> {
        let claude = Claude::new(&self.config, &self.config.runbook_model);
        let done = self.write_with(&claude, code, fetched);
        if let Some(used) = claude.used() {
            self.state().status.used.get_or_insert_default().add(used);
        }
        done
    }

    fn write_with(&self, claude: &Claude, code: &str, fetched: &str) -> Result<()> {
        let brief = Brief::read(code, fetched)?;
        let system = format!("{}\n{WRITER}", ai::RULES);
        let mut input = json!({"rules": brief.rules, "brief": brief.text});
        let mut corrected = false;
        loop {
            self.step("Writing");
            let answer = claude.ask(&system, &input, None, || self.state().stop)?;
            let answer = unfenced(answer.as_str().unwrap_or_default());
            if let Some(folder) = brief.body.parent() {
                std::fs::create_dir_all(folder)?;
            }
            std::fs::write(&brief.body, &answer)?;
            self.step("Checking");
            let checked =
                self.tool(&["assemble", "--", code, &brief.body.display().to_string()])?;
            if checked.code == Some(0) {
                return Ok(());
            }
            let problems: Vec<&str> = checked
                .err
                .lines()
                .map(|line| line.trim_start_matches("error: "))
                .collect();
            if corrected {
                let problems = problems.join("; ");
                return Err(format!("The text did not pass the check twice: {problems}").into());
            }
            input["last_answer"] = answer.into();
            input["problems"] = problems.into();
            corrected = true;
        }
    }

    fn step(&self, step: &'static str) {
        self.state().status.step = step;
    }

    fn tool(&self, arguments: &[&str]) -> Result<Output> {
        let mut command = Command::new(&self.config.runbooks_command);
        command.args(arguments).process_group(0);
        ai::output(command, String::new(), LIMIT, || self.state().stop)
    }

    fn tool_ok(&self, arguments: &[&str]) -> Result<Output> {
        let done = self.tool(arguments)?;
        match done.code {
            Some(0) => Ok(done),
            _ => Err(format!("reel-runbooks failed: {}", last_line(&done.err)).into()),
        }
    }
}

/// What `fetch` leaves for the writer of one reel.
struct Brief {
    rules: String,
    text: String,
    /// Where the written text belongs.
    body: PathBuf,
}

impl Brief {
    fn read(code: &str, fetched: &str) -> Result<Brief> {
        let batch = fetched
            .lines()
            .rev()
            .find_map(|line| line.strip_prefix("batch "));
        let batch = std::fs::read_to_string(batch.ok_or("reel-runbooks gave no brief.")?)?;
        let line = |start: &str| batch.lines().find_map(|line| line.strip_prefix(start));
        let rules = line("Read the rules first: ");
        let files = line(&format!("- {code}: read ")).and_then(|l| l.split_once("; write "));
        let (Some(rules), Some((parts, body))) = (rules, files) else {
            return Err("This version of reel-runbooks writes its briefs in another form.".into());
        };
        let parts: std::io::Result<Vec<String>> =
            parts.split(", ").map(std::fs::read_to_string).collect();
        Ok(Brief {
            rules: std::fs::read_to_string(rules)?,
            text: parts?.join("\n"),
            body: body.into(),
        })
    }
}

/// The text inside a code fence that the model put around its whole answer.
fn unfenced(answer: &str) -> String {
    let answer = answer.trim();
    let inside = answer
        .strip_prefix("```")
        .and_then(|rest| rest.split_once('\n')?.1.strip_suffix("```"));
    format!("{}\n", inside.unwrap_or(answer).trim())
}

/// The reason that `fetch` gave for one reel.
fn failure(fetched: &Output, code: &str) -> String {
    let start = format!("failed {code} ");
    let said = fetched.out.lines().find_map(|l| l.strip_prefix(&start));
    match said {
        Some(why) if !why.trim().is_empty() => why.trim().into(),
        _ => format!("reel-runbooks stopped: {}", last_line(&fetched.err)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::activity::Asked;
    use crate::db::Section;
    use crate::{import, runbooks, sample, test_dir};
    use serde_json::Value;
    use std::os::unix::fs::PermissionsExt;
    use std::path::Path;

    /// Plays both reel-runbooks and Claude, on the test's own database.
    const FAKE: &str = r##"#!/bin/sh
D=@DIR@
db() { sqlite3 -cmd '.timeout 5000' $D/app.db "$1"; }
if [ "$1" = -p ]; then
  cat >> $D/asked; printf '\n%s\n' "$*" >> $D/args
  tail -n 2 $D/asked | grep -q '"problems"' && [ -f $D/corrects ] && { cat $D/corrects; exit; }
  cat $D/answer; exit
fi
echo "$*" >> $D/calls
case "$1" in
doctor) cat $D/doctor; grep -q ^MISSING $D/doctor && exit 1;;
import) cp "$3" $D/export.json;;
fetch)
  if grep -qs $3 $D/slow; then sleep 60 & echo $! > $D/child; wait; fi
  if grep -qs $3 $D/limited; then echo 'rate limited, stopping'; exit 3; fi
  S=extracted; grep -qs $3 $D/hidden && S=unavailable; grep -qs $3 $D/silent && S=skipped; grep -qs $3 $D/broken && S=downloaded
  db "INSERT OR REPLACE INTO reels VALUES ('$3', 'u', 'by', 'cap', '2026-05-12', '$S')"
  [ $S = downloaded ] && echo "failed $3 extract: RuntimeError: whisper crashed"
  [ $S = extracted ] || exit 0
  echo 'THE RULES' > $D/rules.md; echo "part one of $3" > $D/$3-p1.md; echo 'part two' > $D/$3-p2.md
  printf '# Batch 1\nRead the rules first: %s\n\n- %s: read %s, %s; write %s\n' $D/rules.md $3 $D/$3-p1.md $D/$3-p2.md $D/bodies/$3.md > $D/batch-1.md
  echo "batch $D/batch-1.md";;
assemble)
  if grep -q BAD $4; then echo 'error: tab names have at most two words' >&2; exit 1; fi
  cp $4 $D/stored
  db "INSERT INTO notes VALUES ('$3', 'x', 'Made', 'In short', 'coding', 'guide', '- Why', '### Tab: Do', '[]', '');
      INSERT INTO note_topics VALUES ('$3', 'git'); UPDATE reels SET status = 'noted' WHERE shortcode = '$3'";;
esac
"##;
    const GOOD: &str =
        r#"{"is_error":false,"result":"```markdown\n---\ntool: x\n---\n# Made\n```"}"#;
    const BAD: &str = r#"{"is_error":false,"result":"---\nBAD\n---"}"#;

    struct Made {
        dir: PathBuf,
        db: Db,
        maker: Maker,
        videos: Vec<Post>,
    }

    fn setup(name: &str) -> Made {
        let dir = test_dir(name);
        sample::write(&dir.join("export")).unwrap();
        let fake = dir.join("fake");
        std::fs::write(&fake, FAKE.replace("@DIR@", &dir.display().to_string())).unwrap();
        std::fs::set_permissions(&fake, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::write(dir.join("answer"), GOOD).unwrap();
        std::fs::write(dir.join("doctor"), "ok ffmpeg\n").unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        runbooks::tests::tables(&db);
        let config = Config {
            ai_command: fake.display().to_string(),
            ai_model: "sonnet".into(),
            runbook_model: "haiku".into(),
            runbooks_command: fake.display().to_string(),
            ..Config::for_tests(&dir)
        };
        let videos = db
            .posts(&Filter {
                kind: "video",
                ..Filter::default()
            })
            .unwrap();
        assert!(videos.len() >= 4);
        Made {
            maker: Maker::new(Arc::new(config)),
            dir,
            db,
            videos,
        }
    }

    impl Made {
        fn mark(&self, file: &str, video: usize) {
            std::fs::write(self.dir.join(file), &self.videos[video].shortcode).unwrap();
        }

        fn run(&self, videos: &[usize]) -> Making {
            let reels = videos.iter().map(|v| self.videos[*v].id).collect();
            self.maker.make(reels).unwrap();
            self.finish()
        }

        fn finish(&self) -> Making {
            for _ in 0..400 {
                let state = self.maker.state();
                if !state.running {
                    return state.status.clone();
                }
                drop(state);
                std::thread::sleep(Duration::from_millis(25));
            }
            panic!("the run did not finish");
        }

        fn read(&self, file: &str) -> String {
            std::fs::read_to_string(self.dir.join(file)).unwrap_or_default()
        }

        fn titles(&self, which: Unmade) -> Vec<i64> {
            let posts = self.db.unmade(which, "").unwrap();
            posts.into_iter().map(|p| p.id).collect()
        }
    }

    #[test]
    fn makes_runbooks_and_files_them() {
        let mut t = setup("make");
        let status = t.run(&[0, 1]);
        let ids: Vec<i64> = t.videos[..2].iter().map(|v| v.id).collect();
        assert_eq!(status.made, ids);
        assert!(status.failed.is_empty() && status.ended.is_none() && status.queue.is_empty());
        t.db.file_runbooks().unwrap();
        let groups = t.db.groups(Section::Runbooks).unwrap();
        assert!(
            groups
                .iter()
                .any(|g| g.path == "Coding / Git" && g.count == 2)
        );
        let (a, b) = (&t.videos[0].shortcode, &t.videos[1].shortcode);
        let calls: Vec<String> = t
            .read("calls")
            .lines()
            .map(|l| l.split(' ').take(3).collect::<Vec<_>>().join(" "))
            .collect();
        let calls: Vec<&str> = calls
            .iter()
            .map(|c| if c.starts_with("import") { "import" } else { c })
            .collect();
        let (fetch, assemble) = (
            |c: &str| format!("fetch -- {c}"),
            |c: &str| format!("assemble -- {c}"),
        );
        assert_eq!(
            calls,
            [
                "doctor",
                "import",
                &fetch(a),
                &assemble(a),
                "import",
                &fetch(b),
                &assemble(b),
                "build"
            ]
        );
        let calls = t.read("calls").len();
        assert_eq!(
            t.run(&[0]).made,
            ids[..1],
            "one that exists already is not made again"
        );
        assert!(!t.read("calls")[calls..].contains("fetch"));
        assert_eq!(
            t.read("stored"),
            "---\ntool: x\n---\n# Made\n",
            "the fence around the answer is not part of it"
        );
    }

    #[test]
    fn hands_over_the_post_and_gives_the_writer_no_tools() {
        let t = setup("make-input");
        t.run(&[0]);
        let export: Value = serde_json::from_str(&t.read("export.json")).unwrap();
        let values: Vec<&str> = export[0]["label_values"]
            .as_array()
            .unwrap()
            .iter()
            .map(|v| v["value"].as_str().unwrap())
            .collect();
        let video = &t.videos[0];
        let url = format!("https://www.instagram.com/reel/{}/", video.shortcode);
        assert_eq!(values, [url.as_str(), &video.creator, &video.caption]);
        assert_eq!(export[0]["timestamp"], video.saved_at);
        let args = t.read("args");
        assert!(args.contains("--tools  --strict-mcp-config") && args.contains("--model haiku"));
        let asked = t.read("asked");
        assert!(
            asked.contains("THE RULES")
                && asked.contains("part one of")
                && asked.contains("part two")
        );
    }

    #[test]
    fn adds_up_what_the_texts_used() {
        let t = setup("make-used");
        let mut answer: serde_json::Value = serde_json::from_str(GOOD).unwrap();
        answer["modelUsage"] = crate::claude::tests::spent(1000, 200);
        std::fs::write(t.dir.join("answer"), answer.to_string()).unwrap();
        let used = t.run(&[0, 1]).used.unwrap();
        assert_eq!((used.input, used.output, used.requests), (2000, 400, 2));
        let made = t.db.activity(&Asked::default()).unwrap();
        let each: Vec<_> = made.iter().filter_map(|e| e.used.as_ref()).collect();
        assert_eq!(each.len(), 2);
        assert!(
            each.iter()
                .all(|used| (used.input, used.requests) == (1000, 1))
        );
    }

    #[test]
    fn a_refused_answer_gets_one_correction() {
        let t = setup("make-correct");
        std::fs::write(t.dir.join("answer"), BAD).unwrap();
        std::fs::write(t.dir.join("corrects"), GOOD).unwrap();
        assert_eq!(t.run(&[0]).made.len(), 1);
        assert!(t.read("asked").contains("tab names have at most two words"));
        std::fs::write(t.dir.join("corrects"), BAD).unwrap();
        let status = t.run(&[1]);
        assert!(status.failed[&t.videos[1].id].contains("tab names have at most two words"));
        assert_eq!(t.read("args").matches("--model").count(), 4);
        assert!(t.titles(Unmade::Waiting).contains(&t.videos[1].id));
    }

    #[test]
    fn one_failed_reel_does_not_stop_the_others() {
        let t = setup("make-fail");
        t.mark("hidden", 0);
        t.mark("silent", 1);
        t.mark("broken", 2);
        let status = t.run(&[0, 1, 2, 3]);
        let ids: Vec<i64> = t.videos.iter().map(|v| v.id).collect();
        assert_eq!(status.made, [ids[3]]);
        assert!(status.failed[&ids[0]].contains("logged in"));
        assert!(status.failed[&ids[1]].contains("no speech"));
        assert!(status.failed[&ids[2]].contains("whisper crashed"));
        assert_eq!(t.titles(Unmade::Unavailable), [ids[0]]);
        assert_eq!(t.titles(Unmade::Skipped), [ids[1]]);
        assert_eq!(t.titles(Unmade::Waiting), [&ids[2..3], &ids[4..]].concat());
        // Instagram now serves the first one, so asking again makes it.
        std::fs::remove_file(t.dir.join("hidden")).unwrap();
        let again = t.run(&[0]);
        assert_eq!(again.made, [ids[0]]);
        assert!(!again.failed.contains_key(&ids[0]));
        assert!(t.titles(Unmade::Unavailable).is_empty());
    }

    #[test]
    fn a_rate_limit_ends_the_run_and_keeps_what_is_finished() {
        let t = setup("make-limit");
        t.mark("limited", 1);
        let status = t.run(&[0, 1, 2]);
        assert_eq!(status.made, [t.videos[0].id]);
        assert!(status.ended.unwrap().contains("Instagram"));
        assert!(status.queue.is_empty() && status.failed.is_empty());
        assert!(
            t.read("calls").ends_with("build\n"),
            "the finished one is in the notes folder"
        );
        assert!(!t.read("calls").contains(&t.videos[2].shortcode));
        assert!(
            t.titles(Unmade::Waiting)
                .starts_with(&[t.videos[1].id, t.videos[2].id])
        );
    }

    #[test]
    fn a_stop_ends_the_download_with_all_its_programs() {
        let t = setup("make-stop");
        t.mark("slow", 0);
        let ids = vec![t.videos[0].id, t.videos[1].id];
        t.maker.make(ids).unwrap();
        let alive = |t: &Made| {
            Command::new("kill")
                .args(["-0", t.read("child").trim()])
                .output()
                .unwrap()
                .status
                .success()
        };
        for _ in 0..300 {
            if !t.read("child").is_empty() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(alive(&t));
        t.maker.stop();
        let status = t.finish();
        assert!(status.queue.is_empty() && status.made.is_empty() && status.failed.is_empty());
        std::thread::sleep(Duration::from_millis(100));
        assert!(!alive(&t));
        std::fs::remove_file(t.dir.join("slow")).unwrap();
        assert_eq!(t.run(&[0]).made.len(), 1, "the next run carries on");
    }

    #[test]
    fn a_choice_of_posts_leaves_out_what_cannot_be_made() {
        let t = setup("make-plan");
        runbooks::tests::add(&t.db, &t.videos[0].shortcode, "Done", "coding", &[], "x");
        t.db.conn
            .execute(
                "INSERT INTO reels VALUES (?, 'u', 'by', 'cap', '', 'skipped')",
                [&t.videos[1].shortcode],
            )
            .unwrap();
        let all = t.db.posts(&Filter::default()).unwrap();
        let plan =
            t.db.plan(&all.iter().map(|p| p.id).collect::<Vec<_>>())
                .unwrap();
        assert_eq!((plan.made, plan.skipped), (1, 1));
        assert_eq!(plan.reels.len(), t.videos.len() - 2);
        assert_eq!(plan.others.len(), all.len() - t.videos.len());
        assert_eq!(t.titles(Unmade::Waiting), plan.reels);
        assert_eq!(t.db.unmade(Unmade::Waiting, "zzz").unwrap().len(), 0);
    }

    #[test]
    fn without_the_other_tool_every_video_waits() {
        let dir = test_dir("make-none");
        sample::write(&dir.join("export")).unwrap();
        let mut db = Db::open(&dir.join("app.db"), &dir).unwrap();
        import::run(&mut db, &dir.join("export")).unwrap();
        let waiting = db.unmade(Unmade::Waiting, "").unwrap();
        assert!(!waiting.is_empty() && waiting.iter().all(|p| p.kind == "video"));
        assert!(db.unmade(Unmade::Skipped, "").unwrap().is_empty());
        let ids: Vec<i64> = waiting.iter().map(|p| p.id).collect();
        assert_eq!(db.plan(&ids).unwrap().reels, ids);
    }

    #[test]
    fn says_what_to_install_before_anything_is_downloaded() {
        let t = setup("make-missing");
        std::fs::write(t.dir.join("doctor"), "ok yt-dlp\nMISSING ffmpeg  ->  brew install ffmpeg\noptional, missing node  ->  brew install node\n").unwrap();
        let missing = t.maker.missing().unwrap();
        assert_eq!(
            missing,
            [Missing {
                name: "ffmpeg".into(),
                install: "brew install ffmpeg".into()
            }]
        );
        assert!(
            t.maker
                .make(vec![t.videos[0].id])
                .unwrap_err()
                .to_string()
                .contains("brew install ffmpeg")
        );
        assert_eq!(t.read("calls"), "doctor\ndoctor\n");
        let mut config = Config::clone(&t.maker.config);
        config.runbooks_command = Path::new("/nonexistent/reel-runbooks")
            .display()
            .to_string();
        let missing = Maker::new(Arc::new(config)).missing().unwrap();
        assert!(missing[0].install.contains("install.sh"));
    }
}
