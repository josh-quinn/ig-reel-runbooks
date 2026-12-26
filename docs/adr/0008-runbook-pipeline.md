# 8. Make runbooks by running reel-runbooks one reel at a time

Status: accepted, 2026-12-25

## Decision

The app runs the `reel-runbooks` command for downloading, transcribing, checking and storing, and asks a small Claude model without
tools for the text in between. It finishes one reel before it starts the next, with at least 20 seconds between downloads. The
state of a reel lives in the `reels` table of reel-runbooks and nowhere else.

Videos and carousels play in Instagram's embedded player, which is loaded on a press.

## Why

- One program owns the format of a runbook, its checks and its tables. A second copy in Rust would drift from it.
- One reel at a time costs one model call each, but a stop, a crash or a rate limit loses at most the reel in progress.
- The model gets caption, transcript and text on screen, which strangers wrote. Without tools the worst it can do is a bad
  text, and the check refuses most of those.
- The library holds no videos. Keeping them would take many gigabytes, and direct links to them expire.

## Consequences

- The app reads the output of `doctor`, `fetch` and `assemble`. A change of their wording there needs a change here.
- `fetch` runs in a process group of its own, so a stop also ends yt-dlp, ffmpeg and the transcription.
- Pressing play tells Instagram which post is watched, from this machine's address. Nothing else on the page contacts Instagram.
- A post that its author deleted or hid does not play.
