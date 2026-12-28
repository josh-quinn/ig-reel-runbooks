# Spec Delta

## ADDED Requirements

### Requirement: Undo is easy to find
The sidebar SHALL offer Undo with the name of the change it takes back for as long as there is one, besides the short message after a
change and the keyboard shortcut.

#### Scenario: A minute later
- **WHEN** the message about a change is gone
- **THEN** Undo is still in the sidebar and names that change

### Requirement: Undo survives an import
An import SHALL NOT remove the steps that can be undone. Undoing a change made before an import SHALL keep the imported posts, in the
folders that their collections fed before that change.

#### Scenario: Undo a tidy after an update
- **WHEN** a tidy merged Food into Cooking, an update then added a post to the collection Food, and the owner chooses Undo
- **THEN** the folder Food is back with its former posts and the new one

#### Scenario: New collection since the change
- **WHEN** an import made a folder for a new collection and the owner then undoes an older change
- **THEN** that folder and its posts are still there

## MODIFIED Requirements

### Requirement: Imports follow the tree
The app SHALL remember which Instagram collection feeds which folder, and SHALL keep that link when the folder is renamed,
moved, nested, given another icon, merged, split or removed by a tidy. An import SHALL add only placements it has not made before. It
SHALL NOT create a second folder for a linked collection, repeat a post, or undo a change the owner made.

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

#### Scenario: Empty folder removed by a tidy
- **WHEN** a tidy removes an empty folder that a collection feeds
- **THEN** the collection feeds the folder that the plan named as its new home

#### Scenario: Folder split by a tidy
- **WHEN** a tidy split the folder fed by the collection Code, and an import brings three new posts of Code
- **THEN** the three wait in the split folder, and the sidebar offers to sort 3 new posts without sending anything by itself
