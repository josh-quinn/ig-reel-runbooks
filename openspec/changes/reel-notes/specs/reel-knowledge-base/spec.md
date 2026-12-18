# Spec Delta

## Purpose

Defines the notes, index and cleanup that make processed reels searchable by Claude as plain files.

## ADDED Requirements

### Requirement: One note per reel
The system SHALL write one markdown note per processed reel at `<kb>/notes/<shortcode>-<slug>.md`, with front matter (source URL, author, saved date, area, topics, type, tags, repo links, thumbnail path, summary) followed by an Overview and a Runbook as defined by the reel-runbooks capability.

#### Scenario: Note shape
- **WHEN** a reel about a CLI tool is processed
- **THEN** its note has every front matter key and a Runbook with at least one tab

#### Scenario: Re-running does not duplicate
- **WHEN** a sync is run twice with no new saves
- **THEN** the second run creates no new notes

### Requirement: Categorisation
The system SHALL classify every note by exactly one area (a broad field such as coding), one or more topics (such as repos, design, performance, agentic-sdlc), exactly one type (such as guide or information) and free tags (such as ui, golang, databases). Area and type SHALL come from a user-editable vocabulary in the config folder; topics and tags SHALL reuse existing values before inventing new ones.

#### Scenario: Vocabulary enforced
- **WHEN** a note names an area or type outside the vocabulary
- **THEN** validation fails and says which values are allowed

#### Scenario: Reuse existing topics
- **WHEN** a note is written and a matching topic already exists in the KB
- **THEN** the existing spelling is used

### Requirement: Searchable by category and date
The system SHALL let the user search and filter notes by text, area, topic, type, tag and saved-date range, in a static page that needs no network, and SHALL list the same fields in `INDEX.md` so Claude can search them as plain files.

#### Scenario: Filter combination
- **WHEN** the user filters area=coding, topic=repos and saved after 2026-12-01
- **THEN** only notes matching all three are shown

### Requirement: Cheap note generation
The system SHALL generate each note with a small model inside the Claude Code session, using no API key. It SHALL fill every front matter field that can be derived from the data (source URL, author, saved date, thumbnail, transcript link, repo links found in the caption or on-screen text) in code, so the model writes only the overview, runbook tabs, tool, summary, area, topics, type and tags. It SHALL give each writer small brief files that the harness does not truncate, and MAY give one writer up to five reels.

#### Scenario: Derived fields are not model-written
- **WHEN** a note is assembled from a writer's body
- **THEN** source URL, author, saved date, thumbnail, transcript link and repo links come from the bundle, not from the writer

#### Scenario: Brief fits the read limit
- **WHEN** a brief is generated for a reel
- **THEN** every brief file is within the measured size a subagent can read without truncation

#### Scenario: One call per reel
- **WHEN** 10 reels are processed
- **THEN** each reel gets exactly one note-writing pass

### Requirement: Media cleanup and transcript cache
The system SHALL delete a reel's media after processing unless keep-media is configured, and SHALL keep its transcript so notes can be regenerated without re-downloading.

#### Scenario: Default cleanup
- **WHEN** a reel's note is written with keep-media off
- **THEN** its video, audio and frames are deleted and its transcript remains

#### Scenario: Template change
- **WHEN** the note template changes and notes are regenerated
- **THEN** they are built from cached transcripts with no download

### Requirement: Queryable index
The system SHALL regenerate `INDEX.md` and `by-tool/` links after each sync, listing every note with its tool name, tags and one-line summary.

#### Scenario: Find by tool
- **WHEN** Claude is asked about a tool covered by a reel
- **THEN** the tool appears in `INDEX.md` and under `by-tool/` linking to the note

### Requirement: KB stays free of secrets
The system SHALL NOT write session data, credentials or video or audio media into the knowledge base. One thumbnail image per reel is allowed.

#### Scenario: KB scan
- **WHEN** the KB folder is scanned after a sync
- **THEN** it holds only notes, transcripts, thumbnails, index files, the generated site and logs
