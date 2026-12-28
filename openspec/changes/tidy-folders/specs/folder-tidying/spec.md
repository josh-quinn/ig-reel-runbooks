# Spec Delta

## Purpose
Turns a grown pile of folders into a small, logical tree that is easy to follow. AI plans it, the owner reviews it as a tree and
applies it, and one Undo takes it back.

## ADDED Requirements

### Requirement: Plan the whole tree
The app SHALL let the owner ask AI for a new folder tree for all posts or all runbooks. A plan SHALL be able to create folders, put
folders inside others, merge, rename and remove them, and sort the posts of one folder into several.

#### Scenario: Duplicates and related folders
- **WHEN** the library has the top-level folders "Hikes", "Hiking things" and "Surf"
- **THEN** a plan can merge the first two into one folder and put it and "Surf" inside a new folder "Outdoors"

#### Scenario: Large folder
- **WHEN** a folder holds 200 posts about three clearly different topics
- **THEN** a plan can keep it as the broader folder and sort its posts into three folders inside it

#### Scenario: Mixed folder
- **WHEN** a small folder holds posts that belong to different folders elsewhere
- **THEN** a plan can sort each of them into the folder it fits and remove the emptied one

### Requirement: Organize one folder
The menu of a folder SHALL offer "Organize folder", which plans only what is in that folder: its own posts and the folders inside it. The
folder SHALL keep its name and place, and everything outside it SHALL stay as it is. The plan SHALL be reviewed, applied and undone like
one for all folders.

#### Scenario: Large folder
- **WHEN** the owner chooses "Organize folder" on Food, which holds 160 posts and no folders
- **THEN** the review shows Food with the new folders inside it, and no other folder

#### Scenario: Everything else stays
- **WHEN** the owner applies a plan for Food
- **THEN** all folders outside Food have the same names, places, order and posts as before

#### Scenario: Too little to organize
- **WHEN** the folder holds no folders and too few posts for two folders
- **THEN** the app says so and asks Claude nothing

#### Scenario: Folder deleted while its plan waits
- **WHEN** the owner deletes the folder that a waiting plan is about
- **THEN** the sidebar says that the folder is gone and offers to discard the plan

### Requirement: Nothing gets lost
A plan SHALL give every existing folder exactly one new home, and every post SHALL be in at least one folder afterwards if it was in
one before. The app SHALL check this itself and SHALL NOT show or apply a plan that fails.

#### Scenario: AI leaves a folder out
- **WHEN** the answer names no home for one of the folders
- **THEN** the app asks once for a corrected plan, and if that also fails it says so and changes nothing

#### Scenario: Post that fits none of the new folders
- **WHEN** a split folder that is itself inside another holds a post that fits none of the folders inside it
- **THEN** the post stays in the split folder itself

### Requirement: Top-level folders hold folders
A plan SHALL leave no post directly in a top-level folder that has folders inside it. Each of its posts SHALL go to one of the folders
inside, the closest one when none fits well. A top-level folder without folders inside it, and folders on other levels, MAY hold posts.
The review SHALL name each folder that still misses this, for example because the owner unticked a post.

#### Scenario: Loose posts beside folders
- **WHEN** the owner organizes the top-level folder Food, which holds 40 posts and the folder Drinks with 10
- **THEN** the review shows all 50 posts in the folders inside Food and none in Food itself

#### Scenario: Plan without places for the posts
- **WHEN** the answer keeps the posts of Food in Food although it plans folders inside it
- **THEN** each of those posts is sorted into one of the folders inside Food

#### Scenario: Owner keeps a post back
- **WHEN** the owner unticks one sorted post of Food
- **THEN** the post stays in Food and the review says that Food still holds 1 post of its own

#### Scenario: Folder on another level
- **WHEN** the owner organizes Music, which is inside Culture
- **THEN** posts that fit none of the folders inside Music stay in Music

### Requirement: A tree that is easy to follow
The app SHALL ask for at most 12 top-level folders, at most three levels, no empty folder, no folder with fewer than 4 posts, one style
of names, and no catch-all such as "Misc". It SHALL ask once for a correction when a plan misses this, and SHALL then show the plan
and name what still misses it.

#### Scenario: Small folders
- **WHEN** three related folders hold 1, 2 and 3 posts
- **THEN** the plan combines them into one broader folder

#### Scenario: Limit still missed
- **WHEN** the corrected plan has 14 top-level folders
- **THEN** the review shows it and says that it has more than 12

