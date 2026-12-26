# Spec Delta

## MODIFIED Requirements

### Requirement: Views come only from the database
The system SHALL build every view from the database alone and SHALL NOT read a view to learn state. Deleting a view and rebuilding it SHALL give the same content.

#### Scenario: Rebuild equals original
- **WHEN** the notes and index folders are deleted and `build` is run
- **THEN** the rebuilt files have the same content as before

#### Scenario: Edits to a view are not state
- **WHEN** a generated note file is edited by hand and `build` is run
- **THEN** the file is overwritten with the database's content

### Requirement: View folders hold only views
The system SHALL fail the KB check if the view folders hold anything other than generated notes, transcripts, thumbnails, index pages and logs. For a site left by an older version it SHALL say that the folder can be deleted.

#### Scenario: Stray file
- **WHEN** a video or session file is found in the KB folder
- **THEN** the check fails and names the file

#### Scenario: Site of an older version
- **WHEN** the KB folder still holds the generated site
- **THEN** the check fails once for the folder, not for each page, and says that it can be deleted

## REMOVED Requirements

### Requirement: Static site
**Reason**: The app shows, filters and searches the same runbooks and can also file and make them.
**Migration**: Run `reel-runbooks app`. Delete `<kb>/site/`; everything in it was generated from the database.
