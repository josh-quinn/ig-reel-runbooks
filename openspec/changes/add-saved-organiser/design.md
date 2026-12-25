## Context

One user, one Mac (Apple M1 Max). Should stay fast with several thousand posts. Mockups: Stitch project 10563011517900348948. Stitch also gets
no real post data.

## Goals / Non-Goals

**Goals:** fast browsing, easy bulk regrouping, prompts on a post. **Non-goals:** fetching from Instagram, phone layout,
sync back to Instagram, multiple users.

## Decisions

- **Rust backend** (owner's choice). Rattle was rejected for now: x86-64 Linux only.
- **Dependencies (proposed):** `tiny_http`, `rusqlite` with bundled SQLite and FTS5, `serde`, `serde_json`. Chosen over
  `axum` plus `tokio` as smaller for a single user. Recorded in an ADR with task 1.1.
- **Front end:** plain HTML, CSS and JavaScript built into the binary; no framework and no CDN, unlike the Stitch HTML,
  which is a visual reference only. Colours are CSS variables so dark mode is one switch.
- **Storage:** SQLite. Data under `~/development/saved-organiser-data/` (a config setting); config in
  `~/.config/jq-tools/saved-organiser/config.yaml`, with `TOOLS_CONFIG` override.
- **Group membership** records who placed it (import, owner, AI), which implements "manual placements win".
- **AI:** `claude -p --tools "" --strict-mcp-config`, structured output checked before use. Grouping runs in batches
  and proposes group names before assigning posts.
- **Input boundary:** one importer module reads the export folder; the rest of the app knows only its own tables, so
  another source can be added as another importer. Real exports are used for local trials only and never committed.
- **Transcripts:** an optional configured command that takes a video path and prints text. No link to `reel-runbooks`.
- **Look:** `DESIGN.md` at the repository root.
- **Design checks:** impeccable and browser screenshots, after its skill has been audited.

## Risks / Trade-offs

- Prompt injection from captions -> no tools, output validated and escaped.
- Grouping 1,650 posts is slow and uses Claude quota -> batches, resumable, progress shown.
- Personal data could be committed -> data lives outside the repository and `.gitignore` covers export files.
