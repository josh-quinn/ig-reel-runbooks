use crate::Result;
use std::path::{Path, PathBuf};

const DEFAULT: &str = "\
# Pictures.
data_dir: ~/development/reel-runbooks-data
# Posts, folders and runbooks. Empty means the database of the reel-runbooks command (config.yaml beside this file).
database:
port: 8737
# Claude Code, used for prompts and suggestions. It runs with no tools.
ai_command: claude
ai_model: sonnet
# How hard Claude thinks: low, medium, high, xhigh or max. More takes longer and uses more tokens.
ai_effort: medium
# Writes new runbooks. A small model does this well for about a tenth of the price.
runbook_model: haiku
# reel-runbooks, which downloads, transcribes and keeps the runbooks.
runbooks_command: reel-runbooks
# Finds the videos and carousels of public posts, which then play in the app without being stored. Empty uses Instagram's own player.
media_command: yt-dlp
# yes gets the posts on screen ready, so they start at once. no asks Instagram only when you press play.
media_ahead: yes
# After how many days Activity forgets an entry. Empty keeps all of them.
activity_days:
# Optional. A command that takes a video path and prints its words, and the folder holding <shortcode>.mp4 files.
transcribe_command:
videos_dir:
# Optional. The program behind Update, with its arguments. It gets --update <request> --out <folder>; see docs/adr/0009.
update_command:
";

const EFFORTS: [&str; 5] = ["low", "medium", "high", "xhigh", "max"];

#[derive(Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub database: PathBuf,
    pub port: u16,
    pub ai_command: String,
    pub ai_model: String,
    pub ai_effort: String,
    pub runbook_model: String,
    pub runbooks_command: String,
    pub media_command: String,
    pub media_ahead: bool,
    pub activity_days: Option<u32>,
    pub transcribe_command: String,
    pub videos_dir: Option<PathBuf>,
    pub update_command: String,
    /// Where these settings come from.
    pub file: PathBuf,
}

impl Config {
    /// `TOOLS_CONFIG`, else `~/.config/jq-tools`.
    pub fn root() -> Result<PathBuf> {
        match std::env::var_os("TOOLS_CONFIG") {
            Some(dir) => Ok(dir.into()),
            None => Ok(home()?.join(".config/jq-tools")),
        }
    }

    /// Reads the config file, creating it on first run. It is never rewritten.
    pub fn load(root: &Path) -> Result<Config> {
        let file = root.join("reel-runbooks/app.yaml");
        if !file.exists() {
            std::fs::create_dir_all(root.join("reel-runbooks"))?;
            std::fs::write(&file, DEFAULT)?;
        }
        let text = std::fs::read_to_string(&file)?;
        let value = |key: &str| {
            setting(&text, key)
                .or_else(|| setting(DEFAULT, key))
                .unwrap_or_default()
        };
        let effort = value("ai_effort");
        if !EFFORTS.contains(&effort.as_str()) {
            return Err(format!("ai_effort has to be one of: {}.", EFFORTS.join(", ")).into());
        }
        let videos = value("videos_dir");
        let data_dir = path(value("data_dir"))?;
        let database = match value("database") {
            own if !own.is_empty() => path(own)?,
            _ => tool_database(root)?,
        };
        Ok(Config {
            data_dir,
            database,
            port: value("port").parse()?,
            ai_command: value("ai_command"),
            ai_model: value("ai_model"),
            ai_effort: effort,
            runbook_model: value("runbook_model"),
            runbooks_command: value("runbooks_command"),
            media_command: value("media_command"),
            media_ahead: value("media_ahead") != "no",
            activity_days: match value("activity_days") {
                days if days.is_empty() => None,
                days => Some(
                    days.parse()
                        .map_err(|_| "activity_days has to be a number of days.")?,
                ),
            },
            transcribe_command: value("transcribe_command"),
            videos_dir: if videos.is_empty() {
                None
            } else {
                Some(path(videos)?)
            },
            update_command: value("update_command"),
            file,
        })
    }
}

fn setting(text: &str, key: &str) -> Option<String> {
    text.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(k, _)| k.trim() == key)
        .map(|(_, v)| v.trim().trim_matches('"').to_string())
}

