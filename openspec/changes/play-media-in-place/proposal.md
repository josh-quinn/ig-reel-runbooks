# Proposal

## Why

Playing a post loads Instagram's own player: it takes a moment, needs a second press and pushes the text down. The owner wants a video to
start at once where its picture is, without any video being stored.

## What Changes

- "Play video" plays the video in the place of the picture, with its sound and the browser's controls.
- "Swipe through" shows the pictures and videos of a carousel in the same place, with arrows, swiping and the arrow keys.
- The app gets the posts on screen and the next screenful ready, so that they start at once. A setting turns that off.
- A post that the app cannot get plays in Instagram's own player, as before.
- No video or picture is stored for this.

## Capabilities

### New Capabilities

- `media-playback`: how the app plays the videos and carousels of saved posts

### Modified Capabilities

None.

## Impact

- New module `app/src/playing.rs`, routes for the list and the files of a post, `app/web/player.js`, two settings in `app.yaml`.
- The app now contacts Instagram itself, which it did not before: ADR 0013.
- Uses `yt-dlp`, which the project already needs, and the `curl` of macOS. No new dependency.
