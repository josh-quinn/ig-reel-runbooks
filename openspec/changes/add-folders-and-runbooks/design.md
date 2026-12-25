# Design

## Context

The app (Rust, SQLite) keeps `library.db`: 1,652 posts, 76 groups, 1,055 posts in a group and 597 in none. reel-runbooks
(Python, SQLite in WAL mode) keeps `reel-runbooks.db`: 255 reels, 250 of them with a runbook. Every one of the 255 is also in the
app's library, matched by Instagram shortcode. Table names do not collide. reel-runbooks refuses a file whose `user_version`
is newer than its own, and ignores tables it does not know.

## Goals / Non-Goals

**Goals:** a sidebar with structure, imports that respect it, cheap AI organising, one place to read and make runbooks.

**Non-Goals:**
- Editing a runbook's text. Its files are generated from the database, as today.
- Making runbooks from photos and carousels with the full pipeline. The existing Runbook prompt covers them.
- Writing changes back to Instagram.
- The `guard` and `budget` commands, which belong to the retired Instagram connector, and the finished `migrate` command.

## Decisions

**One file, two owners.** The app's tables move into `reel-runbooks.db`. Python alone writes the reel and note tables, and Rust
alone writes its own. The app keeps its schema version in its own table and never sets `user_version`. Alternative: keep two files
and attach one to the other. Rejected because SQLite does not commit across attached files atomically in WAL mode, and because
the owner asked for one database. Alternative: rewrite the Python tool in Rust. Rejected: it works, is tested, and wraps
Python tools for speech and text recognition.

**Folders are the groups table with a parent.** `groups` gains `parent_id`, `icon` and `section` (posts or runbooks), with names
unique per parent. Membership, undo, merge and AI suggestions keep working on ids. Alternative: store a path in the name.
Rejected because each move would rewrite every folder below it.

**What a drop does depends on the target.** Two plain folders combine into a new one named "Code and Music", ready to rename. A
folder that already has sub-folders takes the dropped one in, and so does an empty one, since there is nothing to combine. Without that rule a third folder would create another level
each time. The target shows "Combine into a new folder" or "Move inside" while dragging.

**Import links are explicit.** The existing `folders` table maps a collection to a group id, and `imported` records each
placement already made. Both survive renames and moves because they hold ids. The table gains `section` and `source_id`:
the Instagram collection id when the export has `collections.json`, and an area and topic for runbooks. Without ids, a
collection renamed on Instagram is a new folder, which the owner can merge once.

**AI: small model, bigger batches.** Measured on made-up posts with captions cut to 274 characters, the real average, and 76
folder names. One run each, so treat the costs as approximate:

| Model, effort | Posts per request | Cost per request | Right |
|---|---|---|---|
| Sonnet, default (today) | 40 | $0.046 | 40 of 40 |
| Sonnet, low | 40 | $0.036 | 40 of 40 |
| Haiku, low | 40 | $0.002 | 38 of 40 |
| Haiku, low | 150 | $0.007 | 150 and 144 of 150 |

For all 1,652 posts that is about $1.90 today and about $0.13 with Haiku at 150 per request plus one Sonnet planning
request. Real captions are harder than these, so task 3.4 compares both models on posts the owner already filed before the
default changes. Costs are what Claude Code reports; on a subscription they count towards its limits instead.

**No creator rule.** Filing a post where its creator's other posts are was tested on the owner's library: right for 174 of 193
guesses, but it covers only 50 of the 597 unsorted posts. The saving is under one cent, so it is left out.

**The Python tool makes runbooks, the app writes them.** The app calls `reel-runbooks fetch <shortcodes>`, reads the brief that
makes, asks Haiku without tools for the body, and passes it to `reel-runbooks assemble`, which validates and stores it. Then
`reel-runbooks build` refreshes the notes folder. Downloads keep the tool's 20 second pause.

**First runbook folders come from the notes.** Every note already has an area (7 in use) and topics (25), so the first tree costs
nothing. Posts could not supply it: 168 of the 250 runbooks belong to posts that are in no folder.

**The full view keeps the post in sight.** The post panel stays on the right with the picture, caption, hashtags and comments,
as the owner drew it in Stitch, because links and commands are often in the comments.

**Instagram's player, on a press.** Videos and carousels play in Instagram's embed, as the reel-runbooks site does for reels. It
covers all posts at once, with no download and no login. The page allows frames from www.instagram.com only, and one is made only
when the owner presses play, because Instagram then sees which post was opened. Alternative: keep local copies. Rejected for now:
many gigabytes, and Instagram often refuses carousels without a login.

### Where each reel-runbooks function goes

| reel-runbooks | In the app |
|---|---|
| `site`, `index`: list, note page, tabs, copy buttons | Runbooks list, panel and full view |
| `search` with area, topic, type, tag, creator, dates | Search, folders and filters |
| `status` | Counts, and Waiting, Unavailable, Skipped |
| `import`, `fetch-export` | Run by the app's own import |
| `fetch`, `extract`, `brief`, `assemble`, `--retry-unavailable` | Make runbooks, Retry |
| `develop-prompt` | Copy prompt, Develop with AI |
| `vocab`, taxonomy | Filter choices and first folders |
| `build` | Runs after new runbooks |
| `doctor` | Shown when a needed program is missing |
| `check`, `config` | Stay on the command line |

## Risks / Trade-offs

- Moving data can lose it → back up first, one transaction, compare counts, keep `library.db`, test on a copy of the real file.
- Two programs write one file → short transactions, WAL and a busy timeout on both sides, and a test that runs both.
- A small model files more posts wrongly → nothing moves until applied, and the model is a setting.
- Double-click also fires a click → the first click only opens the folder, which is harmless.
- Instagram may block downloads without a login → unchanged from today; the run stops and resumes.
- `add-saved-organiser` is finished but not archived → archive it before this change, so that `post-grouping` has a base.
