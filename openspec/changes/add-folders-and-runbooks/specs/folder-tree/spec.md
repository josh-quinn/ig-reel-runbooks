# Spec Delta

## Purpose
Lets the owner arrange saved posts and runbooks in folders and sub-folders, and keeps that arrangement when a newer
Instagram export is imported.

## ADDED Requirements

### Requirement: Folders inside folders
A folder SHALL be able to hold posts and other folders, to any depth. Opening a folder SHALL show its own posts and those
of its sub-folders, and its count SHALL count each post once. Two folders with the same parent SHALL NOT share a name. A
folder SHALL NOT be placed inside itself or one of its own sub-folders.

#### Scenario: Open a parent folder
- **WHEN** the owner opens a folder whose two sub-folders share one post
- **THEN** that post is shown once and counted once

#### Scenario: Move into its own sub-folder
- **WHEN** the owner drops a folder on one of its own sub-folders
- **THEN** nothing changes and the app says why

### Requirement: Combine by dropping
Dropping a folder on a folder that has no sub-folders SHALL create a new folder in the place of the one dropped on, holding
both, with its name ready to edit. Dropping a folder on a folder that already has sub-folders, or that is empty, SHALL move it
inside. Dropping a folder on the "Folders" heading SHALL move it to the top level. The target SHALL say what will happen before the drop.

#### Scenario: Combine two folders
- **WHEN** the owner drops Music on Code
- **THEN** a new folder holds Code and Music, each with its posts unchanged, and its name is selected for editing

#### Scenario: Add a third folder
- **WHEN** the owner drops Films on that new folder
- **THEN** Films becomes its third sub-folder and no other folder is created

#### Scenario: Fill an empty folder
- **WHEN** the owner drops Music on a folder with no posts and no sub-folders
- **THEN** Music moves inside it and no other folder is created

### Requirement: Rename and change icon in place
Double-clicking a folder's name SHALL edit it in place. Double-clicking its icon SHALL open a choice of icons. A chosen icon
SHALL be kept when the folder is renamed. Enter saves and Escape cancels.

#### Scenario: Change an icon
- **WHEN** the owner double-clicks a folder's icon and picks another
- **THEN** the sidebar shows it, and still does after a restart

### Requirement: Everything without a mouse
Moving, combining, renaming, changing the icon and deleting SHALL also be available from a menu on the folder that works
with the keyboard.

#### Scenario: Nest a folder by keyboard
- **WHEN** the owner opens a folder's menu and chooses a folder under "Move into"
- **THEN** the result is the same as dragging it there

### Requirement: Folder edits are safe
Every folder edit SHALL be undoable. Deleting a folder SHALL keep its posts, and SHALL move its sub-folders up one level.

#### Scenario: Undo a combine
- **WHEN** the owner combines two folders and chooses Undo
- **THEN** both are back where they were and the new folder is gone

### Requirement: Imports follow the tree
The app SHALL remember which Instagram collection feeds which folder, and SHALL keep that link when the folder is renamed,
moved, nested, given another icon or merged. An import SHALL add only placements it has not made before. It SHALL NOT create a
second folder for a linked collection, repeat a post, or undo a change the owner made.

#### Scenario: Import after reorganising
- **WHEN** the owner renamed the folder fed by the collection Food to Recipes, moved it into Making, and imports a newer
  export with two new posts in Food
- **THEN** the two posts appear in Making / Recipes and no folder named Food is created

#### Scenario: Post moved by the owner
- **WHEN** the owner moved a post out of Recipes and imports an export that still lists it in Food
- **THEN** the post stays where the owner put it

#### Scenario: Collection renamed on Instagram
- **WHEN** the export carries collection ids and a known collection has a new name
- **THEN** its posts still go to the linked folder

#### Scenario: Deleted folder
- **WHEN** the owner deleted a folder and imports again
- **THEN** the folder does not come back, and new posts from its collection are Unsorted
