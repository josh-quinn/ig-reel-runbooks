# Spec Delta

## Purpose

Lets the owner ask in plain words for changes to folders and to what is in them, and decide before anything changes.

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

### Requirement: Ask for changes to folders in words
When a question asks to make, rename, move, merge, split or delete folders, or to take items out, the answer SHALL propose these changes, as
many as the wish needs. Items that are sorted out of one folder SHALL keep their places outside that folder. Deleting a folder SHALL NOT
delete an item.

#### Scenario: Merge what belongs together
- **WHEN** the owner asks to merge the folders that are about the same thing
- **THEN** each merge is proposed with its two folders, and the owner can untick any of them

#### Scenario: Split a folder
- **WHEN** the owner asks to sort "Food" by type of meal, and one of its posts is also in "Travel"
- **THEN** folders inside "Food" are proposed with their posts, and applying them leaves that post in "Travel"

#### Scenario: Changes that build on each other
- **WHEN** a proposal renames a folder and then moves another one into it
- **THEN** applying it does both, and Undo takes back both

#### Scenario: One change cannot be done
- **WHEN** one of the changes to apply is not possible
- **THEN** none of them is made, and the reason is shown

### Requirement: Offer a plan
When the owner asks to tidy or reorganize all folders or one, and leaves open what is to be done, the answer SHALL offer to make a plan with
the owner's wish. It SHALL say how many requests that takes at most. Nothing SHALL start before the owner agrees.

#### Scenario: Tidy one folder
- **WHEN** the owner asks "tidy up Food" and presses the button of the offer
- **THEN** a plan for "Food" is made, and it is reviewed and applied like one from "Tidy folders"

### Requirement: Read everything that was found
An answer SHALL be written from every item that the search found. When they do not fit in one request, Claude SHALL first go through all of
them in parts. The page SHALL show how many there are.

#### Scenario: Many matches
- **WHEN** 249 items fit the search for hikes
- **THEN** Claude reads all 249 of them

#### Scenario: The whole library
- **WHEN** a question needs every one of 1,800 items
- **THEN** all are read in parts, and the answer is written from those that can belong to it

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
