# Spec Delta

## Purpose
Lets the owner turn chosen saved reels into runbooks from the app, using the download, transcription and validation that
reel-runbooks already has.

## ADDED Requirements

### Requirement: Make runbooks from chosen posts
The owner SHALL be able to choose posts and make runbooks from them. The app SHALL run the reel-runbooks tool for download,
transcript, text on screen and validation, and a small model without tools for the writing. Before the run it SHALL say how
many reels it covers, about how long the downloads take and the approximate AI cost.

#### Scenario: Make three runbooks
- **WHEN** the owner selects three reels without a runbook and confirms
- **THEN** three runbooks appear in Runbooks, filed by area and topic, and the notes folder is updated

#### Scenario: Already made
- **WHEN** the selection includes a reel that has a runbook
- **THEN** that reel is not downloaded or written again

#### Scenario: Not a reel
- **WHEN** the selection includes a photo or carousel
- **THEN** the app leaves it out, says so, and offers the Runbook prompt for it

### Requirement: Progress and recovery
The app SHALL show which step each reel is in, SHALL allow stopping, and SHALL carry on from the finished steps on the next run.
One failed reel SHALL NOT stop the others, and its reason SHALL be shown.

#### Scenario: Rate limit
- **WHEN** Instagram limits downloads part way
- **THEN** the run stops, finished runbooks are kept, and the rest stay in Waiting

#### Scenario: Invalid answer
- **WHEN** a written runbook fails validation
- **THEN** the errors go back to the model once, and a second failure is shown for that reel

### Requirement: See what is not made yet
Runbooks SHALL list the reels that are waiting, unavailable or skipped, with counts, and SHALL let the owner try unavailable
ones again.

#### Scenario: Retry
- **WHEN** the owner retries an unavailable reel that Instagram now serves
- **THEN** its runbook is made

### Requirement: Missing tool
When reel-runbooks or a program it needs is missing, reading runbooks SHALL still work and making them SHALL say what to
install.

#### Scenario: No ffmpeg
- **WHEN** ffmpeg is not installed and the owner starts making a runbook
- **THEN** nothing is downloaded and the app shows the command that installs it
