# Changelog
All notable changes are listed here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).
## [Unreleased]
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

[Unreleased]: https://github.com/josh-quinn/ig-reel-runbooks/compare/v0.1.0...HEAD
[0.1.0]: https://github.com/josh-quinn/ig-reel-runbooks/releases/tag/v0.1.0
