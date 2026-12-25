# Spec Delta

## Purpose
Keeps posts, folders and runbooks in the one SQLite file that reel-runbooks already uses, so there is a single thing to
back up and both tools see the same state.

## ADDED Requirements

### Requirement: One database file
The app SHALL store its data in the reel-runbooks database file. It SHALL NOT change the tables or the schema version that
reel-runbooks owns, and reel-runbooks commands SHALL keep working on the file.

#### Scenario: Both tools in use
- **WHEN** the app is running and the owner runs a reel-runbooks command
- **THEN** both finish, and neither reports a damaged, locked or too new database

### Requirement: One-time move
On first start the app SHALL copy an existing `library.db` into the shared file in one transaction, after backing up the
shared file. The old file SHALL be kept. A failed move SHALL leave both files as they were.

#### Scenario: First start after the update
- **WHEN** the shared database has no app data and `library.db` exists
- **THEN** every post, folder, placement, comment and saved answer is present with the same counts as before

#### Scenario: Move interrupted
- **WHEN** the move fails half way
- **THEN** the shared file holds no partial app data, and the next start tries again

#### Scenario: Second start
- **WHEN** the move has already happened
- **THEN** `library.db` is not read again
