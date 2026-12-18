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
| `kb_path` | `~/development/reel-kb` | Where notes, transcripts, ledger and index are written |
| `work_path` | `~/.local/share/reel-notes/work` | Scratch folder for downloaded media and bundles |
| `whisper_model` | `mlx-community/whisper-small-mlx` | mlx-whisper model used for transcription |
| `frame_cap` | `12` | Most frames OCR'd per reel |
| `keep_media` | `false` | Keep video, audio and frames after processing |
| `connector_path` | `~/development/instagram-mcp` | Checkout of the audited instagram-mcp connector |

## Commands

Install once with `uv tool install --editable .`, then run `reel-notes <command>`: `config`, `guard`, `budget`,
`extract`, `brief`, `assemble`, `fetch-export`, `finish`, `index`, `check`, `status`, `regen`, `vocab`,
`develop-prompt`, `site`, `doctor`. The `skills/reel-notes/SKILL.md` skill drives them.

- `fetch-export <saved_posts.json> --count N [--sleep S]`: downloads the next N saved reels from an Instagram data
  export with yt-dlp (no cookies, no login), extracts each during the pacing pause (random 0.7-1.3 x S, default 20),
  writes briefs and a batch file per 5 reels, stops on a rate limit (exit 3), and resumes where it stopped.
- `brief <shortcode>...`: writes `<work>/briefs/rules.md`, one brief per reel and `batch-<n>.md` files of up to 5 reels.
- `assemble <shortcode> <body-file>`: builds the note from a writer's body file; code fills the source, author, date,
  thumbnail, transcript link and repo links, and prints precise errors for the writer.

- `vocab`: lists allowed areas and types and the topics and tags already in the KB, for the note writer.
- `doctor`: checks that ffmpeg, mlx_whisper and yt-dlp are installed and that this is an Apple Silicon Mac; prints the install command for anything missing.
- `site`: writes `<kb>/site/index.html` and one page per note (search, filters, runbook tabs, Develop runbook button).
- `develop-prompt <shortcode>`: prints the prompt that asks Claude for a fuller runbook; no model call.

## Notes and vocabulary

Each note is a runbook: an Overview, then one `### Tab:` per repo, tool, phase or action. A tab name is one or
two words, action verb first (`### Tab: Download repo`), written without numbers; the site numbers the tabs
("1. Download repo"). Each tab has a time
estimate, a first action, numbered steps, a check and gotchas. Areas and types come from
`~/.config/jq-tools/reel-notes/taxonomy.yaml` (created with defaults, never rewritten, edit freely). Topics and
tags are open and reused from the KB. Thumbnails are saved to `<kb>/thumbs/<shortcode>.jpg`. Notes must not contain HTML comment markers
(validation rejects them). On the site, bare URLs become links and every fenced block is a narrow code box with a copy icon.

## Development

```
uv sync
uv run pytest
```

## License

MIT. See [LICENSE](LICENSE).
