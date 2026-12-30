pub mod activity;
pub mod ai;
pub mod asking;
pub mod changing;
pub mod claude;
pub mod config;
pub mod db;
pub mod import;
pub mod making;
pub mod planning;
pub mod playing;
pub mod related;
pub mod runbooks;
pub mod sample;
pub mod server;
pub mod tidy;
pub mod updating;

pub type Error = Box<dyn std::error::Error + Send + Sync>;
pub type Result<T> = std::result::Result<T, Error>;

#[cfg(test)]
pub(crate) fn test_dir(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("reel-runbooks-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
