# Spec Delta

## Purpose

Defines how reel-notes finds saved Instagram reels and fetches only the ones it has not processed, without risking the user's account or session data.

## ADDED Requirements

### Requirement: Incremental download of saved reels
The system SHALL list the user's saved reels (all, or one named collection) and download media only for reels not already recorded as processed.

#### Scenario: New reels only
- **WHEN** a sync runs and 3 of 100 saved reels are new
- **THEN** exactly those 3 are downloaded and processed

#### Scenario: Nothing new
- **WHEN** a sync runs and every saved reel is already processed
- **THEN** nothing is downloaded and the run reports 0 new reels

#### Scenario: Interrupted run resumes
- **WHEN** a run stops partway and is started again
- **THEN** reels completed before the stop are not downloaded again

### Requirement: Read-only Instagram access
The system SHALL perform no write action on Instagram, including posting, liking, following and messaging.

#### Scenario: Only read tools are used
- **WHEN** a sync runs
- **THEN** only list and download operations are invoked against Instagram

### Requirement: Request pacing
The system SHALL keep Instagram requests within 150 per hour and 800 per day, and SHALL NOT offer a way to raise these limits.

#### Scenario: Budget exhausted
- **WHEN** the hourly budget is used up mid-sync
- **THEN** the sync stops, reports how many reels remain, and resumes on a later run

### Requirement: Session isolation
The system SHALL keep the Instagram session out of the knowledge base, version control and anything readable by Claude, and SHALL run the Instagram connector over stdio only.

#### Scenario: Session folder permissions
- **WHEN** setup completes
- **THEN** the session folder is accessible only to the user (mode 700)

#### Scenario: No session data in the KB
- **WHEN** the knowledge base or repo is inspected
- **THEN** it contains no cookies, tokens or session files

### Requirement: Pinned connector
The system SHALL use `instagram-mcp` only at the audited commit with `mcp` at 1.30.0 or newer but below 2.0 (2.x renames APIs the connector uses), and SHALL NOT sync until that connector's own tests pass after the bump.

#### Scenario: Connector not pinned
- **WHEN** the installed connector commit differs from the audited one
- **THEN** sync refuses to run and says which commit is expected

### Requirement: Login-free export route
The system SHALL support reels listed in an Instagram data export, downloading public reels without any login, cookie or session, paced with a randomized pause between downloads, stopping when Instagram rate-limits, and resuming without repeating finished reels.

#### Scenario: No session used
- **WHEN** reels are fetched from an export
- **THEN** no cookies or browser session are read or sent

#### Scenario: Stages overlap
- **WHEN** a batch is fetched
- **THEN** extraction of a downloaded reel runs during the pacing pause before the next download
