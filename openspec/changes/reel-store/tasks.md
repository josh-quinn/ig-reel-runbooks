# Tasks

## 1. Store core (spec: reel-store)
- [x] 1.1 Write failing tests, then add the `store` module: frozen dataclasses `ReelRecord`, `Extraction`, `NoteRecord`, a `Status` enum and one table of legal status moves with a single `advance()`; verify `uv run pytest tests/test_store.py` exits 0, including a test that an illegal move (for example `saved` to `noted`) raises and one that `skipped` and `unavailable` are reachable from any earlier state
- [x] 1.2 Create the schema (`reels`, `extractions`, `notes`, `note_topics`, `note_tags`, `status_events`, `notes_fts`) with `PRAGMA user_version`, WAL mode and a busy timeout; verify a test opens a fresh database, finds every table, and that a database with a higher `user_version` is refused with an error naming both versions and leaves the file unchanged
- [x] 1.3 Test and implement one-row-per-shortcode: inserting the same shortcode twice from two different export sources leaves one record and keeps the existing status; verify with a test that imports two overlapping fixture exports
- [x] 1.4 Test and implement transactional writes and parallel writers: a simulated crash inside a note store rolls back and leaves the reel `extracted`; six processes storing different reels at once all succeed with no duplicates; verify `uv run pytest tests/test_store.py` exits 0 with the multi-process test included
- [x] 1.5 Add the `db_path` config key (default `<kb_path>/reel-notes.db`, no rewrite of an existing config file) and a `*.db`, `*.db-wal`, `*.db-shm` rule in `.gitignore`; allow those files in `scan_kb`; update the README config table; verify `uv run pytest tests/test_config.py tests/test_readme.py tests/test_kb.py` exits 0 and no test touches the real config or database

## 2. Import and fetch from the database (spec: reel-store)
- [x] 2.1 Test and implement `reel-notes import <export.json>`: records each reel as `saved` with URL, author, caption and saved date, ignores non-reel posts, makes no network call, and is a no-op on repeat; verify with fixture exports (first import adds N, second adds 0, a newer export adds only the new reels)
- [x] 2.2 Test and implement `reel-notes fetch --count N`: takes the N newest `saved` reels from the database without reading any export file, keeps the pacing and rate-limit stop, and records `downloaded` after each download; verify with the existing fake downloader tests adapted to the database
- [x] 2.3 Test and implement `unavailable`: a download error saying the reel is not available to everyone marks it `unavailable` and later runs skip it, while a rate limit or network error changes nothing; add `fetch --retry-unavailable`; verify with fake downloader errors for each case
- [x] 2.4 Keep `fetch-export <export> --count N` as import then fetch, and make `status` print a count for every status from the database; verify with tests and by running both commands against a fixture database

## 3. Extraction and note writing through the database (specs: reel-store, reel-views)
- [x] 3.1 Test and implement `extract` writing transcript, OCR text and thumbnail bytes into `extractions` and advancing to `extracted`; the reel with no speech and no text becomes `skipped`; verify with the fixture video and with fakes for the tools
- [x] 3.2 Test and implement `brief` reading its inputs from `extractions` instead of bundle files, with the same brief size limit; verify the existing brief tests pass against the database and a brief for a fixture reel is unchanged byte for byte
- [x] 3.3 Test and implement `assemble` storing the validated note (fields, topics, tags, overview, runbook, repo links), updating the search table and marking the reel `noted` in one transaction, then deleting scratch media; keep `finish` as a deprecated alias that prints a pointer; verify the existing assemble and finish tests pass against the database and that a failed validation leaves the reel `extracted`
- [x] 3.4 Remove `Ledger`, `LedgerEntry`, the manifest read and the bundle-file read from the pipeline; verify `git grep -n "processed.json\|manifest.json"` returns only the migration code and docs

## 4. Views (spec: reel-views)
- [x] 4.1 Test and implement `reel-notes build`: writes `notes/`, `transcripts/`, `thumbs/`, `INDEX.md`, `by-tool/`, `by-topic/` and `site/` from the database, reusing the existing render and site code with rows as input; verify a test that the generated note for a stored fixture reel equals the note text produced before this change
- [x] 4.2 Test and implement the incremental rebuild: files are rewritten only when their content hash changes; verify a test that after one new note the other notes keep their modification time, and a test that deleting every view and rebuilding gives identical content
- [x] 4.3 Keep `index` and `site` as thin commands over `build`, and update `check` to run `PRAGMA integrity_check` and to fail on stray files in the view folders; verify with tests, including a corrupted-database case
- [x] 4.4 Test and implement `reel-notes search <words> [--area --topic --type --tag --creator --from --to]` over the full-text table with ranked results, snippets and shortcode and path; verify with fixture notes, including filters and a note stored moments earlier appearing in the next search
- [x] 4.5 Add the `doctor` check for FTS5 support and document `build` and `search` in the README and skill; verify `uv run pytest tests/test_doctor.py tests/test_readme.py tests/test_skill.py` exits 0

## 5. Migration (spec: reel-store)
- [x] 5.1 Build a fixture legacy library (ledger, manifest, bundles, notes, transcripts, thumbnails); write failing tests, then implement `reel-notes migrate` mapping ledger statuses, manifest-only reels (`extracted`, `downloaded`, `saved`) and, when the ledger is missing, `noted` from each note's `source_url`; verify the report counts per status and that a second run adds nothing
- [x] 5.2 Test and implement the safety steps: a dated database backup before writing when a database already exists, no change or deletion of any old file, and a built-in comparison that builds the views into a temporary folder and reports any note whose text differs from the old note; verify with a fixture that has one deliberately altered note
- [x] 5.3 Migrate the real library: back up `~/development/reel-kb` by hand first, run `reel-notes migrate` and `reel-notes build`, and verify the report shows 250 `noted` and 4 `skipped` with zero differences, `reel-notes status` agrees, and the new site opens with the same notes

## 6. Cutover and documentation (specs: reel-store, reel-views)
- [x] 6.1 Update `README.md`, `docs/START-HERE.md`, `docs/SECURITY-TESTING.md`, the skill and the writer flow description for the new commands (`import`, `fetch`, `build`, `search`, `migrate`); verify the README and skill tests pass and every command in `COMMANDS` is documented
- [x] 6.2 Regenerate the architecture and stack diagrams with Archify to show the database as the source of truth and the generated views; verify the finalize receipts pass and the links in START-HERE resolve
- [x] 6.3 Run the full suite, `bandit`, `pip-audit` and `gitleaks`, and update the results table in `docs/SECURITY-TESTING.md`; verify `uv run pytest -q` exits 0 and the scans report no new medium or high findings
- [x] 6.4 End-to-end check on the real library with the old `processed.json` and `manifest.json` moved aside: `status`, `import` of the original export (adds 0), `fetch --count 1` (only the unavailable reel remains, not retried), `build` and `search docker`; verify each prints the expected result and nothing reads the moved files

## Workflow follow-up
- Archive the `reel-notes` change first (`openspec archive reel-notes`), then archive this change, so the main specs hold both.
- Publish the result from the `public` branch only, never from `main`.
