# Spec Delta

## Purpose

Defines where reel-notes keeps its settings so the user finds and edits them in one place, and tests never touch real settings.

## ADDED Requirements

### Requirement: Config location and defaults
The system SHALL read settings from `~/.config/jq-tools/reel-notes/config.yaml`, SHALL create it with defaults on first run, and SHALL NOT overwrite a file the user has edited.

#### Scenario: First run
- **WHEN** the tool runs and no config exists
- **THEN** the file is created with defaults for KB path, whisper model, frame cap, keep-media flag and connector path

#### Scenario: Edited config preserved
- **WHEN** the tool runs and the config has user edits
- **THEN** the file is unchanged afterwards

### Requirement: Root override for tests
The system SHALL use the `TOOLS_CONFIG` environment variable as the config root when set.

#### Scenario: Test isolation
- **WHEN** `TOOLS_CONFIG` points to a temp folder
- **THEN** no file under the real `~/.config/jq-tools/` is read or written

### Requirement: User data is a setting, not config
The system SHALL treat the KB location as a configurable setting and keep produced notes outside the config folder.

#### Scenario: Custom KB path
- **WHEN** the KB path setting is changed
- **THEN** notes and index are written there
