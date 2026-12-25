# Proposal

## Why

Two repositories now do one job. The app `saved-organiser` shows, files and makes runbooks, but it needs `reel-runbooks` for every
download and shares its database, so nobody can install or release one without the other. The generated site does part of what the
app does better.

## What Changes

- The app moves into this repository, in `app/`, and is called Reel Runbooks everywhere in its pages.
- One install script sets up both programs. `reel-runbooks app` starts the app.
- `reel-runbooks import` fills the app's posts and the reels in one go.
- An import also takes posts that only a collection lists. Until now it skipped them without a word: 145 in the owner's export.
- **BREAKING** The generated site is gone: the `site` command, `<kb>/site/` and the site part of `build`. The markdown notes, index
  pages and search stay.
- **BREAKING** The app's settings move from `saved-organiser/config.yaml` to `reel-runbooks/app.yaml` in the same settings root.
- Both programs carry version 1.0.0.

## Capabilities

### New Capabilities

- `app-distribution`: installing, starting, configuring and versioning the tool and the app as one product

### Modified Capabilities

- `post-library`: an import takes posts that only a collection lists, and says how many
- `reel-views`: no static site among the views built from the database
- `reel-runbooks`: the requirements about generated pages go; the app shows runbooks

## Impact

- Added: `app/` (Rust, about 7,900 lines with its pages and tests), Rust in the install script, `make check`, CI and Dependabot.
- Removed: `site.py`, `markdown.py`, `src/reel_runbooks/web/`, their tests, and Node.js from `doctor`.
- Docs: README, START-HERE, architecture and stack diagrams, the skill, ADRs 5 to 10, changelog.
- The database keeps its place and format. No reel, note, post or folder is touched.
- The program that reads saved posts with a login stays private. The app knows only the optional setting `update_command`, so the
  promise "no Instagram login or cookies" stays true for everything in this repository.
