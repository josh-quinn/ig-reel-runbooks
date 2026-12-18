# Spec Delta

## Purpose

Turns each saved reel into a ready-to-run runbook so the user can try the tool, idea or advice from it immediately, without digging the details out of the video.

## ADDED Requirements

### Requirement: Runbook-first notes
The system SHALL write each note as a mini runbook in ADHD-friendly style: the first action first, numbered steps of one bounded action each, a time estimate per step or tab, a way to check each step worked, and no more than five items per list. The Runbook SHALL be split into named tabs, one per repo, tool, phase or action the reel covers, and SHALL fit the reel (repos to try, building a cloud solution in phases, advice to apply in daily life).

#### Scenario: Reel with several repos
- **WHEN** a reel presents three repos
- **THEN** the Runbook has one tab per repo, each explaining the repo and how to get it running

#### Scenario: Multi-phase solution
- **WHEN** a reel walks through building an end-to-end system
- **THEN** each large phase is its own tab

#### Scenario: Non-technical advice
- **WHEN** a reel gives advice such as building resilience
- **THEN** the Runbook turns it into things to try, each with a first action and a way to tell it worked

#### Scenario: Missing detail is marked
- **WHEN** the source does not state a command, version or link
- **THEN** the runbook marks it as not shown instead of inventing it

### Requirement: Thumbnail
The system SHALL save the reel's opening frame as a thumbnail and show it beside the overview, taking about 20 percent of that row.

#### Scenario: Overview row
- **WHEN** a note page is viewed
- **THEN** the overview text and the thumbnail share one row, the thumbnail at about 20 percent of its width

### Requirement: Develop runbook prompt
Each note SHALL offer a "Develop runbook" action that produces a ready-to-paste prompt containing the goal, the note, the paths of the transcript and bundle, the caption and source URL, and instructions for building a fuller runbook from them. It SHALL need no network and no model call.

#### Scenario: Copy the prompt
- **WHEN** the user activates Develop runbook on a note page
- **THEN** the prompt is copied and contains the note text, source URL and the transcript path

### Requirement: Browsable site
The system SHALL generate a static site in the KB with a searchable index page and one page per note showing the overview and thumbnail row, the runbook tabs and the Develop runbook action.

#### Scenario: Offline
- **WHEN** the generated site is opened with no network
- **THEN** search, filters, tabs and the prompt copy all work

### Requirement: Numbered action tabs
The system SHALL name each runbook tab with one or two words, one preferred, starting with an action verb (for example Download, Install skill), and SHALL display the tabs numbered in order ("1. Download repo", "2. Install skill").

#### Scenario: Tab names
- **WHEN** a note page is viewed
- **THEN** each tab label is a number, a period, and an action of at most two words

#### Scenario: Long name rejected
- **WHEN** a note has a tab name of more than two words
- **THEN** validation fails and names the tab

### Requirement: Links and code
The system SHALL turn every URL in a note into a hyperlink, SHALL show every fenced command or code block in code font in a box with a copy control in its top right corner, and SHALL render inline code in code font. The system SHALL NOT show template or HTML comment markers in the rendered page.

#### Scenario: Bare URL
- **WHEN** a note contains a URL as plain text
- **THEN** the page shows it as a link

#### Scenario: Copy a command
- **WHEN** the user activates the copy control on a code block
- **THEN** exactly that block's text is copied

#### Scenario: No marker leakage
- **WHEN** a note file contains `<!-- /tab -->`
- **THEN** it does not appear in the rendered page
