use crate::Result;
use std::path::{Path, PathBuf};

const DEFAULT: &str = "\
# Pictures.
data_dir: ~/development/saved-organiser-data
# Posts, folders and runbooks. Empty means the database of reel-runbooks, or stash.db in data_dir without that tool.
database:
port: 8737
# Claude Code, used for prompts and suggestions. It runs with no tools.
ai_command: claude
ai_model: sonnet
# Writes new runbooks. A small model does this well for about a tenth of the price.
runbook_model: haiku
# reel-runbooks, which downloads, transcribes and keeps the runbooks.
runbooks_command: reel-runbooks
# Optional. A command that takes a video path and prints its words, and the folder holding <shortcode>.mp4 files.
transcribe_command:
videos_dir:
# Optional. The program behind Update, with its arguments. It gets --update <request> --out <folder>; see docs/adr/0009.
update_command:
";

#[derive(Clone)]
pub struct Config {
    pub data_dir: PathBuf,
    pub database: PathBuf,
    pub port: u16,
    pub ai_command: String,
    pub ai_model: String,
    pub runbook_model: String,
    pub runbooks_command: String,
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
        let file = root.join("saved-organiser/config.yaml");
        if !file.exists() {
            std::fs::create_dir_all(root.join("saved-organiser"))?;
            std::fs::write(&file, DEFAULT)?;
        }
        let text = std::fs::read_to_string(&file)?;
        let value = |key: &str| {
            setting(&text, key)
                .or_else(|| setting(DEFAULT, key))
                .unwrap_or_default()
        };
        let videos = value("videos_dir");
        let data_dir = path(value("data_dir"))?;
        let database = match value("database") {
            own if !own.is_empty() => path(own)?,
            _ => reel_runbooks(root)?.unwrap_or_else(|| data_dir.join("stash.db")),
        };
        Ok(Config {
            data_dir,
            database,
            port: value("port").parse()?,
            ai_command: value("ai_command"),
            ai_model: value("ai_model"),
            runbook_model: value("runbook_model"),
            runbooks_command: value("runbooks_command"),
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

/// The database that reel-runbooks is set to use, when that tool has a config file.
fn reel_runbooks(root: &Path) -> Result<Option<PathBuf>> {
    let Ok(text) = std::fs::read_to_string(root.join("reel-runbooks/config.yaml")) else {
        return Ok(None);
    };
    let value = |key| setting(&text, key).filter(|v| !v.is_empty());
    Ok(Some(match value("db_path") {
        Some(file) => path(file)?,
        None => path(value("kb_path").unwrap_or_else(|| "~/development/reel-kb".into()))?
            .join("reel-runbooks.db"),
    }))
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
            database: dir.join("stash.db"),
            port: 0,
            ai_command: "/nonexistent/ai".into(),
            ai_model: String::new(),
            runbook_model: String::new(),
            runbooks_command: "/nonexistent/runbooks".into(),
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
        let file = root.join("saved-organiser/config.yaml");
        std::fs::write(&file, "port: 9000\n").unwrap();
        let config = Config::load(&root).unwrap();
        assert_eq!(config.port, 9000);
        assert_eq!(config.ai_command, "claude");
        assert_eq!(config.videos_dir, None);
        assert!(
            config
                .data_dir
                .ends_with("development/saved-organiser-data")
        );
        assert_eq!(std::fs::read_to_string(file).unwrap(), "port: 9000\n");
    }

    #[test]
    fn follows_the_database_of_reel_runbooks() {
        let root = crate::test_dir("config-database");
        let database = || Config::load(&root).unwrap().database;
        assert!(database().ends_with("saved-organiser-data/stash.db"));
        std::fs::create_dir_all(root.join("reel-runbooks")).unwrap();
        let other = root.join("reel-runbooks/config.yaml");
        std::fs::write(&other, "# notes\nkb_path: /tmp/kb\ndb_path: \"\"\n").unwrap();
        assert_eq!(database(), Path::new("/tmp/kb/reel-runbooks.db"));
        std::fs::write(&other, "kb_path: /tmp/kb\ndb_path: /tmp/state.db\n").unwrap();
        assert_eq!(database(), Path::new("/tmp/state.db"));
        std::fs::write(
            root.join("saved-organiser/config.yaml"),
            "database: /tmp/own.db\n",
        )
        .unwrap();
        assert_eq!(database(), Path::new("/tmp/own.db"));
    }
}
