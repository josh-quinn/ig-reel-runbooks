# 7. Keep the app's data in the reel-runbooks database

Status: accepted, 2026-12-24

## Decision

The app opens the SQLite file that reel-runbooks uses and keeps its own tables in it. Each tool writes only its own tables.
The app records its table version in `app_schema` and never sets `user_version`, which belongs to reel-runbooks.

The app's former `library.db` is copied over once, in one transaction, after a backup of the shared file. It is then kept and
never read again. Without reel-runbooks the app uses `stash.db` in its data folder.

## Why

The owner wants one database for posts, folders and runbooks: one backup, and one transaction for a change that touches both.

- Two files joined with `ATTACH`: SQLite does not commit across files atomically in WAL mode.
- One tool rewritten in the other's language: the Python tool works, is tested and wraps Python speech and text recognition.

## Consequences

- Both tools can write at the same time. Each takes the write lock at the start of a change and waits for the other.
- A change to the app's tables needs a step for older versions from now on.
- Restoring a backup of the file takes both tools back to that moment.
