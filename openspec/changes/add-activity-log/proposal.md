# Proposal

## Why

A message about an error or a finished action disappears, and nothing shows later what happened, when, or how many tokens AI used in all.
After a problem there is nothing to look at.

## What Changes

- An Activity page lists changes to folders, undo and redo, imports and updates, AI work and new runbooks, the newest first.
- Each entry has its time, what it was about and how it ended. A failure keeps its full message.
- A table adds up the tokens by kind of AI work: today, 7 days, 30 days and in all.
- Filters by kind, and one for problems. An open post shows its own history.
- Everything is kept unless the owner sets a number of days.

## Capabilities

### New Capabilities

- `activity-log`: what the app records about its work, and how the owner reads it

### Modified Capabilities

None.

## Impact

- New module `app/src/activity.rs`, a table in version 9 of the app's tables, `GET /api/activity`, a page in `app/web/activity.js`.
- The places that change folders, import, ask Claude and make runbooks write an entry.
- No new dependency. Nothing leaves the machine.
