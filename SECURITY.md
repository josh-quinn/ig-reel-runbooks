# Security

## Report a problem

Open a private security advisory on this repository (Security tab, "Report a vulnerability").
Do not post exploit details in a public issue. Expect a first reply within a week.

## What the tool touches

| Thing | Behaviour |
| --- | --- |
| Instagram login | None. Downloads use `yt-dlp --no-cookies-from-browser`, public reels only. |
| Instagram write actions | None. The tool never likes, follows, saves or posts. |
| Your Instagram export | Read locally. Keep it in `data/`, which git ignores. Never commit it. |
| Speech and OCR | Run on your machine (mlx-whisper, Apple Vision). Nothing is uploaded. |
| Note writing | A small Claude model in Claude Code reads transcript and caption text. That is the only step that sends reel text to a model. |
| The notes site | Static HTML. It contacts Instagram only when you click a thumbnail to play the reel. |
| Config | `~/.config/jq-tools/reel-runbooks/config.yaml`, created once, never rewritten. |

## Read this before running a command from a note

Notes are written from what a reel says and shows. A reel can be wrong, or can contain text
written to mislead a model. The tool checks the **shape** of every note, not whether it is true.
Read a command before you run it. Notes mark anything the video did not show as "not shown in
the video" and are told never to invent commands, versions or links.

## What was tested

See [docs/SECURITY-TESTING.md](docs/SECURITY-TESTING.md) for the scans run, their results, the
dates, and what was not tested.
