---
name: reel-notes
description: Turn saved Instagram reels into a local markdown knowledge base, one note per reel. Use for "/reel-notes sync", "/reel-notes status", "/reel-notes regen", or when asked to add, update or check saved reels notes.
allowed-tools: Bash(reel-notes:*) Read Write Agent mcp__instagram__auth_status mcp__instagram__get_saved_collections mcp__instagram__get_saved_posts mcp__instagram__download_media mcp__instagram__start_bulk_download mcp__instagram__bulk_download_status mcp__instagram__cancel_bulk_download
---

# reel-notes

Transcription and OCR run locally; you only write one short body per reel. The KB is plain files, so to
answer questions about a saved reel read `<kb>/INDEX.md`, then `by-tool/`, `by-topic/` and the note. Run `reel-notes config`
to see where the KB, work folder and note template are.

## sync

1. Stop unless the connector is the audited one:

```
reel-notes guard
```

2. List the saved reels (all, or the collection the user names) with the Instagram connector's read tools. Keep
   only reels whose shortcode is not in `<kb>/processed.json`.
3. Before every Instagram request, take one unit of budget. Exit 3 means the hourly or daily limit is used up:
   stop, tell the user how many reels remain, and finish what is already downloaded. The next run resumes.

```
reel-notes budget spend
```

4. Download each new reel into `<work>/downloads/<shortcode>.mp4` and write `<work>/manifest.json`, a list of
   `{"shortcode", "url", "author", "caption", "saved_date", "video"}`.
5. Extract. It prints one `bundle <path>` line per reel that needs a note and the average seconds per reel.

```
reel-notes extract <work>/manifest.json
```

6. Write the writer briefs. This creates `<work>/briefs/rules.md` (format, vocabulary from `reel-notes vocab`,
   rules), one small brief per reel, and `batch-<n>.md` files of up to 5 reels. Each prints a `batch <path>` line.

```
reel-notes brief <shortcode>...
```

   For each batch file start one Haiku-class subagent whose whole prompt is: "Read <batch path> and follow it."
   The writer reads the batch file, the rules and the reel briefs, and writes only a BODY file per reel to
   `<work>/bodies/<shortcode>.md` (small front matter with tool, summary, area, topics, type, tags, then the title,
   Overview and Runbook tabs). It runs no commands and writes no full note.

7. For each body, assemble the note (code adds source URL, author, date, thumbnail, transcript link and repo
   links, strips HTML comments and validates). On errors it prints what to fix; send those lines back to a writer
   to fix the body, then assemble again. Then record the reel, which validates the note and deletes its media.

```
reel-notes assemble <shortcode> <work>/bodies/<shortcode>.md
reel-notes finish <shortcode>
```

8. Rebuild the index and the browsable site, check the KB holds no session or media files, and report the new
   count and average seconds per reel.

```
reel-notes index
reel-notes site
reel-notes check
```

## sync from an Instagram export

When the connector is unavailable, fetch from the data export with no login or cookies. It downloads the next N
reels not yet in the ledger or manifest, extracts each during the pacing pause, writes briefs and a `batch <path>`
line per 5 reels, and stops on a rate limit (exit 3). Run it again to resume. Then do steps 6 to 8 for each batch.

```
reel-notes fetch-export <saved_posts.json> --count 25
```

## site

`reel-notes site` writes `<kb>/site/index.html` (search, area, topic, type, tag and saved-date filters) and one
page per note: overview beside the thumbnail (about 20 percent of the row), a numbered tab per runbook tab, code blocks with copy buttons, and a Develop runbook button. Open the
file in a browser; it needs no network.

## develop-prompt

For one reel, print the prompt the Develop runbook button copies (goal, note, source URL, caption, transcript
and bundle paths, instructions for a fuller runbook). Use it when the user asks to develop or expand a note.

```
reel-notes develop-prompt <shortcode>
```

## doctor
Run first on a new machine. Lists missing tools with the command that installs each.
```
reel-notes doctor
```
## status

```
reel-notes status
```

## regen

Rewrite notes after the template changes, from cached transcripts and bundles, with no download. List the
bundles, then run `reel-notes brief` on their shortcodes and repeat steps 6 and 7.

```
reel-notes regen
```
