# reel-notes

A local knowledge base of saved Instagram reels: one markdown note per reel, searchable by Claude.
Transcription and OCR run on this machine; notes are written by a small model inside Claude Code.
New here? Read [docs/START-HERE.md](docs/START-HERE.md) (short, step by step, with a diagram).

## Install (5 minutes)

You need a Mac with Apple Silicon and [Homebrew](https://brew.sh). Claude Code is needed only to write the notes.

```sh
git clone https://github.com/josh-quinn/reel-notes.git
cd reel-notes
./scripts/install.sh
```

The script installs `uv`, `ffmpeg`, `yt-dlp` and `mlx-whisper`, then this tool, then runs `reel-notes doctor`
to confirm everything is found. The first transcription downloads the Whisper model (about 500 MB, once).

| Needs | Why | Installed by |
| --- | --- | --- |
| Apple Silicon Mac | mlx-whisper and Apple Vision OCR run only there | you |
| uv | installs Python and this tool | `install.sh` (Homebrew) |
| ffmpeg | audio, frames, thumbnails | `install.sh` (Homebrew) |
| yt-dlp | downloads public reels, no login | `install.sh` (Homebrew) |
| mlx-whisper | speech to text | `install.sh` (`uv tool`) |
| ocrmac, pyyaml | OCR and config, Python packages | `uv` (see `pyproject.toml`) |
| Claude Code (optional) | writes the notes | [claude.com/claude-code](https://claude.com/claude-code) |

Then follow [docs/START-HERE.md](docs/START-HERE.md).

## Security

No Instagram login, no cookies, no write actions. Speech and OCR run locally. See [SECURITY.md](SECURITY.md)
and [docs/SECURITY-TESTING.md](docs/SECURITY-TESTING.md) for the scans run on the code and its dependencies.
Read a command before you run it: notes are written from reels, and the tool checks their shape, not their truth.

## Config

Settings live in `~/.config/jq-tools/reel-notes/config.yaml`. The file is created with defaults on
first run and never rewritten afterwards. Set `TOOLS_CONFIG` to use a different root (tests do this).

| Key | Default | Meaning |
| --- | --- | --- |
| `kb_path` | `~/development/reel-kb` | Where notes, transcripts, database and index are written |
| `work_path` | `~/.local/share/reel-notes/work` | Scratch folder for downloaded videos, briefs and writer body files |
| `whisper_model` | `mlx-community/whisper-small-mlx` | mlx-whisper model used for transcription |
| `frame_cap` | `12` | Most frames OCR'd per reel |
| `keep_media` | `false` | Keep video, audio and frames after processing |
| `connector_path` | `~/development/instagram-mcp` | Checkout of the audited instagram-mcp connector |
| `db_path` | `<kb_path>/reel-notes.db` | SQLite database holding all reel state (empty uses the default) |

## Commands

The SQLite database (`db_path`) is the single source of truth for every reel, note, transcript and thumbnail. Everything
else in the KB (notes, transcripts, thumbnails, index pages, site) is a generated view: `build` rewrites it, and you can delete it
freely. Back up the database, not the views.

Install once with `uv tool install --editable .`, then run `reel-notes <command>`: `config`, `guard`, `budget`,
`extract`, `brief`, `assemble`, `import`, `fetch`, `fetch-export`, `finish`, `build`, `index`, `search`, `check`, `status`,
`migrate`, `vocab`, `develop-prompt`, `site`, `doctor`. The `skills/reel-notes/SKILL.md` skill drives them.

- `import <saved_posts.json>`: records each reel in an Instagram data export as `saved` in the database (URL, author,
  caption, saved date). Ignores other posts, makes no network call, and adds only reels the database lacks.
- `fetch --count N [--sleep S] [--retry-unavailable]`: downloads the N newest `saved` reels from the database (no
  export file needed) with yt-dlp (no cookies, no login), extracts each during the pacing pause (random 0.7-1.3 x S,
  default 20), writes briefs and a batch file per 5 reels, stops on a rate limit (exit 3), and resumes where it
  stopped. A reel Instagram withholds becomes `unavailable` and is skipped later unless `--retry-unavailable` is given.
- `fetch-export <saved_posts.json> --count N [--sleep S]`: `import` then `fetch`.
- `migrate`: one-time import of the old file layout (`processed.json`, the work `manifest.json`, `bundles/`, notes, transcripts,
  thumbnails) into the database. An existing database is first copied to `reel-notes.db.bak-YYYYMMDD-HHMMSS`. Old files are only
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
  `thumbs/<shortcode>.jpg`, `INDEX.md`, `by-tool/`, `by-topic/` and `site/`. Only files whose content changed are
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
- `site`: writes only `<kb>/site/index.html` and one page per note (the same code as `build`) (search, filters, runbook tabs, Develop runbook button).
- `develop-prompt <shortcode>`: prints the prompt that asks Claude for a fuller runbook; no model call.

## Notes and vocabulary

Each note is a runbook: an Overview, then one `### Tab:` per repo, tool, phase or action. A tab name is one or
two words, action verb first (`### Tab: Download repo`), written without numbers; the site numbers the tabs
("1. Download repo"). Each tab has a time
estimate, a first action, numbered steps, a check and gotchas. Areas and types come from
`~/.config/jq-tools/reel-notes/taxonomy.yaml` (created with defaults, never rewritten, edit freely). Topics and
tags are open and reused from the KB. Thumbnails are kept in the database and written to `<kb>/thumbs/<shortcode>.jpg` by `build`. Notes must not contain HTML comment markers
(validation rejects them). On the site, bare URLs become links and every fenced block is a narrow code box with a copy icon.

## Development

```
uv sync
uv run pytest
```

## License

MIT. See [LICENSE](LICENSE).
