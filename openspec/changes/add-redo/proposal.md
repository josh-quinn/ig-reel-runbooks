# Proposal

## Why

Undo takes back a change to the folders, but an undo by mistake cannot be taken back. After several undos the work has to be
done again.

## What Changes

- A **Redo** button beside Undo that names the change it brings back.
- Redo works for as many steps as were undone, until the owner makes another change.
- Shift-Command-Z does the same as the button.
- Redo keeps working after an import and after a restart, as Undo does.
- A redone tidy or AI suggestion counts as applied again, and is not offered a second time.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `folder-tree`: redo beside undo, and what ends it

## Impact

- `app/src/db.rs`: the table of undo steps also holds redo steps, in a new version of the app's tables.
- `app/src/server.rs`, the sidebar in `app/web/`, and the stand-in server of the demo.
