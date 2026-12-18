# Design

## Context

Today state is five kinds of file: `<kb>/processed.json` (ledger, statuses `noted` and `skipped`), `<work>/manifest.json` (reels downloaded or extracted), `<work>/bundles/*.json` (transcript and OCR per reel), `<kb>/notes/*.md` (the only copy of each note) and `<kb>/transcripts/*.txt`, `<kb>/thumbs/*.jpg`. Fetch consults the ledger and the manifest. `finish_reel` finds a note by globbing `<shortcode>-*.md`. The site, `INDEX.md`, `by-tool/` and `by-topic/` are rebuilt from the notes by parsing them. See `proposal.md` for why this is being replaced.

Checked on this machine: Python's `sqlite3` is SQLite 3.53.1 with FTS5 enabled. The 250 notes are about 1 MB, transcripts about 1 MB, thumbnails about 10 MB (the 35 MB `du` figure is block rounding), so one file is small.

## Goals / Non-Goals

**Goals:**
- One file holds all state. Everything else is generated and deletable.
- Dedupe by shortcode across any number of exports.
- Crash-safe and safe with several processes writing.
- The existing note format, site behavior and CLI flow keep working.
- Migration is one command, non-destructive and checkable.

**Non-Goals:**
- A server, an ORM, a web API or any new dependency.
- Changing the note format, the writer rules, extraction tools or the site's look.
- Storing downloaded videos. They stay scratch and are deleted after extraction as today.
- Multi-user access. One user, one machine.

## Decisions

1. **SQLite from the standard library, WAL mode, `busy_timeout` set.** One file, no dependency, transactional, and FTS5 is available. WAL plus a timeout lets two `assemble` processes write without corrupting each other. Alternatives: a JSON or JSONL file (no transactions, whole-file rewrite, the problem we have now), DuckDB (new dependency, built for analytics), Postgres (a server for one user).
2. **Data shapes first, as frozen dataclasses with a `Status` enum.** `ReelRecord`, `Extraction`, `NoteRecord` and `Status` replace `LedgerEntry` and `Ledger`. The legal status moves are one table (`saved→downloaded→extracted→noted`, plus `skipped` and `unavailable` as exits from any earlier state). A single `advance()` checks it, so no caller holds its own `if` chain.
3. **Schema.** `reels(shortcode PRIMARY KEY, url, author, caption, saved_date, status, status_at, source_export)`. `extractions(shortcode PRIMARY KEY, transcript, ocr_text, thumbnail BLOB)`. `notes(shortcode PRIMARY KEY, tool, title, summary, area, type, overview, runbook, repo_links, updated_at)`. `note_topics` and `note_tags(shortcode, value)`. `status_events(shortcode, status, at)` for history and timings. `notes_fts` is an FTS5 table over title, summary, author, overview and runbook, written in the same transaction as the note. `PRAGMA user_version` holds the schema version. Thumbnails go in the database because the video is deleted after extraction, so a view cannot be rebuilt from anything else. Alternative: keep thumbnails as files (then they are state, which breaks the single-source rule).
4. **Stored note text is the validated body, not the file.** `assemble` keeps the writer flow (a writer drops a body file in the scratch folder), derives the front matter in code, validates it as today, then stores the parsed fields and the Overview and Runbook text and marks the reel `noted` in one transaction. The `finish` command is folded into `assemble`. `finish` stays as a deprecated alias for one release that prints a pointer.
5. **Views are written by one `build` command.** It reads the database and writes `notes/`, `transcripts/`, `thumbs/`, `INDEX.md`, `by-tool/`, `by-topic/` and `site/`. Each file is written only if its content hash changed, which gives the incremental rebuild. `index` and `site` stay as thin commands over the same code. View content is produced by the existing render and site functions, fed from rows instead of parsed files.
6. **Fetch reads the database.** `import <export>` records `saved` reels (insert, ignore on conflict). `fetch --count N` takes the N newest `saved` reels. `fetch-export` stays as import followed by fetch. `yt-dlp` stderr containing "isn't available to everyone" marks the reel `unavailable`. A rate limit or network error changes nothing and stops or retries as today.
7. **Briefs and bundles come from the database.** `extract` writes transcript, OCR text and thumbnail into `extractions` and sets `extracted`. `brief` reads them from there. The scratch `bundles/` folder is no longer read. Scratch videos, briefs and writer body files stay on disk.
8. **Migration reads the old layout and writes only the database.** Status comes from the ledger. Reels in the manifest with no ledger entry become `extracted` if a bundle exists, `downloaded` if the video exists and `saved` otherwise. Notes are parsed with the existing `parse_note`. Transcripts and thumbnails are read from their folders. If the ledger is missing, reels with a note are `noted` from the note's `source_url`. Before writing, the database is backed up if it exists. After writing, the command builds the views into a temporary folder and compares them to the old notes, and reports any difference. The old files are never changed.
9. **Config.** New `db_path` key. A config file that predates it is not rewritten, so the default (`<kb_path>/reel-notes.db`) applies when the key is absent. The README table and its test gain the key. `*.db` is git-ignored and `scan_kb` allows `reel-notes.db`, its `-wal` and `-shm` files.
10. **`check` also runs `PRAGMA integrity_check`** and fails on any result other than `ok`.

## Risks / Trade-offs

- [One file holds everything, so corruption hurts more] → backup before migration and upgrade, WAL, `integrity_check` in `check`, and the old files stay until the user deletes them.
- [Claude and people lose raw files as the source] → the generated `notes/` folder keeps the plain-file reading experience, and `search` adds ranked lookup.
- [Migration loses or alters a note] → equality check against the old notes, counts per status, and a re-run is a no-op.
- [Parallel `assemble` processes collide on the lock] → `busy_timeout` plus short transactions; a test runs several writers at once.
- [Database grows with thumbnails] → about 10 MB for 250 reels. Acceptable. Thumbnails are already small JPEGs.
- [Breaking change for the one existing user] → the migration is the supported path and the old files remain a backup.
- [FTS5 missing on another machine] → it ships with Python's SQLite on macOS. `doctor` checks and reports it.

## Migration Plan

1. Back up `~/development/reel-kb` as a dated copy (not part of the tool, done by hand or by the command's backup step).
2. Run `reel-notes migrate`. Read its report: counts per status and any difference from the old notes.
3. Run `reel-notes build` and compare with the old site by eye and by the equality check.
4. Switch the skill, README and START-HERE to the new commands.
5. Rollback: delete the database. The old files were never changed.
6. After a trial period the author may delete `processed.json`, `manifest.json` and the scratch bundles.

## Open Questions

- Whether to keep `finish` as an alias beyond one release. It can be removed later without touching the specs.