### Requirement: Know the scale first
Before a run the app SHALL show how many folders and posts it covers and the largest number of requests it can take. It SHALL send
folder names, sizes, common hashtags and a few captions for the plan, and SHALL send single posts only from folders that are sorted.

#### Scenario: Start dialog
- **WHEN** the owner opens the dialog
- **THEN** it shows folders, posts and "at most" requests before anything is sent

### Requirement: Progress in words
While AI works the app SHALL stay usable and SHALL show the current step in words with a Stop button. Screen readers SHALL hear each
new step and the end. When the plan is ready the app SHALL say so and SHALL NOT open the review by itself.

#### Scenario: Ready while the owner is typing
- **WHEN** a plan becomes ready while the owner types in the search field
- **THEN** the focus stays in the search field and the sidebar offers "Review"

### Requirement: Continue after a failure
A failed or stopped run SHALL leave the folders unchanged and SHALL keep what was finished. The reason SHALL stay visible until the
owner continues or discards. Continuing SHALL send only what is missing.

#### Scenario: Usage limit
- **WHEN** Claude reports a usage limit after the plan and two of five sorting requests
- **THEN** the sidebar keeps showing the reason and "Continue", which sends the other three

### Requirement: Review as a tree
The review SHALL show the folders as they are and as they would be, with their numbers of posts, and SHALL say in one line what changes
overall. Each new top-level folder SHALL be one group that opens to its folders, and each sorted folder to its posts.

#### Scenario: Overview
- **WHEN** the owner opens the review of a plan for 60 folders
- **THEN** the first view shows the new top-level folders with what goes into each, not a list of posts

#### Scenario: Narrow window
- **WHEN** the window is too narrow for two trees side by side
- **THEN** the new tree is shown with where each folder came from, without scrolling sideways

### Requirement: Choose what to apply
The owner SHALL be able to untick a group, a folder or a post, and to change the name of a planned folder. An unticked folder SHALL stay
as it is, with its name, place and posts. The new tree and its numbers SHALL follow every choice at once.

#### Scenario: Keep one folder
- **WHEN** the owner unticks the folder "Gifts", which the plan merges into "Home"
- **THEN** the new tree shows "Gifts" where it is now and "Home" without its posts

#### Scenario: Folder that holds an unticked one
- **WHEN** a folder that the plan removes still holds an unticked folder
- **THEN** it stays as well, so the unticked one keeps its place

### Requirement: Choices are kept
Choices and names in the review SHALL be kept until the plan is applied or discarded, also when the review is closed or the app is
restarted. A discarded plan SHALL be restorable from the message that confirms it.

#### Scenario: Close and return
- **WHEN** the owner unticks two folders, closes the review and opens it again
- **THEN** both are still unticked

### Requirement: Apply on purpose
Applying SHALL need a press of a button that states what it does in numbers. That button SHALL NOT have the focus when the review
opens. The app SHALL back up the database before it applies a plan, and SHALL apply all of it or nothing.

#### Scenario: Enter right after opening
- **WHEN** the owner opens the review and presses Enter
- **THEN** nothing is applied

#### Scenario: Backup fails
- **WHEN** the database cannot be backed up
- **THEN** nothing is applied and the app says why

### Requirement: Posts placed by hand are marked
The review SHALL mark posts that the owner placed by hand and that the plan sorts into another folder, and SHALL count them per folder.

#### Scenario: Sorted folder with own placements
- **WHEN** a plan sorts a folder in which the owner placed 5 of 40 posts
- **THEN** the folder says that 5 were placed by the owner, and each of them can be unticked

### Requirement: Plan and library may drift
A plan SHALL stay usable when posts or folders change before it is applied. New posts SHALL go with the folder they are in, folders made
since SHALL stay as they are, and folders deleted since SHALL be left out.

#### Scenario: Import before applying
- **WHEN** an import adds two posts to a folder that a waiting plan merges into another
- **THEN** applying the plan moves these two along

### Requirement: Usable by keyboard and screen reader
The review SHALL work with the keyboard alone and SHALL need no more than one tab stop per tree. Each folder SHALL be announced with its
name, level, number of posts, state and origin. Changes SHALL be told in words, not only by colour or arrows.

#### Scenario: Reach the apply button
- **WHEN** the owner opens a review with 60 folders and uses only the Tab key
- **THEN** the apply button is reached in fewer than 10 presses

#### Scenario: Untick by keyboard
- **WHEN** the owner moves to a folder with the arrow keys and presses Space
- **THEN** it is unticked, and the new total is announced
