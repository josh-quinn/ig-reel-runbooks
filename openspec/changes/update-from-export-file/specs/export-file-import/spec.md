# Spec Delta

## Purpose
Lets a person without an update program add their saved posts from Instagram's own data download, from inside the app.

## ADDED Requirements

### Requirement: Update without a program
When `update_command` is empty, or names a file that is not there, pressing Update SHALL NOT start a run. It SHALL show the steps to get
Instagram's export, with links, and a way to choose the file.

#### Scenario: Script missing
- **WHEN** `update_command` names a script that does not exist and the owner presses Update
- **THEN** the steps and the file chooser appear

### Requirement: Import a chosen file
The app SHALL import the posts of a chosen `saved_posts.json`, add only what is new, and say how many arrived. A file that holds no
Instagram posts SHALL be refused with the name of the file to choose, and SHALL change nothing.

#### Scenario: The same file twice
- **WHEN** the owner imports a file a second time
- **THEN** no post is added

#### Scenario: Wrong file
- **WHEN** the owner chooses another file of the export
- **THEN** the app refuses it and the library is unchanged

### Requirement: Keep the collections
When `saved_collections.json` is given, or lies in the imported folder, the app SHALL file each post under its collection, and add the
posts that only a collection lists.

#### Scenario: A post only a collection lists
- **WHEN** a collection lists a post that `saved_posts.json` does not
- **THEN** the post arrives in that folder, with the collection's date marked as an estimate
