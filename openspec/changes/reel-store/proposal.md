# Proposal

## Why

State is spread over five places: the `processed.json` ledger, the work `manifest.json`, per-reel bundle files, the notes folder, and the generated site and index. Only the ledger is checked before a reel is fetched. If it is lost or points at a new folder, every reel looks new, and a rewritten note can leave two files for one reel. Six parallel writers already ran against this layout. One database gives each reel one transactional row, so duplicates are impossible and any export file can be imported safely.

## What Changes

- Add one SQLite file as the only source of truth: reels, per-reel status, transcript and OCR text, note fields and body, topics, tags, and run history.
- Replace the ledger, the manifest and the "awaiting notes" count with a single status per reel: `saved`, `downloaded`, `extracted`, `noted`, `skipped`, `unavailable`.
- Key every reel by its Instagram shortcode, so reels from any export file are de-duplicated by the database, not by the input file.
- Add `reel-notes import <export.json>`, which records every reel in an export as `saved` without downloading.
- Add `reel-notes migrate`, a one-time import of the existing ledger, manifest, bundles, notes and transcripts into the database. It leaves the old files untouched.
- Make the markdown notes, transcripts folder, `INDEX.md`, `by-tool/`, `by-topic/`, the static site and a full-text search table (FTS5) generated views. A view can be deleted and rebuilt from the database.
- Add `reel-notes search <words>` over the full-text table.
- Add a `db_path` config key. Default: `reel-notes.db` inside the KB folder.
- **BREAKING**: `processed.json` and `<work>/manifest.json` stop being read. The migration is the supported path.

## Capabilities

### New Capabilities

- `reel-store`: the database as source of truth. Schema and version, the per-reel status machine, de-duplication by shortcode, import from an export, one-time migration from the file layout, transactional writes, and a backup before any migration.
- `reel-views`: the regenerable cache built from the database. Markdown notes, transcripts, index pages, the static site, full-text search, and the rule that a view is never read as state.

### Modified Capabilities

None. `openspec/specs/` is empty because the `reel-notes` change is not yet archived. Its `reel-ingest`, `reel-knowledge-base` and `reel-runbooks` requirements about the ledger and notes folder are superseded by these two capabilities. Archive `reel-notes` first, then archive this change.

## Impact

- Code: `ledger.py` and `kb.py` are replaced by a `store` module. `pipeline.py`, `fetch.py`, `assemble.py`, `index.py`, `site.py`, `brief.py` and `cli.py` read and write through it. `notes.py` keeps parsing and validating note bodies.
- Config: new `db_path` key. The README config table and its test change.
- Dependencies: none. `sqlite3` is in the Python standard library, and FTS5 ships with it on macOS.
- Data: the 250 notes, 4 skipped reels and the transcripts are migrated once. The old files stay as a backup until the generated output matches them.
- Docs: `README.md`, `docs/START-HERE.md`, the architecture diagram and the skill describe the new flow.
- Not changed: the extraction tools, the writer rules, the site's look and behavior, the Instagram no-login rule.
