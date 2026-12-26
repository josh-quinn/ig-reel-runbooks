# 9. Update from Instagram through a program that the owner configures

Status: accepted, 2026-12-25

## Decision

The app does not talk to Instagram. "Update" runs the program in `update_command` as

```
<update_command> --update <request.json> --out <folder>
```

The request says what the library has: `full`, `known` (shortcodes), `since` (new saves are dated after it), `counts` (Instagram's
count per collection id at the last update) and `placed` (posts per collection name, for when there is no count yet).

The program writes an export folder, like the one that `import` reads, holding only what is new:

- `collections.json` lists every collection with its `ids`, its `counts` by id, and a file, which holds `[]` when nothing is new.
- `progress.json` holds `{"step", "new"}`, replaced in one move, so that the app never reads half of it.
- Exit code 0 is complete, 3 means log in again, and 4 rate limited. For any other code the app shows the last line of stderr.
- It never waits for input. `<update_command> --login` renews the login in a terminal.

The app imports the folder and records the update in one transaction, and only after exit code 0.

## Why

- Reading saved posts needs the owner's session. A program outside the app keeps it out of the app, its log and its database.
- The importer already reads this folder, never removes anything and recognises renamed folders. Updates get that for free.
- Any source that can write the folder can take Instagram's place.
- Instagram gives no saved time, so "everything since the last import" cannot be asked for. The saved list is newest first
  instead: the first page on which every post is known ends it.
- Counts are compared with the last recorded ones, not with the library, because Instagram also counts posts that were removed.

## Consequences

- Without a program, Update explains the setting. Everything else works.
- Table `collection_counts` stands apart from `folders`, so that undoing a folder change cannot bring back an old count.
- A quick update misses a swap that leaves a collection's count as it was. A full check finds it.
- An update that ends early leaves no trace, and the next one starts again from the newest post.
