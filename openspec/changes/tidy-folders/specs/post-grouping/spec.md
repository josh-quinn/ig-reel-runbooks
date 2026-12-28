# Spec Delta

## MODIFIED Requirements

### Requirement: AI proposes, owner applies
The app SHALL let the owner ask AI to file unsorted or selected posts into existing folders, and to plan a new folder tree (see
`folder-tidying`), and SHALL show the proposals for review. No proposal SHALL take effect until applied, and an applied batch SHALL be
undoable.

#### Scenario: Partial apply
- **WHEN** the owner unticks one proposal and applies the rest
- **THEN** only the ticked changes happen

#### Scenario: Many posts for few folders
- **WHEN** AI suggests a folder for 80 unsorted posts
- **THEN** the review groups them by folder, and a whole group can be unticked at once

#### Scenario: Top-level folder with folders inside
- **WHEN** AI files posts and the top-level folder Food has folders inside it
- **THEN** it suggests those folders and never Food itself, and a new post in Food for which it suggests nothing goes on waiting to be sorted

### Requirement: Do not pay twice
A run that files posts SHALL skip posts with a suggestion waiting, and posts that AI already checked and left where they are, unless the
owner asks to check those again. Results SHALL be stored after every batch, so a stopped run resumes with the posts that are left.

#### Scenario: Run again
- **WHEN** the owner runs the same scope twice with no new posts
- **THEN** the second run sends nothing and says so

#### Scenario: Stopped run
- **WHEN** the owner stops a run after two of five batches and starts it again
- **THEN** only the posts of the other three batches are sent

## REMOVED Requirements

### Requirement: Manual placements win
**Reason**: One post placed by hand kept its whole folder from being merged, so the folders the owner uses most could not be tidied.
**Migration**: None. The review marks these posts, and the owner can untick them.
