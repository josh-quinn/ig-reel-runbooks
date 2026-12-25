# Spec Delta

## Purpose
Shows every runbook made by reel-runbooks inside the app, filed in folders like posts, and replaces its static site for
browsing and reading.

## ADDED Requirements

### Requirement: Runbooks section
The sidebar SHALL switch between Posts and Runbooks. Runbooks SHALL have their own folder tree with every ability of the
post folders, and SHALL show All runbooks and Unsorted. Filing a runbook SHALL NOT change the folders of its post.

#### Scenario: Move a runbook
- **WHEN** the owner drags a runbook to another runbook folder
- **THEN** it moves there and its post stays in its post folders

### Requirement: Filed from the start
The first time, existing runbooks SHALL be filed by their area, with their first topic as the sub-folder, without using AI.
Later runbooks SHALL follow the same links, including after the owner renames or moves those folders.

#### Scenario: First opening
- **WHEN** the owner first opens Runbooks with 250 runbooks in the database
- **THEN** all 250 are listed and each is in an area folder

#### Scenario: New runbook after a rename
- **WHEN** the owner renamed the folder for a topic and a new runbook has that topic
- **THEN** it is filed in the renamed folder

### Requirement: Search and filter
The owner SHALL be able to search the title, summary, overview, steps and creator, best match first, and to filter by type,
tag and saved date within the open folder.

#### Scenario: Search a command
- **WHEN** the owner searches a word that appears only in a runbook's steps
- **THEN** that runbook is found

### Requirement: Read a runbook
A runbook SHALL open in the side panel and in a full view with its overview, one numbered tab per action, copy buttons on code,
the transcript, the text on screen, the caption, and links to its post here and on Instagram. The full view SHALL show the post
beside the runbook, with its picture, caption, hashtags and comments. Its text SHALL be shown as text
that cannot run scripts.

#### Scenario: Copy a command
- **WHEN** the owner presses Copy on a code block
- **THEN** exactly that code is on the clipboard

#### Scenario: Post beside the runbook
- **WHEN** the owner opens a runbook in the full view
- **THEN** its post's picture, caption and comments are shown on the right

#### Scenario: From a post
- **WHEN** the owner opens a post that has a runbook
- **THEN** the panel offers to open it

### Requirement: Play the post
Pressing play on the picture of an open post SHALL load Instagram's own player in its place, both in the post panel and beside a
runbook, so that videos play and carousels can be swiped. The app SHALL load nothing from Instagram before that. Closing the
player SHALL bring the picture back.

#### Scenario: Video
- **WHEN** the owner presses play on the picture of a video
- **THEN** the video plays in the panel, without leaving the app

#### Scenario: Carousel
- **WHEN** the owner presses play on the picture of a carousel
- **THEN** its pictures can be swiped or stepped through in the panel

#### Scenario: Not available
- **WHEN** Instagram will not show the post, or there is no connection
- **THEN** the owner can go back to the picture, and the link to the post on Instagram stays

#### Scenario: Browsing sends nothing
- **WHEN** the owner opens posts without pressing play
- **THEN** no request goes to Instagram

### Requirement: Develop a runbook
The owner SHALL be able to copy the develop prompt that reel-runbooks makes, or run it with AI. The fuller version SHALL be saved
beside the original, which SHALL NOT change.

#### Scenario: Develop with AI
- **WHEN** the owner chooses Develop with AI
- **THEN** the fuller version is saved and both can be read