/// The database that reel-runbooks uses: from its config file, else its default, so both open one file
/// whichever of them starts first.
fn tool_database(root: &Path) -> Result<PathBuf> {
    let text = std::fs::read_to_string(root.join("reel-runbooks/config.yaml")).unwrap_or_default();
    let value = |key| setting(&text, key).filter(|v| !v.is_empty());
    Ok(match value("db_path") {
        Some(file) => path(file)?,
        None => path(value("kb_path").unwrap_or_else(|| "~/development/reel-kb".into()))?
            .join("reel-runbooks.db"),
    })
}

pub(crate) fn path(text: String) -> Result<PathBuf> {
    Ok(match text.strip_prefix("~/") {
        Some(rest) => home()?.join(rest),
        None => text.into(),
    })
}

fn home() -> Result<PathBuf> {
    Ok(std::env::var_os("HOME").ok_or("HOME is not set")?.into())
}

#[cfg(test)]
impl Config {
    /// Everything in one folder, and no program that exists.
    pub(crate) fn for_tests(dir: &Path) -> Config {
        Config {
            data_dir: dir.into(),
            database: dir.join("app.db"),
            port: 0,
            ai_command: "/nonexistent/ai".into(),
            ai_model: String::new(),
            ai_effort: "medium".into(),
            runbook_model: String::new(),
            runbooks_command: "/nonexistent/runbooks".into(),
            media_command: "/nonexistent/media".into(),
            media_ahead: false,
            activity_days: None,
            transcribe_command: String::new(),
            videos_dir: None,
            update_command: String::new(),
            file: dir.join("config.yaml"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn creates_once_and_keeps_edits() {
        let root = crate::test_dir("config");
        assert_eq!(Config::load(&root).unwrap().port, 8737);
        let file = root.join("reel-runbooks/app.yaml");
        std::fs::write(&file, "port: 9000\n").unwrap();
        let config = Config::load(&root).unwrap();
        assert_eq!(config.port, 9000);
        assert_eq!(config.ai_command, "claude");
        assert_eq!(config.ai_effort, "medium");
        assert_eq!(config.videos_dir, None);
        assert_eq!(
            (config.media_command.as_str(), config.media_ahead),
            ("yt-dlp", true)
        );
        assert!(config.data_dir.ends_with("development/reel-runbooks-data"));
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "port: 9000\n");
        std::fs::write(&file, "media_command:\nmedia_ahead: no\n").unwrap();
        let config = Config::load(&root).unwrap();
        assert_eq!(
            (config.media_command.as_str(), config.media_ahead),
            ("", false)
        );
    }

    #[test]
    fn keeps_the_activity_unless_told_otherwise() {
        let root = crate::test_dir("config-activity");
        assert_eq!(Config::load(&root).unwrap().activity_days, None);
        let file = root.join("reel-runbooks/app.yaml");
        std::fs::write(&file, "activity_days: 90\n").unwrap();
        assert_eq!(Config::load(&root).unwrap().activity_days, Some(90));
        std::fs::write(&file, "activity_days: soon\n").unwrap();
        assert!(Config::load(&root).is_err());
    }

    #[test]
    fn refuses_an_effort_that_claude_does_not_know() {
        let root = crate::test_dir("config-effort");
        Config::load(&root).unwrap();
        let file = root.join("reel-runbooks/app.yaml");
        std::fs::write(&file, "ai_effort: high\n").unwrap();
        assert_eq!(Config::load(&root).unwrap().ai_effort, "high");
        std::fs::write(&file, "ai_effort: hihg\n").unwrap();
        let why = Config::load(&root).err().unwrap().to_string();
        assert!(why.contains("low, medium, high"));
    }

    #[test]
    fn follows_the_database_of_reel_runbooks() {
        let root = crate::test_dir("config-database");
        let database = || Config::load(&root).unwrap().database;
        assert!(database().ends_with("development/reel-kb/reel-runbooks.db"));
        let other = root.join("reel-runbooks/config.yaml");
        std::fs::write(&other, "# notes\nkb_path: /tmp/kb\ndb_path: \"\"\n").unwrap();
        assert_eq!(database(), Path::new("/tmp/kb/reel-runbooks.db"));
        std::fs::write(&other, "kb_path: /tmp/kb\ndb_path: /tmp/state.db\n").unwrap();
        assert_eq!(database(), Path::new("/tmp/state.db"));
        std::fs::write(
            root.join("reel-runbooks/app.yaml"),
            "database: /tmp/own.db\n",
        )
        .unwrap();
        assert_eq!(database(), Path::new("/tmp/own.db"));
    }
}
