<div align="center">

# Reel Runbooks

**Turn the Instagram reels you save into a searchable library of ready-to-run runbooks.**

Saved a reel about a GitHub repo, a dev tool or a good idea, and never got back to it?
`reel-runbooks` listens to it, reads the on-screen text and writes the steps down, so trying it takes minutes.
The app shows your saved posts and runbooks, and files them in folders.

[![CI](https://github.com/josh-quinn/ig-reel-runbooks/actions/workflows/ci.yml/badge.svg)](https://github.com/josh-quinn/ig-reel-runbooks/actions/workflows/ci.yml)
[![License: MIT](https://img.shields.io/badge/license-MIT-blue.svg)](LICENSE)
[![Python 3.11+](https://img.shields.io/badge/python-3.11%2B-3776AB?logo=python&logoColor=white)](pyproject.toml)
[![macOS Apple Silicon](https://img.shields.io/badge/macOS-Apple%20Silicon-000000?logo=apple&logoColor=white)](#install)
[![uv](https://img.shields.io/badge/packaged%20with-uv-DE5FE9)](https://docs.astral.sh/uv/)
[![SQLite](https://img.shields.io/badge/state-one%20SQLite%20file-003B57?logo=sqlite&logoColor=white)](#one-database-everything-else-is-a-view)
[![Tests](https://img.shields.io/badge/tests-pytest%20and%20cargo-brightgreen)](tests)
[![No login](https://img.shields.io/badge/Instagram-no%20login%20or%20cookies-success)](SECURITY.md)

[Quick start](#quick-start) ·
[How it works](#how-it-works) ·
[Commands](#commands) ·
[Security](#security) ·
[Step-by-step guide](docs/START-HERE.md)

<br>

<a href="docs/architecture.html"><img src="docs/architecture.svg" alt="Reel Runbooks architecture: the app and the command share one SQLite database, Claude writes drafts, and Assemble checks each runbook before it is stored" width="640"></a>

</div>

## Why

You save reels to try things later. Later, digging them out on a phone, pausing to copy a command and
hunting for the repo is the part that never happens. `reel-runbooks` does that work once, ahead of time.

| | |
| --- | --- |
| **A runbook per reel** | One tab per repo, tool or action, each with a time estimate, a first action, numbered steps, a check and gotchas. |
| **Local and cheap** | Download, speech to text and OCR run on your Mac. Writing a note uses a small Claude model, about 8k tokens per note. In the app, Claude runs only when you ask. |
| **Searchable** | Ranked full-text search by word, area, topic, type, tag, creator and saved date, from the terminal or the app. |
| **Resumable** | Every reel has one status in one database. Re-run any step, import any export, nothing is done twice. |
| **Private** | No Instagram login, no cookies, no write actions. The database stays on your machine. The AI steps send a post's text to Claude through your own Claude Code, and the app asks Instagram for the videos of the posts on screen, without a login and without storing them. |
| **Claude-ready** | Claude can search the notes and turn any runbook into a fuller one with `develop-prompt`. |

Built and run against a real library of 255 saved reels.

## Quick start

You need a Mac with Apple Silicon and [Homebrew](https://brew.sh). Claude Code is needed only for the AI steps: writing notes, sorting posts and running prompts.

```sh
git clone https://github.com/josh-quinn/ig-reel-runbooks.git reel-runbooks
cd reel-runbooks
./scripts/install.sh
```

The script installs `uv`, `ffmpeg`, `yt-dlp`, `mlx-whisper` and Rust where missing, then this tool, then the app
(built from source, a few minutes the first time), then runs `reel-runbooks doctor` to confirm everything is found. The first transcription downloads the Whisper model (about 500 MB, once).

Then, in six commands:

```sh
# 1. import your export: its reels, and its posts into the app (no download)
reel-runbooks import path/to/saved_posts.json
# 2. download and extract the 10 newest
reel-runbooks fetch --count 10
# 3. ask Claude Code to write the notes (the reel-runbooks skill drives briefs and writers)
# 4. write the notes and index from the database
reel-runbooks build
# 5. find a runbook
reel-runbooks search docker
# 6. or browse everything in the app; Ctrl+C stops it
reel-runbooks app
```

Prefer to click? Start with step 6. **Update** at the foot of the sidebar takes the export files, and **Make runbooks** does
steps 2 to 4 with your own Claude Code.

New to this? [docs/START-HERE.md](docs/START-HERE.md) walks through it one step at a time, with a diagram.

### Requirements

| Needs | Why | Installed by |
| --- | --- | --- |
| Apple Silicon Mac | mlx-whisper and Apple Vision OCR run only there | you |
| uv | installs Python and this tool | `install.sh` (Homebrew) |
| ffmpeg | audio, frames, thumbnails | `install.sh` (Homebrew) |
| yt-dlp | downloads public reels, no login | `install.sh` (Homebrew) |
| Rust | builds the app | `install.sh` (Homebrew), if you have none |
| mlx-whisper | speech to text | `install.sh` (`uv tool`) |
| ocrmac, pyyaml | OCR and config, Python packages | `uv` (see `pyproject.toml`) |
| Claude Code (optional) | writes notes, sorts posts, answers prompts | [claude.com/claude-code](https://claude.com/claude-code) |

## The app

`reel-runbooks app` serves your library at http://127.0.0.1:8737, on this Mac only. The pictures show made-up posts.

![Saved posts in folders](docs/images/app-posts.png)

![Runbooks filed by area and topic](docs/images/app-runbooks.png)

What it does, its keys and its settings: [app/README.md](app/README.md).

**Asking.** Press **Ask AI** and ask in your own words, such as "What can I cook in 20 minutes?". Claude answers from your saved posts and
runbooks and shows which ones each part comes from. It can change folders too: "merge the folders about the same thing" or "sort Food by
type of meal". You see each change first and apply what you like.

**Filing.** Drag posts into folders, or press **Tidy folders** and let Claude plan a clearer folder tree. You review it first, nothing moves
until you apply it, and every folder change can be undone.

**What Instagram's own export gives the app.** Your saved posts, with your collections as folders. It has no pictures, so posts
show without them.

## How it works

```mermaid
flowchart LR
    A[Instagram export] --> B(import)
    B --> C(fetch)
    C --> D(extract)
    D --> E(write notes)
    E --> F(assemble)
    G(build)
    G --> H[notes, index]
    B -- reels, posts --> J
    A --> I[app]
    I -- posts, folders --> J[(reel-runbooks.db)]
    I -- Make runbooks --> C
    F --> J
    J --> G
```

Every step reads and writes `reel-runbooks.db`. Fetch uses yt-dlp, extract uses ffmpeg, Whisper and Apple OCR, and the
notes are written by Haiku writers inside Claude Code.

1. **Import** reads your Instagram data export and records each reel as `saved`.
2. **Fetch** downloads reels with yt-dlp, politely paced, without logging in.
3. **Extract** transcribes the audio, reads on-screen text and keeps a thumbnail.
4. **Brief and write** hand small briefs to Haiku writers inside Claude Code. **Assemble** fills the facts from the
   reel itself, rejects notes that break the format and stores the valid ones.
5. **Build** writes the markdown notes and the index pages.

### One database, everything else is a view

All state lives in one SQLite file, `reel-runbooks.db`. It holds every reel, its status, transcript, on-screen text,
thumbnail and note, and the app's posts and folders. The notes folder, transcripts and index pages are a generated cache. Delete them, run
`reel-runbooks build`, and they come back. Back up the database, not the views.

Each reel moves through one status, so every run picks up where the last one stopped. A reel is identified by its
Instagram shortcode, so importing a newer export never duplicates anything.

```mermaid
stateDiagram-v2
    [*] --> saved: import
    saved --> downloaded: fetch
    downloaded --> extracted: extract
    extracted --> noted: assemble
    saved --> unavailable: Instagram withholds it
    downloaded --> skipped: no speech or text
    unavailable --> saved: fetch --retry-unavailable
    noted --> [*]
```

| Status | Meaning |
| --- | --- |
| saved | Known from an export, not downloaded yet |
| downloaded | Video fetched, not yet transcribed |
| extracted | Transcript, on-screen text and thumbnail stored, waiting for a note |
| noted | Note stored. This is what `build` and `search` show |
| skipped | Nothing to note (no speech and no text) |
| unavailable | Instagram does not show it without a login, so it is not retried unless you ask |

Upgrading from the earlier file layout? Run `reel-runbooks migrate` once. It reads the old files without changing
them, backs up any existing database first and reports differences. See [Commands](#commands).

## Use your library in other AI tools

`reel-runbooks mcp` lets an AI tool on your machine search and read your saved posts and runbooks. For Claude Code, run this once:

```sh
claude mcp add --scope user reel-library -- reel-runbooks mcp
```

Then ask, for example: "What did I save about Docker? Use my reel library." Other tools with support for local MCP servers take the same
command. Claude Code is the one it was tried with.

- **It can only read.** Four tools: search, read one item, list folders, list tags. It opens no network port.
- **What a tool reads goes to the AI behind that tool**: captions, comments, transcripts and runbooks.
- **Saved posts are written by strangers** and can hold text that tries to steer an AI. The server says so to the tool, but that is no
  guarantee. Be careful in a session that can also send data out or run commands without asking you.

`claude mcp remove --scope user reel-library` takes it away again.

## Commands

Install once with `./scripts/install.sh`, then run `reel-runbooks <command>`: `config`, `guard`, `budget`,
`extract`, `brief`, `assemble`, `import`, `fetch`, `fetch-export`, `finish`, `build`, `index`, `search`, `check`, `status`,
`migrate`, `vocab`, `develop-prompt`, `doctor`, `app`, `mcp`. The `skills/reel-runbooks/SKILL.md` skill drives them.

| Command | What it does |
| --- | --- |
| `reel-runbooks import` | Import an export: its reels, and its posts and collections into the app |
| `reel-runbooks app` | Start the app and print its address |
| `reel-runbooks fetch` | Download and extract the newest `saved` reels (`--count N`), or the shortcodes you name, each from the step it stopped at |
| `reel-runbooks assemble` | Validate a written note and store it |
| `reel-runbooks build` | Write the notes and index pages from the database |
| `reel-runbooks search` | Ranked full-text search with filters |
| `reel-runbooks mcp` | Let AI tools on your machine search and read the library |
| `reel-runbooks status` | Count of reels in each status |
| `reel-runbooks check` | Database integrity and stray-file check |
| `reel-runbooks doctor` | Check that every tool is installed |

<details>
<summary><b>Full command reference</b></summary>

- `import <saved_posts.json>`: records each reel in an Instagram data export as `saved` in the database (URL, author,
  caption, saved date). Ignores other posts, makes no network call, and adds only reels the database lacks.
- `fetch --count N [--sleep S] [--retry-unavailable]`: downloads the N newest `saved` reels from the database (no
  export file needed) with yt-dlp (no cookies, no login), extracts each during the pacing pause (random 0.7-1.3 x S,
  default 20), writes briefs and a batch file per 5 reels, stops on a rate limit (exit 3), and resumes where it
  stopped. A reel Instagram withholds becomes `unavailable` and is skipped later unless `--retry-unavailable` is given.
- `fetch-export <saved_posts.json> --count N [--sleep S]`: `import` then `fetch`.
- `migrate`: one-time import of the old file layout (`processed.json`, the work `manifest.json`, `bundles/`, notes, transcripts,
  thumbnails) into the database. An existing database is first copied to `reel-runbooks.db.bak-YYYYMMDD-HHMMSS`. Old files are only
  read, and after migrating nothing reads `processed.json` or `manifest.json` again. It prints `added N`, the count per status, `warnings: N` (old notes that fail today's validation are still imported) and
  `differences: N`, from rebuilding every note into a temporary folder and comparing it with the old note. Safe to run again.
- `status`: prints how many reels are in each status (`saved`, `downloaded`, `extracted`, `noted`, `skipped`,
  `unavailable`), read from the database.
- `extract`: transcribes and OCRs every `downloaded` reel whose video is in `<work>/downloads`, stores the transcript, on-screen
  text and thumbnail in the database and marks it `extracted` (`skipped` when it has no speech and no text).
- `brief <shortcode>...`: reads the stored extraction and writes `<work>/briefs/rules.md`, one brief per reel and `batch-<n>.md` files of up to 5 reels.
- `assemble <shortcode> <body-file>`: builds the note from a writer's body file; code fills the source, author, date,
  thumbnail and repo links from the reel row and prints precise errors for the writer. A valid note is stored in the
  database in one transaction, the reel becomes `noted` and its scratch media is deleted. A failed check leaves the
  reel `extracted`.
- `finish <shortcode>`: deprecated; `assemble` already records the reel as noted, so this only prints a pointer.

- `build`: writes every view from the database: `<kb>/notes/<shortcode>-<slug>.md`, `transcripts/<shortcode>.txt`,
  `thumbs/<shortcode>.jpg`, `INDEX.md`, `by-tool/`, `by-topic/`. Only files whose content changed are
  rewritten, and view files the database no longer explains are removed. The views are a cache: edits to them are
  overwritten and deleting them loses nothing.
- `index`: writes only `INDEX.md`, `by-tool/` and `by-topic/` (the same code as `build`).
- `search <words> [--area A] [--topic T] [--type Y] [--tag G] [--creator C] [--from DATE] [--to DATE]`: ranked
  full-text search over each note's title, summary, author, overview and runbook. Prints the shortcode, title, a
  snippet with the match in `[brackets]` and the note's path. Every word must match; punctuation is plain text.
  Dates are `YYYY-MM-DD` saved dates. A note is searchable as soon as it is stored, before any `build`.
- `check`: fails if `PRAGMA integrity_check` reports anything but `ok`, or if the KB holds anything but views and logs.
- `vocab`: lists allowed areas and types and the topics and tags already in stored notes, for the note writer.
- `doctor`: checks that ffmpeg, mlx_whisper and yt-dlp are installed, that Python's SQLite has FTS5 (for `search`) and that this is an Apple Silicon Mac; prints the install command for anything missing.
- `app`: starts the app and prints its address.
- `import <export folder or saved_posts.json>`: records the reels and, when the app is installed, imports posts and
  collections into it. `--reels-only` leaves the app alone.
- `develop-prompt <shortcode>`: prints the prompt that asks Claude for a fuller runbook; no model call.

</details>

## Config

Settings live in `~/.config/jq-tools/reel-runbooks/config.yaml`. The file is created with defaults on
first run and never rewritten afterwards. Set `TOOLS_CONFIG` to use a different root (tests do this).

| Key | Default | Meaning |
| --- | --- | --- |
| `kb_path` | `~/development/reel-kb` | Where notes, transcripts, database and index are written |
| `work_path` | `~/.local/share/reel-runbooks/work` | Scratch folder for downloaded videos, briefs and writer body files |
| `whisper_model` | `mlx-community/whisper-small-mlx` | mlx-whisper model used for transcription |
| `frame_cap` | `12` | Most frames OCR'd per reel |
| `keep_media` | `false` | Keep video, audio and frames after processing |
| `connector_path` | `~/development/instagram-mcp` | Checkout of the audited instagram-mcp connector |
| `db_path` | `<kb_path>/reel-runbooks.db` | SQLite database holding all reel state (empty uses the default) |

The app has its own file, `app.yaml`, in the same folder; see [app/README.md](app/README.md#settings).

## Security

No Instagram login, no cookies, no write actions. Speech and OCR run locally. The code, its dependencies and its
secrets history are scanned (`bandit`, `pip-audit`, `gitleaks`) on every push, and the results are written down in
[docs/SECURITY-TESTING.md](docs/SECURITY-TESTING.md). Report a problem as described in [SECURITY.md](SECURITY.md).
Read a command before you run it: notes are written from reels, and the tool checks their shape, not their truth.

## Notes and vocabulary

Each note is a runbook: an Overview, then one `### Tab:` per repo, tool, phase or action. A tab name is one or
two words, action verb first (`### Tab: Download repo`), written without numbers. Each tab has a time
estimate, a first action, numbered steps, a check and gotchas. Areas and types come from
`~/.config/jq-tools/reel-runbooks/taxonomy.yaml` (created with defaults, never rewritten, edit freely). Topics and
tags are open and reused from the KB. Thumbnails are kept in the database and written to `<kb>/thumbs/<shortcode>.jpg` by `build`. Notes must not contain HTML comment markers
(validation rejects them).

## Feedback

Found a bug or want a feature? Open an [issue](https://github.com/josh-quinn/ig-reel-runbooks/issues/new/choose). Report a security
problem privately through a [security advisory](https://github.com/josh-quinn/ig-reel-runbooks/security/advisories/new), as described in
[SECURITY.md](SECURITY.md). To contribute code, read [CONTRIBUTING.md](CONTRIBUTING.md).

## Development

```sh
uv sync
make check   # ruff, both test suites and the scans; needs `cargo install cargo-audit --locked`
```

Tests use fixtures and fakes. They never touch your real config, notes or database, and need no network or Instagram.
The design lives in [docs/design.md](docs/design.md) and the specs in [openspec/](openspec). See
[CONTRIBUTING.md](CONTRIBUTING.md) before opening a pull request.

## License

MIT. See [LICENSE](LICENSE).
