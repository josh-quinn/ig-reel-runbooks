# Spec Delta

## Purpose

Defines how a downloaded reel becomes a text bundle (transcript plus on-screen text) using only local processing.

## ADDED Requirements

### Requirement: Local transcription
The system SHALL transcribe each reel's audio on the local machine and SHALL NOT send audio or video to any cloud service.

#### Scenario: Spoken reel
- **WHEN** a reel with speech is processed
- **THEN** a transcript is stored for it and no audio or video leaves the machine

### Requirement: On-screen text capture
The system SHALL sample frames at scene changes, capped at the configured maximum (default 12), drop near-duplicate frames, and extract text from them by OCR without calling any vision model.

#### Scenario: Commands shown on screen
- **WHEN** a reel shows a terminal command that is never spoken
- **THEN** the command text appears in that reel's bundle

#### Scenario: Frame cap
- **WHEN** a reel has more scene changes than the cap
- **THEN** no more than the cap are OCR'd

#### Scenario: OCR fallback
- **WHEN** Apple Vision OCR is unavailable
- **THEN** `tesseract` is used if installed, otherwise the run reports OCR as missing

### Requirement: Per-reel bundle
The system SHALL write one JSON bundle per reel holding shortcode, source URL, author, caption, saved date, transcript and OCR text.

#### Scenario: Bundle contents
- **WHEN** a reel finishes extraction
- **THEN** its bundle contains all listed fields, with empty values rather than missing keys

### Requirement: Reels without content
The system SHALL log and skip reels that have neither speech nor on-screen text, and SHALL NOT write a note for them.

#### Scenario: Silent, textless reel
- **WHEN** both transcript and OCR text are empty
- **THEN** the reel is logged as skipped and counted as processed so it is not retried

### Requirement: Speed reporting
The system SHALL report average processing seconds per reel, excluding download, so the 10-20 second target on the reference machine (Apple M1 Max) can be checked.

#### Scenario: Timing is reported
- **WHEN** a sync finishes
- **THEN** it reports the average seconds per reel
