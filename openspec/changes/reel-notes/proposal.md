# Proposal

## Why

The author saves Instagram reels that are mostly GitHub repos and dev tools, then never acts on them. The value is in the steps and commands the videos show, which are hard to find again. A local, cheap, fast knowledge base of one note per reel, queryable by Claude, makes them usable.

## What Changes

- Add a `/reel-notes sync` flow that lists saved reels through a pinned, audited `instagram-mcp`, downloads new ones, and skips any already processed.
- Add local extraction: audio transcript (`ffmpeg` + `mlx-whisper`) and on-screen text (scene-change frames + Apple Vision OCR, `tesseract` fallback). No cloud transcription, no vision-model calls.
- Add note writing: one markdown note per reel by a small-model subagent inside the Claude Code session, with media deleted afterwards and transcripts cached.
- Add a generated `INDEX.md` and `by-tool/` links so Claude can query the KB as plain files.
- Add config under `~/.config/jq-tools/reel-notes/` with a `TOOLS_CONFIG` override.
- Enforce account-safety conditions: stdio only, read-only, default request budgets, session folder `chmod 700`, no session data in the KB or git.

## Capabilities

### New Capabilities

- `reel-ingest`: Listing saved reels and downloading only new ones, read-only and within request budgets.
- `reel-extraction`: Turning a downloaded reel into a transcript, on-screen text and a per-reel bundle, locally.
- `reel-knowledge-base`: Writing notes, cleaning up media, caching transcripts and maintaining the index.
- `reel-notes-config`: Where settings live, their defaults and the test override.

### Modified Capabilities

None. `openspec/specs/` is empty.

## Impact

- New repo contents: a Python script, a `reel-notes` Claude Code skill, test fixtures.
- New local dependencies: `ffmpeg`, `mlx-whisper`, `ocrmac`; `tesseract` optional.
- External: `YoppaV/instagram-mcp` at commit `22b2a7f` with `mcp>=1.30.0`, registered for this project only.
- Writes to `~/development/reel-kb/`, `~/.local/share/reel-notes/work/`, `~/.config/jq-tools/reel-notes/`.
- Out of scope: cloud transcription, vision models, paid scrapers, any Instagram write action, a dashboard or phone app, video archiving.
