# reel-runbooks: design

Status: draft, awaiting approval. Updated 2026-12-18 for the database-backed store (OpenSpec change `reel-store`). Date: 2026-12-17.

## Intent
The author saves Instagram reels about GitHub repos and dev tools. They want a local
knowledge base of what each reel teaches (what the tool is, the steps, the
commands), searchable by Claude, built cheaply and quickly. The point is to act
on the reels later, not to archive videos.

## Goals
- One markdown note per saved reel: tool and repo link, what it does, numbered
  steps and commands shown or spoken, tags, source URL.
- Incremental: new saves are picked up on the next run; nothing is processed twice.
- Cheap: local transcription and OCR, one small-model call per reel (about 1-2k tokens).
- Fast: about 10-20 s per reel, unattended; 100 reels in roughly 30 minutes.
- Claude can query the KB: `reel-runbooks search`, or the generated notes and index pages (optional read-only MCP later).
- State is one SQLite database (`db_path`), the single source of truth. Notes, transcripts, thumbnails and index
  pages are views that `reel-runbooks build` regenerates; deleting them loses nothing. The app reads and writes the same database. The old `processed.json` and
  manifest are no longer read; `reel-runbooks migrate` imports them once.

## Non-goals
- No cloud transcription, no image/vision model calls, no paid scraping services.
- No posting, liking, DMs or any write action on Instagram.
- No video archive: media is deleted after processing (kept only if configured).
- No dashboard or phone app (PIL's PWA stuff is out of scope).

## Anti-goals
- Anything that puts the Instagram session where Claude, a cloud service or git can read it.
- A tool that gets the account restricted: the pacing limits must not be loosened.

## Approaches considered
1. **Build on `YoppaV/instagram-mcp` (chosen).** It already lists saved
   collections and bulk-downloads with resume, a manifest, pacing and a request
   budget. It passed our audit (see below). We add transcription, OCR and notes.
   Trade-off: browser-driven, so account-risk exists; no PyPI release.
2. **PIL.** Rejected: needs a hosted `instagram-cli` that doesn't exist here,
   no transcription, unnamed AI step (audit 2026-12-17).
3. **Instagram data export + yt-dlp.** Safest for the account, but a one-time
   snapshot, slow to arrive, and `yt-dlp` gets 403 from Instagram.
4. **Paid Apify/transcript MCPs.** Rejected: per-reel cost, public reels only,
   transcript only (no on-screen steps).

## Design
Pipeline per run (`/reel-runbooks sync`):
1. **List and download.** `instagram-mcp`'s bulk download (`source=saved`, or one
   collection, `download_videos=true`) into `~/.local/share/reel-runbooks/work/`.
   Its manifest dedupes. The stdio server runs only while syncing.
2. **Transcribe.** `ffmpeg` extracts audio; `mlx-whisper` (small model, Apple GPU) writes a transcript.
3. **Read the screen.** `ffmpeg` scene-change sampling (max 12 frames, near-duplicates dropped), then
   OCR (Apple Vision via `ocrmac`; `tesseract` as fallback) to catch commands, repo names, URLs on screen.
4. **Bundle.** One JSON per reel: caption, author, URL, transcript, OCR text, shortcode.
5. **Write the note.** A Haiku-class subagent turns each bundle into the note
   template below. Reels with no speech and no on-screen text are logged and skipped.
6. **Clean up.** Delete media. Keep the transcript (cache, so a template change needs no re-download).
7. **Index.** Regenerate `INDEX.md` and `by-tool/` links.

Note template (`~/development/reel-kb/notes/<shortcode>-<slug>.md`): front matter
(source URL, author, saved date, tags, repo links), then What it is, Why it's
useful, Steps (numbered, with commands in code blocks), Gotchas, Transcript excerpt link.

## Decisions made by me (override any)
- Notes are written by a Haiku-class subagent inside the Claude Code session: no API key, small cost.
- Frames go through OCR only; no vision model.
- KB location `~/development/reel-kb/`, a setting in config.
- Config: `~/.config/jq-tools/reel-runbooks/config.yaml` (KB path, whisper model, frame cap,
  keep-media flag, instagram-mcp path). `TOOLS_CONFIG` env var overrides the root for tests.
- Instagram session lives in instagram-mcp's own folder (`~/.instagram-mcp/`), `chmod 700`, never in the KB or any git repo.
- Packaged as a Claude Code skill `reel-runbooks` with a small Python script for steps 2-4 and 6-7.

## Security conditions (from the audit)
- Install `instagram-mcp` at commit `22b2a7f`, with `mcp` bumped to `>=1.30.0`; run its tests after the bump.
- stdio only; never HTTP/Docker mode. Don't open the repo as an agent workspace.
- Run `snyk-agent-scan` against the installed server with no session saved before the first real login.
- Prefer a spare Instagram account; keep default request budgets (150/h, 800/day).
- Report: `~/development/privacy-audits/yoppav-instagram-mcp/2026-12-17/report.md`.

## Open for the builder
- Whether `mcp>=1.30.0` breaks instagram-mcp (decided by its test suite).
- Exact ffmpeg scene threshold (tune on 5 real reels).

## Size and process
A small project. I'm skipping the separate reviewer pass to keep it cheap; the
plan will be test-first for the script (fixtures, no network).
