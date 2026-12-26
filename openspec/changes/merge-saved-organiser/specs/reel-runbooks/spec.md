# Spec Delta

## MODIFIED Requirements

### Requirement: Thumbnail
The system SHALL save the reel's opening frame as a thumbnail with the note.

#### Scenario: Thumbnail file
- **WHEN** the notes are built
- **THEN** each note that has a thumbnail names a picture file that exists

### Requirement: Develop runbook prompt
The system SHALL produce, for any note, a ready-to-paste prompt containing the goal, the note, the paths of the transcript and bundle, the caption and source URL, and instructions for building a fuller runbook from them. It SHALL need no network and no model call.

#### Scenario: Copy the prompt
- **WHEN** the user asks for the prompt of a note, on the command line or in the app
- **THEN** it contains the note text, source URL and the transcript path

### Requirement: Numbered action tabs
The system SHALL name each runbook tab with one or two words, one preferred, starting with an action verb (for example Download, Install skill). The app SHALL display the tabs numbered in order ("1. Download repo", "2. Install skill").

#### Scenario: Tab names
- **WHEN** a runbook is opened in the app
- **THEN** each tab label is a number, a period, and an action of at most two words

#### Scenario: Long name rejected
- **WHEN** a note has a tab name of more than two words
- **THEN** validation fails and names the tab

### Requirement: Links and code
The app SHALL turn every URL in a runbook into a hyperlink, SHALL show every fenced command or code block in code font in a box with a copy control, and SHALL render inline code in code font. It SHALL NOT show template or HTML comment markers.

#### Scenario: Bare URL
- **WHEN** a runbook contains a URL as plain text
- **THEN** the app shows it as a link

#### Scenario: Copy a command
- **WHEN** the user activates the copy control on a code block
- **THEN** exactly that block's text is copied

#### Scenario: No marker leakage
- **WHEN** a runbook contains `<!-- /tab -->`
- **THEN** it does not appear in the app

## REMOVED Requirements

### Requirement: Browsable site
**Reason**: The app replaces the generated site.
**Migration**: Run `reel-runbooks app`.
