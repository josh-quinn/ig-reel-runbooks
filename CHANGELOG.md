# Changelog
All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
## [Unreleased]
### Fixed
- A large library no longer freezes the page for seconds when it opens or jumps to a post. Browsers that check form fields went through
  the checkbox of every post.
### Added
- An open post or runbook shows related items with the reason, such as words that both use or a small folder that holds both. It uses no AI.
- Activity, behind the clock in the header, shows what happened in the app and what went wrong, and adds up the tokens that AI used. An open
  post shows its own history. `activity_days` in the settings removes older entries.
- Videos and carousels play in the place of their picture, and start at once. Nothing is stored. To do that, the app asks Instagram for
  the posts on screen before you press play; `media_ahead: no` in the settings waits for the press.
- `reel-runbooks mcp` lets AI tools on your machine, such as Claude Code, search and read the library. It cannot change anything.
- "Ask AI" can change folders: ask in words to add, move or take out posts, or to make, rename, move, merge, split or delete folders. You see
  each change, untick what you do not want, and press one button. One Undo takes it back. "Tidy my folders" offers a plan to review.
- "Ask AI" reads everything that fits a question. Before, it read the best 45 posts.
- Every AI answer, plan and run shows the model, effort and the tokens in and out. `ai_effort` in the settings sets how hard Claude thinks.
- The search box finds runbooks by tag and topic, and a click on a tag shows every runbook that has it.
- Redo in the sidebar, or Shift+Cmd+Z, brings back what Undo took back. It works for several steps, after an import and after a restart.
- "Ask AI" answers questions about the whole library in plain words. It shows which posts and runbooks each part of an answer comes from,
  takes follow-up questions and keeps the conversations.
- "Tidy folders" plans the whole folder tree with Claude: broader folders, folders inside them, merges, clear names, large folders
  split, empty ones removed. It works for posts and for runbooks. You review it as a tree before and after, and one Undo takes it back.
- "Organize folder" in the menu of a folder plans only what is inside it, with the same review and Undo.
- Folders can be dragged into any order, also between levels. "Move up" and "Move down" in the menu of a folder do the same.
- Undo stays in the sidebar and names the change it takes back.
- New posts of a folder that has folders inside it are counted, with a button to sort them.
- The app has its own icon, in the browser tab and in the header.
### Changed
- Dragging a post onto a folder moves it there. Before, it also stayed in its old folder.
- The demo shows "Tidy folders" and "Organize folder" with a prepared plan, and its folders can be arranged.
- A tidy leaves no post directly in a top-level folder that has folders inside it, and AI files no post there.
- "Tidy folders" replaces "Organise with AI". Suggestions for single posts are grouped by folder, and no review opens by itself.
- An import files only posts without a folder. A filed post that joins another collection stays where it is. See ADR 0011.
- AI also suggests folders for posts that you placed by hand, and only folders that exist.
- "All posts" and "Unsorted" are on the same level as the top-level folders.
### Security
- The web server library `tiny_http` is updated to 0.12.2 (RUSTSEC-2026-0729 and RUSTSEC-2026-0730).
### Fixed
- Undo offers an applied suggestion again also when its number in the database was given to a newer suggestion.
- The number of posts of a selected folder stays visible, and the "..." button beside it can be seen.
- An error from Claude stays in the sidebar with a way to continue, instead of disappearing.
- A collection renamed on Instagram no longer comes back as a second folder when Instagram's own export is imported.
- Importing posts or filing new runbooks no longer clears the list of changes that Undo can take back.

## [1.0.0] - 2026-12-26
The command and the app are one product, Reel Runbooks.
### Added
- The app, in `app/`: saved posts and runbooks in folders, with search, prompts and updates. `reel-runbooks app` starts it.
- `import` also brings posts and collections into the app, and takes a folder or `saved_posts.json`.
- In the app, "Update" without an update program explains Instagram's export and imports the chosen files.
- Light and dark, and a bordered (default) or plain style, under Appearance.
- `--version` on both programs.
### Fixed
- Posts that only a collection lists are imported instead of being skipped without a word.
- The collections of Instagram's own export are imported, with the posts that only they list.
- The app's SQLite is upgraded for RUSTSEC-2026-0459.
### Removed (breaking)
- The generated site: the `site` command and `<kb>/site/`. Use `reel-runbooks app`, then delete `<kb>/site/`.
- Node.js is no longer checked by `doctor`.
### Changed (breaking)
- If you ran the app on its own: move `~/.config/jq-tools/saved-organiser/config.yaml` to
  `~/.config/jq-tools/reel-runbooks/app.yaml`, and start it with `reel-runbooks app`.
### Changed
- Renamed the project to `ig-reel-runbooks`: the CLI is now `reel-runbooks`, the package `reel_runbooks`, and the config directory `~/.config/jq-tools/reel-runbooks/`. See ADR 0004.

## [0.1.0] - 2026-12-18
First public release.
### Added
- One SQLite database as the only source of truth, with `import`, `build`, `search` and `migrate` commands.
- Full-text search over notes with filters, and a database integrity check in `check`.
- `doctor` command, install script, security documentation and CI (tests, `pip-audit`, `bandit`, `gitleaks`).
- Git hooks for Conventional Commits and secret scanning, a `check` target, ADRs and this changelog.
- Lint (ruff) in CI and `make check`, issue and pull request templates, and `docs/README.md`.
### Changed
- `fetch` reads reels from the database, not from an export file. It also takes shortcodes, and resumes each from the step it stopped at.
- The notes folder, transcripts, index pages and site are generated views.
### Fixed
- `import` repairs accents and emoji that an Instagram export writes as separate bytes.
### Removed
- The `processed.json` ledger, the work manifest and the `regen` command.

[Unreleased]: https://github.com/josh-quinn/ig-reel-runbooks/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/josh-quinn/ig-reel-runbooks/compare/v0.1.0...v1.0.0
[0.1.0]: https://github.com/josh-quinn/ig-reel-runbooks/releases/tag/v0.1.0
