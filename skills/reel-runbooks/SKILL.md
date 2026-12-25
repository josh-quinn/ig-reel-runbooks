---
name: reel-runbooks
description: Turn saved Instagram reels into a local markdown knowledge base, one note per reel. Use for "/reel-runbooks sync", "/reel-runbooks status", or when asked to add, update or check saved reels notes.
allowed-tools: Bash(reel-runbooks:*) Read Write Agent mcp__instagram__auth_status mcp__instagram__get_saved_collections mcp__instagram__get_saved_posts mcp__instagram__download_media mcp__instagram__start_bulk_download mcp__instagram__bulk_download_status mcp__instagram__cancel_bulk_download
---

# reel-runbooks

Transcription and OCR run locally; you only write one short body per reel. State lives in one SQLite database, the source of truth (`reel-runbooks status` counts reels by status). The KB folder holds generated views that `reel-runbooks build` rebuilds and that are safe to delete; nothing reads the old `processed.json` or `manifest.json`. To
answer questions about a saved reel read `<kb>/INDEX.md`, then `by-tool/`, `by-topic/` and the note. Run `reel-runbooks config`
to see where the KB, work folder and note template are.

## sync

1. Stop unless the connector is the audited one:

```
reel-runbooks guard
```

2. List the saved reels (all, or the collection the user names) with the Instagram connector's read tools. Keep
   only reels the database does not already hold (`reel-runbooks import` records an export's reels as `saved` and brings its posts into the app, which `reel-runbooks app` opens).
3. Before every Instagram request, take one unit of budget. Exit 3 means the hourly or daily limit is used up:
   stop, tell the user how many reels remain, and finish what is already downloaded. The next run resumes.

```
reel-runbooks budget spend
```

4. Download each new reel into `<work>/downloads/<shortcode>.mp4`; its reel must be `downloaded` in the database.
5. Extract. It reads every `downloaded` reel's video, stores transcript, on-screen text and thumbnail in the database
   (status `extracted`; a reel with nothing to read becomes `skipped`), and prints one `extracted <shortcode>` line per
   reel and the average seconds per reel. Run it again to retry a reel whose extraction failed.

```
reel-runbooks extract
```

6. Write the writer briefs. This creates `<work>/briefs/rules.md` (format, vocabulary from `reel-runbooks vocab`,
   rules), one small brief per reel, and `batch-<n>.md` files of up to 5 reels. Each prints a `batch <path>` line.

```
reel-runbooks brief <shortcode>...
```

   For each batch file start one Haiku-class subagent whose whole prompt is: "Read <batch path> and follow it."
   The writer reads the batch file, the rules and the reel briefs, and writes only a BODY file per reel to
   `<work>/bodies/<shortcode>.md` (small front matter with tool, summary, area, topics, type, tags, then the title,
   Overview and Runbook tabs). It runs no commands and writes no full note.

7. For each body, assemble the note (code adds source URL, author, date, thumbnail and repo
   links from the reel row, strips HTML comments and validates). On errors it prints what to fix; send those lines back to a writer
   to fix the body, then assemble again. A valid body is stored in the database, the reel becomes `noted` and its
   scratch media is deleted. `reel-runbooks finish` is a deprecated alias that only points back here.

```
reel-runbooks assemble <shortcode> <work>/bodies/<shortcode>.md
reel-runbooks finish <shortcode>
```

8. Write the views (notes, transcripts, thumbnails, index pages and the browsable site) from the database, check the
   database and the KB holds no session or media files, and report the new count and average seconds per reel.
   `build` rewrites only files that changed.

```
reel-runbooks build
reel-runbooks check
```

To refresh only part of the views, `index` writes `INDEX.md`, `by-tool/` and `by-topic/`, and `site` writes the site.

```
reel-runbooks index
reel-runbooks site
```

## sync from an Instagram export

When the connector is unavailable, work from the data export with no login or cookies. Record its reels in the
database first (no network, safe to repeat), then fetch the newest saved ones. Fetch needs only the database, extracts
each reel during the pacing pause, writes briefs and a `batch <path>` line per 5 reels, and stops on a rate limit
(exit 3). Run it again to resume. A reel Instagram withholds is marked `unavailable` and skipped; add
`--retry-unavailable` to try those again. `fetch-export` does import then fetch in one step. Then do steps 6 to 8 for
each batch.

```
reel-runbooks import <saved_posts.json>
reel-runbooks fetch --count 25
reel-runbooks fetch-export <saved_posts.json> --count 25
```

## site

`reel-runbooks site` writes `<kb>/site/index.html` (search, area, topic, type, tag and saved-date filters) and one
page per note: overview beside the thumbnail (about 20 percent of the row), a numbered tab per runbook tab, code blocks with copy buttons, and a Develop runbook button. Open the
file in a browser; it needs no network.

## search
`reel-runbooks search <words>` finds notes by ranked full-text search over title, summary, author, overview and runbook. It
prints the shortcode, title, a snippet and the note file's path, so read the path for the whole note. Every word must
match. Narrow with `--area`, `--topic`, `--type`, `--tag`, `--creator` and `--from` / `--to` (saved dates,
`YYYY-MM-DD`). A note is searchable as soon as `assemble` stores it. Prefer it over grepping the notes folder.
```
reel-runbooks search docker --area coding --from 2026-01-01
```
## develop-prompt

For one reel, print the prompt the Develop runbook button copies (goal, note, source URL, caption, transcript
path, instructions for a fuller runbook). Use it when the user asks to develop or expand a note.

```
reel-runbooks develop-prompt <shortcode>
```

## doctor
Run first on a new machine. Lists missing tools with the command that installs each.
```
reel-runbooks doctor
```
## status

Prints the number of reels in each status (`saved`, `downloaded`, `extracted`, `noted`, `skipped`, `unavailable`) from the database.

```
reel-runbooks status
```

## migrate

One-time import of the old file layout (`processed.json`, `manifest.json`, bundles, notes) into the database; after it nothing reads those files. Backs up an existing database, never touches the old files, prints counts per status, `warnings` and `differences` (notes whose rebuilt text differs from the old note). Running it again adds nothing.

```
reel-runbooks migrate
```
