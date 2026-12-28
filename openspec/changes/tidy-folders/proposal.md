# Proposal

## Why

"Organise with AI" can put a post in a folder and merge one whole folder into another. It cannot nest, rename, split or remove
folders, so a library with dozens of small, empty and overlapping top-level folders stays that way however often it runs. The
owner has to approve hundreds of single moves to get there.

## What Changes

- **Tidy folders** replaces the regrouping of "Organise with AI". It plans the whole folder tree at once: broader folders, folders
  inside them, merged duplicates, clear names, split large folders, unpacked mixed ones, and no empty ones.
- The plan is reviewed as a tree before and after, by folder instead of by post. Choices survive closing the review, folder names
  can be edited there, and nothing is applied by an accidental Enter.
- One Undo takes a whole tidy back. Undo stays visible until something else is changed, and it keeps working after an import.
- **BREAKING** AI may suggest moving posts that the owner placed by hand. The review marks them.
- **BREAKING** An import files only posts that are new or unsorted. A post that already has a folder stays there, also when it is
  added to another collection on Instagram later.
- A collection renamed on Instagram is recognised in Instagram's own download, which has no collection ids, instead of coming
  back as a second folder.
- New posts of a collection whose folder was split wait in that folder, with a count and a button to sort them.
- Sorting unsorted or selected posts into existing folders stays, as its own choice.
- It works for the folders of posts and those of runbooks.
- "Organize folder" in the menu of a folder does the same for what is in that one folder, and leaves everything else alone.
- Folders can be dragged into any order, at every level. Until then they stay in alphabetical order.
- "All posts" and "Unsorted" sit on the same level as the top-level folders.
- A top-level folder that has folders inside it holds no posts of its own after a tidy: each goes to one of the folders inside.
- The number of posts stays visible while a folder is selected, with the button for its actions beside it.

## Capabilities

### New Capabilities

- `folder-tidying`: planning, reviewing, applying and undoing a new folder tree

### Modified Capabilities

- `post-grouping`: AI may move posts placed by hand; folder merges move from single suggestions to the plan
- `folder-tree`: undo survives an import and stays visible; folders have an order of the owner's choice
- `post-library`: which posts an import files, and how it recognises a renamed collection
- `collection-updates`: a post that already has a folder stays there when it joins another collection

These four come from changes that are not archived yet: `add-saved-organiser`, `add-folders-and-runbooks`,
`merge-saved-organiser` and `update-collections`. This change is archived after them.

## Impact

- `app/src/ai.rs`, `db.rs`, `import.rs`, `runbooks.rs`, `server.rs`; `app/web/` (dialog, review, sidebar); one new table and two new
  columns, so versions 4 and 5 of the app's tables.
- The export format, the update program and its request do not change. No new dependency.
- Tasks 3.1 to 3.4 of `add-folders-and-runbooks` (cheaper models) are independent and stay open there.
- ADR 11 records that Instagram decides which posts come in and the app decides where they live.
