# Tasks

## 1. Project scaffold
- [x] 1.1 Create a Python package `reel_notes` with `pyproject.toml`, a `.venv` via `uv`, and pytest; add one smoke test; verify `uv run pytest` exits 0
- [x] 1.2 Initialise git, confirm `.gitignore` excludes sessions, media, work and venv, and make the first conventional commit; verify `git status` is clean

## 2. Config (spec: reel-notes-config)
- [x] 2.1 Write tests for first-run defaults, edited-file preservation, `TOOLS_CONFIG` override and custom KB path, then implement `config` until they pass; verify `uv run pytest tests/test_config.py` exits 0 and no test touches the real `~/.config`
- [x] 2.2 Document the config keys in `README.md` and verify each documented key exists in the generated default file

## 3. Extraction (spec: reel-extraction)
- [x] 3.1 Install `ffmpeg`, `mlx-whisper` and `ocrmac`, and fetch the whisper small model weights now (first use downloads them); verify `ffmpeg -version`, `mlx_whisper --help`, `import ocrmac` succeed and a 1-second silent clip transcribes with no further download
- [x] 3.2 Add a tiny fixture video (generated with `ffmpeg`, speech via `say`, one frame of rendered command text) and tests for transcription and OCR adapters using fakes; implement adapters; verify tests pass offline
- [x] 3.3 Test and implement scene sampling with the frame cap and near-duplicate drop; verify a fixture with 20 scene changes yields at most 12 frames
- [x] 3.4 Test and implement the bundle writer, including empty-value keys, the skip rule for reels with no speech and no text, and truncation of transcript and OCR text to about 2k tokens of note-writer input; verify bundle fields, skip logging and the cap in tests
- [x] 3.6 Time each reel in `extract` and report average seconds per reel at the end of a run; verify with a test that uses a fake clock
- [x] 3.5 Run extraction once on the fixture for real (no fakes) with `TOOLS_CONFIG` and the KB path set to a temp dir, and verify the transcript contains the spoken phrase and OCR contains the on-screen command

## 4. Knowledge base (spec: reel-knowledge-base)
- [x] 4.1 Test and implement the `processed.json` ledger, written after each reel (not at the end), and the note-path/slug rules; verify a second run writes no new notes and a run killed after reel 2 of 5 resumes at reel 3
- [x] 4.2 Test and implement cleanup (delete media, keep transcript, honour keep-media); verify with a temp work folder
- [x] 4.3 Test and implement `INDEX.md` and `by-tool/` generation from note front matter; verify against three fixture notes
- [x] 4.4 Write the note template and a front-matter validator; verify a fixture note passes and one missing a key fails
- [x] 4.5 Add a KB scan check that fails on session, cookie or media files; verify it fails on a planted fake `cookies.json`

## 5. Skill
- [x] 5.1 Write the `reel-notes` skill (`sync`, `status`, `regen`) that calls the script and spawns one note-writing subagent per bundle; verify the skill file lints and its documented script commands run on the fixture
- [x] 5.2 Add a sync guard that refuses to run unless the connector checkout is at commit `22b2a7f` with `mcp>=1.30.0`, plus a budget guard that stops at the hourly/daily limit, reports remaining reels and resumes next run, with no config key that raises the limits; verify with a fake git dir and a stub connector
- [x] 5.3 Restrict the skill's `allowed-tools` to the connector's list and download tools, with names taken from the audit report; verify no write-capable Instagram tool is listed
- [x] 5.4 Dry-run the whole pipeline on the fixture reel end to end with `TOOLS_CONFIG` and the KB path set to a temp dir and a stub standing in for the Instagram download; verify one valid note, an updated index, and media removed

## 6. Connector and live run (HUMAN-GATED: needs the user, a sandbox decision and a login)
- [x] 6.1 Clone `YoppaV/instagram-mcp` at `22b2a7f` outside the KB, bump `mcp>=1.30.0`, run its tests; verify they pass, or record the failure and pause
- [x] 6.2 Register it with `claude mcp add` (stdio) for this project only and `chmod 700` its session folder; verify `claude mcp list` shows it and the folder mode is 700
- [ ] 6.3 Run `snyk-agent-scan` on a one-server config before any login; verify the result is added to the audit report
- [ ] 6.4 User logs in once in the Playwright window; dry-run one collection with a small `max_posts`; verify downloads land in the work folder
- [ ] 6.5 Tune the ffmpeg scene threshold on about 5 real reels and run `/reel-notes sync`; verify notes exist and average seconds per reel is reported

## 7. Runbook notes (spec: reel-runbooks, reel-knowledge-base; added 2026-12-18 on the author's feedback)
- [x] 7.1 Add a thumbnail step (first frame to `<kb>/thumbs/<shortcode>.jpg`) kept by cleanup and allowed by the KB scan; verify with a fixture reel and an updated scan test
- [x] 7.2 Add the taxonomy: `taxonomy.yaml` in the config folder created with default areas and types, and front matter validation for area, topics, type, tags, thumbnail; verify tests for allowed, disallowed and missing values
- [x] 7.3 Rewrite the note template and note-writer instructions to the runbook-first format (Overview, Runbook with `### Tab:` sections, time estimates, checks, not-shown marker); verify a fixture note validates and one with no tabs fails
- [x] 7.4 Add the `develop-prompt` command that builds the Develop runbook prompt from a shortcode; verify the output contains note text, source URL, transcript and bundle paths
- [x] 7.5 Add the `site` command generating `<kb>/site/index.html` (text search, area/topic/type/tag filters, date range) and one HTML page per note (overview left, thumbnail right at about 60%, tabs, Develop runbook copy button), self-contained and offline; verify with tests on the generated HTML and a filter-logic test
- [x] 7.6 Extend `INDEX.md` and `by-tool/` with area, topics, type and tags, plus `by-topic/`; verify against fixture notes
- [x] 7.7 Update the skill and README for the new flow; verify documented commands run on the fixture
- [x] 7.9 Apply the author's review feedback: thumbnail at about 20 percent, numbered action tabs of at most 2 words (validator + auto numbering), autolinked URLs, copyable code blocks, no leaked comment markers; verify with tests on generated HTML and the validator
- [x] 7.10 Add `reel-notes brief` writing small per-reel brief files (rules, template, vocabulary, bundle text) sized to the measured non-truncated read limit, plus a batch file grouping up to 5 reels for one writer; verify with tests on sizes and contents and a measured read of a generated file by a subagent
- [x] 7.11 Add `reel-notes assemble <shortcode> <body-file>` that fills derived front matter in code from the bundle and validates the finished note; verify tests for derived fields, missing writer fields and repo link extraction
- [x] 7.12 Move the export fetch into the package as `reel-notes fetch-export`, overlapping extraction with the pacing pause and writing briefs per group of 5; verify with a fake downloader and a fake clock
- [x] 7.13 Test the lean flow on 5 reels, then batches of 25, 50, 100 and the remainder, fixing issues each time; verify notes validate, token cost per note is recorded, and the KB scan is clean
- [ ] 7.8 Regenerate the first 6 real reels in the new format and review the site; verify the site builds and the user can open it

## Workflow follow-up
- Groups 1-5 were the overnight scope. Group 6 is blocked on the connector login; the data-export route (`reel-notes fetch-export`) replaces it for now.
- Archive the change after groups 1-6 are verified (`openspec archive reel-notes`).
