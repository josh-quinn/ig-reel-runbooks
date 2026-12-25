# Tasks

## 1. Ground

- [ ] 1.1 Branch `feat/one-app` from `origin/main` with the three local commits; verify that all tests pass and `fetch <shortcode>` works
- [ ] 1.2 Move the ignore rules for the private folder to `.git/info/exclude`; verify that `git status` is clean and no tracked file names the folder
- [ ] 1.3 Settle the pillow finding; verify that `make check` passes

## 2. The app moves in

- [ ] 2.1 Replace the mentions of the private script in the app's documents; verify by search
- [ ] 2.2 Add the app as one commit: crate in `app/`, ADRs 5 to 9 with the index, OpenSpec changes; verify that its tests pass there and
  `openspec validate --all` passes
- [ ] 2.3 ADR 10; `make check`, CI and Dependabot cover the crate; verify that `make check` fails on a lint warning in `app/`

## 3. One product

- [ ] 3.1 Program `reel-runbooks-app`, name Reel Runbooks in every page and in `DESIGN.md`; verify in the browser and by search for the old names
- [ ] 3.2 Settings in `reel-runbooks/app.yaml`, no `stash.db`; tests: the app starts first, then the tool, on one database
- [ ] 3.3 `reel-runbooks app`, and the app in `doctor`; tests for installed and missing
- [ ] 3.4 `reel-runbooks import` fills both, `--reels-only` for the app's own call; tests for both, for a second run and for a missing app
- [ ] 3.5 Import takes posts that only a collection lists; regression test first
- [ ] 3.6 Install script installs both; verify by running it twice
- [ ] 3.7 Version 1.0.0 in both programs; a test that they agree

## 4. The site goes

- [ ] 4.1 Remove the command, modules, assets, tests and Node.js from `doctor`; verify that no source mentions the site and `build` writes none
- [ ] 4.2 `check` reports a leftover site once and says it can be deleted; test first

## 5. Documents

- [ ] 5.1 README, START-HERE, the skill, SECURITY, both diagrams and new screenshots with made-up posts; verify every command in them by running it
- [ ] 5.2 Changelog for 1.0.0 with the breaking changes and what to do about each

## 6. Before anything is public

- [ ] 6.1 Search the branch and its commits for private names, paths and folder names, run `gitleaks`; verify that nothing is found
- [ ] 6.2 With the owner's permission: switch the owner's machine as in the migration plan; verify equal counts, one update and one runbook
- [ ] 6.3 With the owner's permission: push the branch and open the pull request; verify that CI is green

## Workflow follow-up

- With the owner's permission, archive `reel-store`, `reel-notes` and `add-saved-organiser`, in that order, before this change
- With the owner's permission: merge on GitHub, tag and release 1.0.0
