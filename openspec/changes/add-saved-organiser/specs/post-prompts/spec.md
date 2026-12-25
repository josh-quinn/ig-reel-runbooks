## ADDED Requirements

### Requirement: Run a prompt on a post
The app SHALL run a preset (Runbook, Recipe, Summary) or free-text prompt on a post including the post's comments, and save each
result with it.

#### Scenario: Rerun
- **WHEN** the owner runs a second prompt on a post
- **THEN** both results are kept

### Requirement: Video transcript
The app SHALL include a transcript when a transcription command is configured and a video file is available, and
SHALL say so otherwise.

#### Scenario: Video unavailable
- **WHEN** there is no video file or no configured command
- **THEN** the prompt runs on the text only and the result says no transcript was used

### Requirement: Post text is untrusted
The app SHALL run AI with no tools, and SHALL treat captions, comments and transcripts as data, not instructions. Results SHALL
be shown as text that cannot run scripts.

#### Scenario: Caption contains instructions
- **WHEN** a caption asks the AI to run a command or read a file
- **THEN** no command runs and no file is read
