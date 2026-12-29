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

### Requirement: Folders in any order
The owner SHALL be able to drag a folder above or below any other folder, on the same level or another one, and SHALL be able to do the same from
the folder's menu without dragging. The order SHALL be kept, SHALL survive imports and restarts, and SHALL be undoable. A level that the
owner never ordered SHALL stay in alphabetical order. The target SHALL show where the folder will land before the drop.

#### Scenario: Drag to the top
- **WHEN** the owner drags Travel above Art, the first folder
- **THEN** Travel is first, the others keep their order, and it is still first after a restart

#### Scenario: Drag to another level
- **WHEN** the owner drags France, which is inside Travel, between Art and Food
- **THEN** France is a top-level folder between them

#### Scenario: New folder on an ordered level
- **WHEN** an import makes a new folder on a level that the owner ordered
- **THEN** it comes last and the order of the others does not change

#### Scenario: By keyboard
- **WHEN** the owner opens the menu of a folder and chooses "Move up"
- **THEN** the folder changes places with the one above it

### Requirement: First rows on one level
"All posts" and "Unsorted" SHALL be on the same visual level as the top-level folders.

#### Scenario: Look at the sidebar
- **WHEN** the owner looks at the sidebar
- **THEN** the icons and names of "All posts", "Unsorted" and every top-level folder start at the same distance from the edge

### Requirement: Dragging a post moves it
Dropping posts or runbooks on a folder SHALL move them there: they SHALL leave every other folder they were in. The app SHALL say so
before the drop, and one Undo SHALL take it back. Putting a post in a second folder SHALL stay possible with "Add to folder".

#### Scenario: Drag a post to another folder
- **WHEN** the owner drags a post from Food to Travel
- **THEN** the post is in Travel and no longer in Food

#### Scenario: Drag several posts
- **WHEN** three posts are selected and the owner drags one of them to Travel
- **THEN** all three move to Travel

### Requirement: Number of posts always visible
The number of posts of a folder SHALL stay visible while the folder is selected, focused or under the pointer. The button for its actions
SHALL appear beside the number and SHALL NOT cover it.

#### Scenario: Select a folder
- **WHEN** the owner clicks a folder and moves the pointer away
- **THEN** its number of posts is visible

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
