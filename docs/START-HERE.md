# reel-runbooks: start here

**Next action (10 seconds):** open the app.

```sh
reel-runbooks app
```

Open the address it prints. Press **Runbooks**, pick one, click its first tab. Do the **First action** line. That is the whole tool.

![How reel-runbooks works](architecture.svg)

[Open the interactive diagram](architecture.html)

The tools it is built from:

![The stack](stack.svg)

[Open the interactive stack diagram](stack.html)

## What it does

You save a reel. It becomes a mini runbook: what the reel shows, then tabs with numbered steps, a time estimate and a "did it work" check.

## Use it (pick one)

### A. Try something from a saved reel (2 minutes to start)

1. Open the app (command above) and press **Runbooks**.
2. Search a word, or filter by **Type**, **Tag** or saved date.
3. Open a runbook. **Open full view** shows it beside its post.
4. Work down the tabs.

### B. Ask Claude about your notes (1 minute)

1. Open Claude Code in `~/development/reel-kb`.
2. Ask: "which saved reels cover local AI tools?"
3. Claude reads the notes and answers with links.

### C. Get a fuller guide for one note (1 minute)

1. Open the runbook in the app.
2. Click **Copy prompt**.
3. Paste it into Claude.

## Add new reels (about 25 minutes for 25 reels, mostly waiting)

You need a fresh Instagram data export, because the tool never logs in.

**In the app:** press **Update** at the foot of the sidebar and follow the steps it shows. Then open **Runbooks** and press
**Make runbooks**.

**In the terminal:**

1. In Instagram, download your data as JSON. Unzip it.
2. Run, with your own path and a count:
   ```sh
   reel-runbooks import <path>/saved_posts.json
   reel-runbooks fetch-export <path>/saved_posts.json --count 25 --sleep 20
   ```
   It downloads public reels without logging in, one every ~20 seconds, and skips reels it already did.
3. In Claude Code, run the `reel-runbooks` skill. It writes the notes, 10 reels per writer.
4. Write the notes and index:
   ```sh
   reel-runbooks build
   ```
   `build` writes them from the database. Only changed files are rewritten.
5. Check nothing is broken:
   ```sh
   reel-runbooks check && reel-runbooks status
   ```

## If something goes wrong

| What you see | Do this |
| --- | --- |
| `rate limit` and the run stops | Wait an hour. Run the same command again. It resumes. |
| A reel says "isn't available to everyone" | Private or restricted. Skip it. |
| `FAIL <id>: ...` while writing a note | Fix the line the message names in `<work>/bodies/<id>.md`, then run `reel-runbooks assemble <id> <that file>`. |
| Note looks thin | The reel had little speech or text. Open the transcript link on the note. |
| Notes look old, or a file in the KB was edited or deleted | Run `reel-runbooks build`. The files are a cache of the database, so nothing is lost. |
| You still have the old `processed.json` and `manifest.json` | Run `reel-runbooks migrate` once. After that nothing reads those files. |

## Where things live

- The database, the one source of truth for every reel: `reel-runbooks.db` in `~/development/reel-kb/` (`db_path` in the config moves it). Back it up.
- Notes, thumbnails, transcripts and index pages, all rebuilt by `build` and safe to delete: `~/development/reel-kb/`
- Settings: `config.yaml` (the command) and `app.yaml` (the app) in `~/.config/jq-tools/reel-runbooks/`
- Scratch downloads (temporary): `~/.local/share/reel-runbooks/work/`
- Your Instagram export: `data/` in this repo. It is git-ignored. Never commit it.

## Rules it follows

- No Instagram login and no cookies.
- Nothing is posted or changed on Instagram.
- Missing details are marked "not shown in the video". Nothing is invented.

More detail: [README](../README.md).
