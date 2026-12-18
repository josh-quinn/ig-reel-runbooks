# Design

## Context

Greenfield, single user, Apple M1 Max, macOS. Nothing is installed yet. Motivation and scope are in `proposal.md`; behavior is in the specs. `YoppaV/instagram-mcp` was audited on 2026-12-17 (report: `~/development/privacy-audits/yoppav-instagram-mcp/2026-12-17/report.md`). Verdict was "needs your decision", with the conditions repeated below.

## Goals / Non-Goals

**Goals:**
- Cheap and fast: local transcription and OCR, one small-model call per reel, about 10-20 s per reel.
- Incremental and resumable; nothing processed twice.
- Test-first script with fixtures and no network.

**Non-Goals:**
- Cloud transcription, vision models, paid scrapers, Instagram write actions, dashboard, phone app, video archive.

## Decisions

1. **Listing and download use `YoppaV/instagram-mcp`, pinned to `22b2a7f` with `mcp>=1.30.0,<2`.** Sandbox run 2026-12-18: uncapped pulls mcp 2.x and breaks 8 tests; capped passes 329. It already has resume, a manifest, pacing and a request budget. Alternatives rejected: PIL (needs a hosted `instagram-cli` that is not installed; no transcription), data export plus `yt-dlp` (403s, snapshot only), paid Apify/transcript MCPs (per-reel cost, public reels only).
2. **Transcription is `ffmpeg` + `mlx-whisper` small model.** Runs on the Apple GPU, no network.
3. **On-screen text is OCR only.** `ffmpeg` scene sampling (cap 12, near-duplicates dropped), then `ocrmac` (Apple Vision), `tesseract` as fallback. Threshold tuned on about 5 real reels. A vision model would cost more per reel and add a cloud call.
4. **Notes are written by a Haiku-class subagent in the Claude Code session.** No API key. The script only builds the bundle and consumes the finished note; it never calls a model.
5. **One Python package, `reel_notes`, with subcommands** `config`, `extract`, `bundle`, `cleanup`, `index`. Pure functions take paths in and return data, so tests use fixtures. External programs (`ffmpeg`, `mlx_whisper`, OCR) sit behind small adapters that tests replace with fakes.
6. **State is files.** A `processed.json` ledger in the KB maps shortcode to status (`noted`, `skipped`), which is what makes runs incremental. Transcripts are kept as `<kb>/transcripts/<shortcode>.txt`.
7. **Config lives at `~/.config/jq-tools/reel-notes/config.yaml`** (per the user's global rule), created on first run, never rewritten after. `TOOLS_CONFIG` overrides the root. The KB path is a setting (default `~/development/reel-kb/`).
8. **Packaged as a Claude Code skill `reel-notes`** whose `sync` instructions drive the MCP download, call the script, spawn the note-writing subagent per bundle, then run cleanup and index.
9. **Connector is registered per project, stdio only.** Its session folder is `chmod 700` and is never inside the KB or a git repo. The connector repo is never opened as an agent workspace (its `AGENTS.md` tells agents to write to memory folders).
10. **Writer briefs are capped at 3800 characters per file (measured 2026-12-18: a Haiku subagent's Read returned a 4 KB file whole, a cut stub at 8, 12 and 16 KB, and a hook refusal at 24 KB).** `reel-notes brief` splits a long reel into `<shortcode>-p1.md`, `-p2.md`, ... and keeps `rules.md` under the cap, so a writer's Read should return each file whole. 8000 matches the bundle input cap, so a typical reel is one file. NOT yet measured: the run that built `brief` could not spawn a Haiku subagent to Read 4, 8, 12, 16 and 24 KB probe files. Measure with a Haiku subagent, then set `MAX_BRIEF_CHARS` in `src/reel_notes/brief.py` and replace this line with the measured limit.

## Risks / Trade-offs

- **Account restriction.** The connector spoofs browser fingerprints and Instagram's terms forbid automation. Mitigation: spare account preferred, default budgets, no way to raise them. The user decides.
- **Vulnerable dependencies.** `mcp==1.27.1` has 9 known issues, `httpx==0.28.1` has 2 with no fix. Mostly HTTP/OAuth paths, which stdio avoids. Bumping `mcp` might break the connector. Its own tests decide.
- **`snyk-agent-scan` must start the server** to read tool descriptions, so it runs only after install, before any login, on a one-server config. A default scan would upload tool names of everything on the machine.
- **Installing and running third-party code.** Per the user's privacy rule, an audit target is never built or run outside a sandbox. Steps that install or run the connector are therefore human-gated.
- **OCR noise** on small terminal text can produce wrong commands. Notes keep a transcript link so the source is checkable.

## Migration Plan

None. New project. Rollback is deleting the KB, work folder and config folder.

## Open Questions

- Exact scene threshold (tune on real reels).
- Which Instagram account to use (the user's call).
