# Spec Delta

## Purpose
Lets the owner bring newly saved posts and collection changes from Instagram into the library from inside the app, quickly and
without losing any of the owner's own organising.

## ADDED Requirements

### Requirement: Update from the app
The app SHALL offer an update in the Posts section that adds newly saved posts, with their pictures, and new placements in
collections. It SHALL show when the last finished update was. It SHALL start only when the owner asks, and only one SHALL run at
a time.

#### Scenario: New posts
- **WHEN** the owner saved three posts on Instagram, two of them in the collection Food, and presses Update
- **THEN** the three posts appear first under newest, two of them in the folder fed by Food, and the app says what was added

#### Scenario: Nothing new
- **WHEN** nothing changed on Instagram since the last update
- **THEN** the app says the library is up to date, and undo still works for the owner's last folder change

#### Scenario: New collection
- **WHEN** a post was saved in a collection the app does not know
- **THEN** a folder with its name is created and holds the post

### Requirement: Quick update reads only what changed
A quick update SHALL read the saved list from the newest post and stop after the first page on which every post is already in the
library. It SHALL read a collection's own list only when Instagram's count for it differs from the count at the last finished
update by something other than the new posts it holds.

#### Scenario: One new page
- **WHEN** the newest page holds two new posts and the second page none
- **THEN** two pages of the saved list are read and no more

#### Scenario: Old post filed later
- **WHEN** the owner adds a post saved long ago to the collection Travel
- **THEN** only Travel is read, and the post appears in the folder fed by Travel

#### Scenario: Count that includes removed posts
- **WHEN** Instagram counts 45 posts in a collection but lists 41, and the count did not change since the last update
- **THEN** the collection is not read again

### Requirement: Full check
The app SHALL offer a full check that reads the whole saved list and applies every placement in it, and SHALL say beforehand
about how long it takes.

#### Scenario: Swap inside a collection
- **WHEN** one post was added to a collection and another removed, so its count is unchanged
- **THEN** a quick update may miss it and a full check adds the placement

### Requirement: All or nothing
The app SHALL add nothing until everything has been read, and SHALL record an update only when it finished. The record SHALL hold
quick or full, start, finish, and how many posts and placements were added.

#### Scenario: Stopped halfway
- **WHEN** the owner stops an update, or it fails, after some pages were read
- **THEN** the library and the time of the last update are unchanged, and the next update finds the same new posts

### Requirement: Never removes
An update SHALL NOT delete a post, remove it from a folder, or undo a change the owner made, also when the post was unsaved or
removed from its collection on Instagram.

#### Scenario: Unsaved on Instagram
- **WHEN** a post in the library is no longer saved on Instagram
- **THEN** it stays in the library and in its folders

### Requirement: Saved dates stay right
Instagram does not give the time a post was saved. The app SHALL mark the date of a post added by an update as estimated, and
SHALL NOT replace a known date with an estimated one. A new post in the saved list SHALL come after the posts already there, in
Instagram's order. A post that only a collection lists SHALL get the date it was published.

#### Scenario: Old video saved today
- **WHEN** the owner saves a video published two years ago and updates
- **THEN** it is first under newest, with a date shown as "about"

#### Scenario: Old post that only a collection lists
- **WHEN** a collection holds a post from 2023 that Instagram leaves out of the saved list, and an update reads that collection
- **THEN** the post is added to its folder with its publication date, shown as "about", and not among the newest

#### Scenario: Known post read again
- **WHEN** an update reads a post whose exact saved date is known
- **THEN** the exact date is kept

### Requirement: Visible progress
The app SHALL show what is being read and how many new posts were found, SHALL let the owner keep using the app meanwhile, and
SHALL offer Stop.

#### Scenario: Page reloaded
- **WHEN** the owner reloads the page during an update
- **THEN** its progress is shown again

### Requirement: Login stays outside the app
The app SHALL NOT ask for, receive, store or show an Instagram password or session. When the login is missing or has expired it
SHALL say so and show the command that renews it in a terminal. When Instagram limits requests it SHALL stop and say to wait some
hours.

#### Scenario: Expired login
- **WHEN** Instagram no longer accepts the saved login
- **THEN** the update stops at once, without waiting for input, and the app shows the command to run, ready to copy

#### Scenario: Not set up
- **WHEN** no update command is configured
- **THEN** pressing Update explains the setting and where the configuration file is, and nothing is started
