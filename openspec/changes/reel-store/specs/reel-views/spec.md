# Spec Delta

## Purpose

Defines the regenerable cache built from the database: the markdown notes Claude and people read, the index pages, the browsable site and full-text search. Every view can be deleted and rebuilt.

## ADDED Requirements

### Requirement: Views come only from the database
The system SHALL build every view from the database alone and SHALL NOT read a view to learn state. Deleting a view and rebuilding it SHALL give the same content.

#### Scenario: Rebuild equals original
- **WHEN** the notes, index and site folders are deleted and `build` is run
- **THEN** the rebuilt files have the same content as before

#### Scenario: Edits to a view are not state
- **WHEN** a generated note file is edited by hand and `build` is run
- **THEN** the file is overwritten with the database's content

### Requirement: Markdown notes
The system SHALL write one markdown note per `noted` reel at `<kb>/notes/<shortcode>-<slug>.md` with the same front matter and runbook layout as before, and SHALL write each reel's transcript to `<kb>/transcripts/<shortcode>.txt`.

#### Scenario: Note shape is unchanged
- **WHEN** a note is rebuilt for a reel noted before this change
- **THEN** its front matter keys, overview and runbook tabs equal the original note

#### Scenario: Only noted reels get notes
- **WHEN** a reel is `saved`, `extracted`, `skipped` or `unavailable`
- **THEN** no note file is written for it

### Requirement: Index pages
The system SHALL build `INDEX.md`, `by-tool/` and `by-topic/` from the database, listing each noted reel with its title, summary and key fields.

#### Scenario: New note appears in the index
- **WHEN** a reel becomes `noted` and `build` is run
- **THEN** it appears in `INDEX.md`, in its tool page and in each of its topic pages

### Requirement: Static site
The system SHALL build the browsable site from the database with the behavior defined by the reel-runbooks capability: search, filters by creator, area, topic, type, tag and date, newest saved first, thumbnail lightbox, tabs, copy buttons, and the reel player beside the note.

#### Scenario: Site matches the database
- **WHEN** the site is built
- **THEN** it lists exactly the `noted` reels and links each to its page

### Requirement: Full-text search
The system SHALL keep a full-text index over each note's title, summary, author, overview and runbook text, and SHALL provide a search command that returns ranked matches.

#### Scenario: Search by word
- **WHEN** the user searches for `docker`
- **THEN** each result shows the shortcode, title, a snippet around the match and the note's path

#### Scenario: Search with filters
- **WHEN** the user searches for `agent` with `--area coding --creator <name>`
- **THEN** only notes matching all criteria are returned

#### Scenario: Index stays current
- **WHEN** a note is stored or replaced
- **THEN** a search in the same session finds its new text

### Requirement: Incremental build
The system SHALL rewrite only the view files whose content changed, so rebuilding after one new note touches that note and the pages that list it.

#### Scenario: One new note
- **WHEN** one reel becomes `noted` and `build` is run
- **THEN** the other notes' files keep their modification time

### Requirement: View folders hold only views
The system SHALL fail the KB check if the view folders hold anything other than generated notes, transcripts, thumbnails, index pages, site files and logs.

#### Scenario: Stray file
- **WHEN** a video or session file is found in the KB folder
- **THEN** the check fails and names the file
