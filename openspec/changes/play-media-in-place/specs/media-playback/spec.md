# Spec Delta

## Purpose

Plays the videos and carousels of saved posts inside the app, without an Instagram login and without storing them.

## ADDED Requirements

### Requirement: Videos play in place
The app SHALL play the video of an open post in the place of its picture after one press, with sound, position, volume and full screen.

#### Scenario: Post that was got ready
- **WHEN** the owner presses "Play video" on a post that the app has got ready
- **THEN** the video starts within a tenth of a second where the picture was

#### Scenario: Press before it is ready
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

### Requirement: Posts on screen are got ready
While the owner looks at posts, the app SHALL get those on screen and the next screenful ready to play, the open post and the one under the
pointer first. It SHALL wait until scrolling stops, and SHALL drop posts it has not begun when others come on screen. The owner SHALL be able
to turn this off.

#### Scenario: Scrolling on
- **WHEN** the owner scrolls to other posts before all are ready
- **THEN** the app goes on with the posts that are on screen now

#### Scenario: Turned off
- **WHEN** `media_ahead` is `no`
- **THEN** the app asks Instagram nothing until the owner presses play

### Requirement: Little is asked of Instagram
The app SHALL ask without a login or cookies, and only for posts in the library. It SHALL get at most three posts ready at the same time and
SHALL NOT look a post up twice while its address is valid. After Instagram refuses because of too many requests, the app SHALL ask nothing for
half an hour.

#### Scenario: Refused
- **WHEN** Instagram answers that there were too many requests
- **THEN** the app asks nothing for half an hour, and posts play in Instagram's own player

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
