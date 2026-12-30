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
| Note writing | A small Claude model in Claude Code reads transcript, on-screen text and caption. Outside the app, that is the only step that sends reel text to a model. |
| The app | Listens on 127.0.0.1 only. To play a post it looks up the public files with `yt-dlp`, without a login, and passes them on without storing them. It does so for the posts on screen, or only when you press play with `media_ahead: no`. Other posts load Instagram's player when you press play. |
| App Update | Off until you name a program in `update_command`. The app holds no login; what that program does is yours to check. |
| App AI | Runs only when you ask, through your own Claude Code with its tools off. Prompts send caption, comments, creator and any transcript. "Ask AI" sends your question, the last questions and answers of that conversation, your folder names, and creator, type, folders, the start of the caption and the start of the runbook of every post that fits, which can be the whole library when a question needs it. What it proposes for folders happens only when you press the button. Folder suggestions send creator, type, the start of the caption and your folder names. "Make runbooks" and "Develop with AI" send what note writing sends; "Develop with AI" adds the comments. |
| Other AI tools | Off until you add `reel-runbooks mcp` to one. It opens the database for reading only and no network port. What the tool reads, such as captions, comments and transcripts, goes to the AI behind it. That text is written by strangers and can try to steer the AI; the server marks it as data, which is no guarantee. |
| Config | `config.yaml` and `app.yaml` in `~/.config/jq-tools/reel-runbooks/`, created once, never rewritten. |

## Read this before running a command from a note

Notes are written from what a reel says and shows. A reel can be wrong, or can contain text
written to mislead a model. The tool checks the **shape** of every note, not whether it is true.
Read a command before you run it. Notes mark anything the video did not show as "not shown in
the video" and are told never to invent commands, versions or links.

## What was tested

See [docs/SECURITY-TESTING.md](docs/SECURITY-TESTING.md) for the scans run, their results, the
dates, and what was not tested.
