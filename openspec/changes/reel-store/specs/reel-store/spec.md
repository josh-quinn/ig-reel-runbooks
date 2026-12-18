# Spec Delta

## Purpose

Defines the single database that holds every fact about every saved reel, so that processing is incremental, de-duplicated across export files, safe under parallel writers and recoverable without any other file.

## ADDED Requirements

### Requirement: One source of truth
The system SHALL keep all reel state, extracted text and note content in one database file. No other file SHALL be read to decide what has been done, what is pending or what a note says.

#### Scenario: Losing generated files loses nothing
- **WHEN** the notes folder, transcripts folder, index pages and site are deleted
- **THEN** every reel's status and note content is still available from the database and the files can be rebuilt

#### Scenario: Old state files are ignored
- **WHEN** a `processed.json` or work `manifest.json` exists beside the database
- **THEN** neither is read, and `status` reports only what the database holds

### Requirement: One row per reel
The system SHALL identify each reel by its Instagram shortcode and hold at most one record per shortcode, no matter how many export files list it.

#### Scenario: Same reel in two exports
- **WHEN** two different export files both list reel `ABC123`
- **THEN** the database holds one record for `ABC123` and the reel is downloaded and noted once

#### Scenario: Reel already noted
- **WHEN** an export lists a reel whose status is `noted`
- **THEN** the import leaves its status, transcript and note unchanged

### Requirement: Reel status
The system SHALL record exactly one status per reel: `saved`, `downloaded`, `extracted`, `noted`, `skipped` or `unavailable`. A reel SHALL move forward through `saved`, `downloaded`, `extracted`, `noted`. A reel with no readable speech or text SHALL be `skipped`. A reel that Instagram withholds without a login SHALL be `unavailable`.

#### Scenario: Normal progress
- **WHEN** a reel is downloaded, then extracted, then its note is accepted
- **THEN** its status changes from `saved` to `downloaded` to `extracted` to `noted`, and each change is recorded with a time

#### Scenario: Restricted reel is not retried
- **WHEN** a download fails because the reel is not available to everyone
- **THEN** the reel becomes `unavailable` and later runs do not try it again unless the user asks to retry unavailable reels

#### Scenario: Transient failure is retried
- **WHEN** a download fails for a reason other than restriction, such as a rate limit or a network error
- **THEN** the reel keeps its status and a later run tries it again

### Requirement: Import from an export
The system SHALL read an Instagram data export and record each listed reel as `saved` with its URL, author, caption and saved date, without downloading anything. Posts that are not reels SHALL be ignored.

#### Scenario: Import is repeatable
- **WHEN** the same export is imported twice
- **THEN** the second import adds no records and changes no status

#### Scenario: New reels from a newer export
- **WHEN** a newer export lists 10 reels the database does not hold
- **THEN** 10 `saved` records are added and the existing records are unchanged

### Requirement: Next reels to fetch
The system SHALL choose the reels to download from the database alone: `saved` reels, newest saved date first, up to the requested count. The export file SHALL NOT be needed at fetch time.

#### Scenario: Fetch without the export
- **WHEN** `fetch` is run with a count of 25 after an import
- **THEN** it takes the 25 newest `saved` reels and does not read the export file

### Requirement: Safe writes
The system SHALL commit each reel's change in one transaction, so that a crash leaves every reel in its last committed status and never holds a partly written note.

#### Scenario: Crash during note writing
- **WHEN** the process stops while a note is being stored
- **THEN** on restart the reel is still `extracted` and no partial note exists

### Requirement: Parallel writers
The system SHALL accept note bodies from several writers at once without losing or corrupting any reel's record.

#### Scenario: Six writers
- **WHEN** six writers each store notes for different reels at the same time
- **THEN** every note is stored and no reel is stored twice

### Requirement: Migration from the file layout
The system SHALL provide a one-time migration that reads an existing ledger, work manifest, bundles, notes and transcripts and writes them into the database. The migration SHALL NOT change or delete the old files, SHALL be safe to run again, and SHALL report counts per status.

#### Scenario: Existing library
- **WHEN** migration runs on a library with 250 noted and 4 skipped reels
- **THEN** the database reports 250 `noted` and 4 `skipped`, and each noted reel's note text equals the old note's text

#### Scenario: Migration run twice
- **WHEN** migration is run a second time
- **THEN** no record changes and the report says nothing was added

#### Scenario: Ledger missing
- **WHEN** `processed.json` is absent but notes exist
- **THEN** the reels are recorded as `noted` from the notes' own source URLs

### Requirement: Backup before change
The system SHALL copy the database file to a dated backup before a migration or a schema upgrade, and SHALL tell the user where the copy is.

#### Scenario: Schema upgrade
- **WHEN** a newer version of the tool opens an older database
- **THEN** a backup is written first and the database is then upgraded

### Requirement: Schema version
The system SHALL store a schema version in the database and SHALL refuse to open a database written by a newer version, saying which version is needed.

#### Scenario: Database from the future
- **WHEN** the database's schema version is higher than the tool supports
- **THEN** the command exits with an error naming both versions and changes nothing

### Requirement: Database location
The system SHALL read the database path from the `db_path` config key, defaulting to `reel-notes.db` inside the KB folder, and SHALL create the database on first use. The `TOOLS_CONFIG` override SHALL apply, so tests never touch the real database.

#### Scenario: Default location
- **WHEN** no `db_path` is set
- **THEN** the database is created at `<kb_path>/reel-notes.db`

#### Scenario: Tests are isolated
- **WHEN** the test suite runs
- **THEN** no real config file or real database is read or written

### Requirement: Status report
The system SHALL report the number of reels in each status from the database.

#### Scenario: Status after a run
- **WHEN** `status` is run
- **THEN** it prints a count for each of `saved`, `downloaded`, `extracted`, `noted`, `skipped` and `unavailable`

### Requirement: The database is private
The system SHALL keep the database out of version control by default and SHALL NOT include it in any generated site or view.

#### Scenario: Repository ignores the database
- **WHEN** a database file exists inside the project folder
- **THEN** git ignores it and the KB scan allows it
