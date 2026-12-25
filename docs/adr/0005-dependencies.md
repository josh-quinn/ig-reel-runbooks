# 5. Rust with four dependencies

Status: accepted (2026-12-24)

`rusqlite` (bundled SQLite with FTS5), `tiny_http`, `serde`, `serde_json`. One user on one Mac needs no async
runtime, so `axum` and `tokio` were not taken. The config file is flat `key: value`, read without a YAML library.
