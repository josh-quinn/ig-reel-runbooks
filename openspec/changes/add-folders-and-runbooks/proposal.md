# Proposal

## Why

The library has 76 flat groups, 40 of them with fewer than five posts, so the sidebar is a long list with no structure.
AI organising uses a larger model than the job needs. The owner's 250 finished runbooks sit in a separate tool with its
own database and site, although every one of them belongs to a post in this library.

## What Changes

- **Folders and sub-folders.** Groups become folders that can hold folders. Dropping one folder on another combines
  them. Double-clicking a name renames it, and double-clicking an icon changes it.
- **Imports follow the tree.** An Instagram collection stays linked to its folder when the folder is renamed, moved,
  nested or merged, so a new export adds new posts in the right place and never repeats a folder or a placement.
- **One database.** The app keeps its data in the reel-runbooks SQLite file. **BREAKING** for the app's own
  `library.db`: it is copied over once and kept as a backup.
- **Cheaper AI organising.** A small model sorts, larger batches carry less overhead, posts that were already checked
  are skipped, and the dialog shows the expected cost before a run.
- **Runbooks section.** A Posts / Runbooks switch opens a second folder tree with search, filters, a reading view and
  every runbook already made. New runbooks are made from the app by the existing reel-runbooks tool.

## Capabilities

### New Capabilities
- `folder-tree`: folders, sub-folders, combining by drag, names, icons, and how imports follow them.
- `shared-database`: one SQLite file used by this app and reel-runbooks, and the one-time move into it.
- `runbook-library`: browsing, searching, filing and reading runbooks.
- `runbook-making`: turning saved reels into runbooks from the app, with status and progress.

### Modified Capabilities
- `post-grouping`: adds model choice, cost and skip rules to AI organising. Existing requirements stay as they are.

## Impact

- `src/db.rs`, `src/import.rs`, `src/ai.rs`, `src/server.rs`, `src/config.rs`, `web/`, `DESIGN.md`, `README.md`, new ADRs.
- `ig-reel-runbooks`: `fetch` accepts chosen reels, and `import` reads export captions correctly.
- The owner's export program: the export gains `collections.json` with each collection's id and name.
- Mockups: `.stitch/designs/` (nested folders, runbooks library, runbook reading view).
