# Proposal

## Why

Update only works with a program the owner supplies. Everyone else presses it and gets a note about a settings file. Instagram's own
download is the way in for them, and the app can take it directly.

## What Changes

- When no update program is set, or its file is not there, Update explains how to get Instagram's export, with links, and takes the
  chosen `saved_posts.json` and `saved_collections.json`.
- The app imports that file itself. Nothing contacts Instagram.

## Capabilities

### New Capabilities

- `export-file-import`: adding posts from a chosen export file inside the app

### Modified Capabilities

## Impact

`app/`: the Update dialog, one route `POST /api/import`, and a larger body limit for that route only. No new dependency.
The export has no pictures.
