# Spec Delta

## Purpose

Plays the videos and carousels of saved posts inside the app, without an Instagram login and without storing them.

## ADDED Requirements

### Requirement: Videos play in place
The app SHALL play the video of an open post in the place of its picture after one press, with sound, position, volume and full screen.

#### Scenario: Post that was open for a few seconds
- **WHEN** the owner presses "Play video" on a post that has been looked up
- **THEN** the video starts at once where the picture was

#### Scenario: Press right after opening
- **WHEN** the owner presses "Play video" before the post has been looked up
- **THEN** the button says that it is loading, and the video starts when it is there

#### Scenario: Another place in the video
- **WHEN** the owner moves the position
- **THEN** the video goes on from there without loading everything before it

### Requirement: Carousels are shown in place
The app SHALL show all pictures and videos of a carousel in their order in the place of its picture, and say which one is shown. The owner
SHALL be able to move with arrows, by swiping and with the arrow keys. A video SHALL stop when the owner moves on.

#### Scenario: Carousel with a video
- **WHEN** a video of a carousel plays and the owner moves to the next one
- **THEN** the video stops and the count goes up by one

### Requirement: Nothing is stored
The app SHALL NOT write a video, a picture or an address of Instagram to disk for playing, and SHALL tell the browser not to store them.

#### Scenario: After playing
- **WHEN** a video has been played
- **THEN** the app's data folder holds no new file

### Requirement: Little is asked of Instagram
The app SHALL ask without a login or cookies, and only for posts in the library. Before a press it SHALL look up only a post that stays open,
one at a time. After Instagram refuses because of too many requests, the app SHALL ask nothing for half an hour. The owner SHALL be able to
choose that nothing is asked before a press.

#### Scenario: Leafing through posts
- **WHEN** the owner opens many posts one after the other
- **THEN** the app looks up one at a time and skips those that are no longer open

#### Scenario: Turned off
- **WHEN** `media_ahead` is `no`
- **THEN** the app asks Instagram nothing until the owner presses play

### Requirement: Posts that cannot be had
When a post cannot be looked up or its file does not play, the app SHALL show Instagram's own player.

#### Scenario: Private post
- **WHEN** Instagram gives the post only to people who are logged in
- **THEN** a press shows Instagram's own player

### Requirement: Closed to others
The app SHALL fetch only files at Instagram's own hosts, and SHALL give them only to its own page.

#### Scenario: Another website
- **WHEN** a page of another website asks the app for a video
- **THEN** it gets nothing
