# Proposal

## Why

New saves only reach the app after a full export in a terminal, which takes about 17 minutes, and an import by hand. The owner
wants one button that fetches what is new, and it should not have to compare the whole library to find it.

## What Changes

- An **Update** row in the Posts sidebar: it shows when the library was last updated, fetches new posts and new placements from
  Instagram, shows progress, and can be stopped.
- A **quick update** that reads the saved list from the newest post and stops at the first page it already knows, and reads a
  collection only when Instagram's count for it changed in a way the new posts do not explain.
- A **full check** that reads everything, for the few changes a quick update cannot see.
- A record of finished updates: quick or full, start, finish, and what was added.
- The importer stops replacing a known saved date with an estimated one. Today it does, which a partial import would make common.
- A second visual style, **bordered**, beside the present plain one, each in light and dark. Already built.

## Capabilities

### New Capabilities
- `collection-updates`: fetch new saved posts and collection changes from Instagram from inside the app.
- `appearance`: the choice between the plain and the bordered style.

### Modified Capabilities
None archived yet. The import rules in `folder-tree` and `post-library` (both in open changes) stay as they are.

## Impact

- `src/`: a new `updating.rs`, a database step to version 3, `import.rs`, `config.rs`, `server.rs`.
- `web/`: the Update row, its progress and messages.
- The owner's export program: a new `--update` mode. It is not part of this repository.
- The app starts a program that contacts Instagram with the owner's saved session. Until now only the player and reel-runbooks'
  downloads contacted Instagram, and neither uses a login. This needs an ADR.
- No new dependency.
