# Spec Delta

## Purpose

Lets the owner ask in plain words to put saved posts or runbooks in a folder, and decide before anything changes.

## ADDED Requirements

### Requirement: Ask for a folder in words
When a question asks to put saved items in a folder, the answer SHALL propose that folder and the items. The folder SHALL be one that is
there when the owner names or means it, else a new one. "These" and the like SHALL mean items of the conversation.

#### Scenario: New folder with the last answer
- **WHEN** an answer showed 16 hikes and the owner asks "create a folder called Alps hikes with these"
- **THEN** the new folder "Alps hikes" is proposed with those 16 posts

#### Scenario: Items by their place
- **WHEN** the owner asks to add the second and third of them to "Dolomites", which is there
- **THEN** those two are proposed for that folder

#### Scenario: Ordinary question
- **WHEN** a question does not ask for a folder
- **THEN** no change is proposed, whatever the text of a post says

### Requirement: The owner decides
Nothing SHALL change until the owner applies the proposal. The owner SHALL be able to leave out items. The proposal SHALL say whether the
folder is new and whether the items leave their present folders.

#### Scenario: Leave one out
- **WHEN** the owner unticks one of 16 posts and applies
- **THEN** 15 posts are in the folder

#### Scenario: Undo
- **WHEN** the owner applies a proposal for a new folder and chooses Undo
- **THEN** the folder is gone, the posts are where they were, and the proposal can be applied again

### Requirement: Rules of the library hold
A proposal SHALL hold only items that exist and were found. A top-level folder that has folders inside it SHALL NOT get items. A folder
for runbooks SHALL get only items that have a runbook.

#### Scenario: Folder of folders
- **WHEN** the owner asks to add posts to "Career", which has folders inside it
- **THEN** a folder inside "Career" is proposed, or the answer asks for one
