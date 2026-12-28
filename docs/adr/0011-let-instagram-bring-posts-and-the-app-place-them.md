# 0011. Let Instagram bring posts and the app place them

- **Status**: Accepted
- **Date**: 2026-12-28
- **Spec**: [openspec/changes/tidy-folders](../../openspec/changes/tidy-folders)

## Context

An import filed a post again whenever it saw it in a collection for the first time. After folders are merged, split or renamed in the
app, they no longer match the collections on Instagram, so each import brought back some of the old order: a filed post got a second
folder, and a collection renamed on Instagram came back as a new folder with all its posts. Instagram's own export names collections
without an id, so a new name alone looks like a new collection.

## Decision

We will let Instagram decide which posts come in, and the app decide where they live. An import files a post only if it had no folder
when the import began. A new collection makes a folder only when a post goes into it.

A collection with an unknown name and no id is a known one renamed if the source no longer lists the known one, and it holds more than
half of the posts recorded for it, and these are more than half of the posts it had before this import. If two match equally well, it
is new.

## Consequences

- Folders can be rearranged freely, and imports from the update program and from Instagram's export give the same result.
- Adding a post that already has a folder to another collection on Instagram no longer files it there.
- `imported` still records every entry of a collection, so the request of [ADR 9](0009-updates-through-a-program.md) is unchanged.

## Alternatives considered

- **File it a second time**: brings the old order back, one import after another.
- **Ask at each import**: a question for every collection that no longer matches, which after a tidy is most of them.
- **Match renamed collections by similar names**: a new name can be anything, while the posts stay the same.
