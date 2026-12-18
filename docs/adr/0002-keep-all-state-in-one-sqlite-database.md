# 0002. Keep all state in one SQLite database
- **Status**: Accepted
- **Date**: 2026-12-18
- **Spec**: [openspec/changes/reel-store](../../openspec/changes/reel-store)
## Context
State was spread over a `processed.json` ledger, a work manifest, per-reel bundle files and the notes folder.
Only the ledger was checked before a download, so a lost or moved ledger made every reel look new, and a
rewritten note could leave two files for one reel. Parallel writers made this worse.
## Decision
We will keep every reel, status, transcript, on-screen text, thumbnail and note in one SQLite file
(`reel-notes.db`, Python standard library, WAL mode). A reel has one row keyed by its Instagram shortcode and
one status. The notes folder, transcripts, index pages, site and full-text index are generated views that
`reel-notes build` rewrites from the database and that can be deleted at any time.
## Consequences
Importing any export is safe and runs are resumable. Writes are transactional. The database is the only thing
to back up. The old files are no longer read; `reel-notes migrate` imports them once. Hand edits to generated
notes are overwritten.
## Alternatives considered
- **JSON or JSONL files**: no transactions and whole-file rewrites, which is the problem being solved.
- **DuckDB or Postgres**: a new dependency or a server for one user.
- **Keep the notes as the source of truth**: parsing files for state is slow and fragile.
