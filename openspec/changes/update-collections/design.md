# Design

## Context

The owner's export program can only export everything: the collections, every page of the saved list, then collections that
came up short one by one. The run on 24 December took 17 minutes. `import.rs` reads its folder, adds only placements it has not made before (table
`imported`) and never removes, so it can already take a partial export.

Measured offline on that export (1,652 posts, 80 collections):

| Question | Result |
|---|---|
| Is the saved list newest first? | Yes: 347 of 347 neighbours with an exact saved time are in order |
| Does a post say which collections it is in? | Yes: 1,075 of 1,076 placements are in the post's own `saved_collection_ids` |
| Can a collection's count be compared with what the library holds? | No: 29 collections count more than they list, because removed posts are still counted |
| Does the list give the saved time? | No. 1,304 of 1,652 are estimates |

Not known: the order inside a collection's own list. So a collection that must be read is read to its end; the largest holds 133
posts, 7 pages.

## Goals / Non-Goals

**Goals:** a usual update in well under a minute; no wrong or lost placement after an interrupted run; no login in the app.

**Non-Goals:** automatic or scheduled updates; removing what was unsaved; comments of new posts (`--comments` stays a separate
command); reading Instagram from Rust.

## Decisions

**Known posts mark where to stop, not a timestamp.** The list is newest first, so everything above the first fully known page is
new. The owner's idea, taking what was saved after the last import, cannot be done directly because Instagram gives no saved time.
The alternative of comparing everything needs all 79 pages. Requiring a whole known page, not one known post, keeps a post that
was saved again from ending the search early.

**The import record is kept, for what only it can tell.** Counts are compared with the last recorded count, not with the library,
because of the 29 collections above. Table `updates` (`full`, `started_at`, `finished_at`, `new_posts`, `placed`) and table
`collection_counts` (`source_id`, `count`), as step 3 of the app's own schema. The counts are not a column of `folders`, because undoing
a folder change would then bring back an old count. Both are written in the transaction of the import, so an update that
did not finish leaves no trace.

**First update.** No counts are recorded yet, so the count is compared with the number of imported posts. That reads the 29
collections once. The first real one took 15 minutes, with 152 new pictures; the second took 18 seconds. Later ones cost 6 requests plus one for each changed collection.

**The work stays in the owner's export program.** It has the session, the pauses and the export shape. The app writes a request file and runs the
configured `update_command` with `--update <request> --out <folder>`; the program writes an ordinary export folder holding only
what is new, and `progress.json` for the app to read, as reel-runbooks' batch file is read today. The app knows only this contract,
so another source can take its place.
- Request: `full`, known shortcodes, `since`, and the last count per collection by id, or by name until an id is known.
- `collections.json` lists every collection with its count, so names and ids stay matched; a collection without news has an empty one.
- Exit code 3 means log in again and 4 rate limited. In this mode the program never prompts.

**`update_command` is empty by default.** The app never writes its configuration file; the owner adds the line once.

**Dates.** A new post gets the start of the last update, or the newest date in the library, or its publication date if later, one
second apart in list order. In the importer an estimate never replaces a date that is there.
Instagram's saved list leaves out some posts that a collection still lists: 145 here, published from April 2023 to May 2024. They
were not saved just now, so they get their publication date. The first real update dated them as new; that was corrected by hand.

**The Update row** is pinned at the bottom of the Posts sidebar, where Runbooks has "Not made yet" and the Stitch screen has its AI
row. It carries the time of the last update, so the state is visible without a click. Pressing it starts at once, because an update only adds. The full check sits in
a small menu beside it. While running, the row shows the step and Stop. Errors stay in the row until the next update.

**Bordered style** is one block of CSS under `data-look="bordered"`, using the same colour variables; details in `DESIGN.md`.

**A full check** reads the whole saved list and no single collection, because every post names its collections. That took 8 of the
17 minutes. The app estimates the time from the number of posts.

## Risks / Trade-offs

- [Quick update misses a swap with an unchanged count] → full check; the menu shows when the last one was.
- [Instagram limits or flags the account] → only on a press, one at a time, the existing pauses, stop at the first refusal.
- [Instagram changes its answers] → anything that is not the expected data stops the run; nothing is imported.
- [The owner's export program is not in this repository] → the app's tests use a stand-in for the contract; the script has its own tests beside it.
- [Schema step on the real database] → adds two tables only; back up first.
