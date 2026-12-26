# Tasks

## 1. Bordered style

- [x] 1.1 Bordered style and the Appearance box; verified in Chrome in both modes on cards, list, runbooks, full view and panel
- [x] 1.2 Esc closes only the box in front; verified by keyboard with the side panel open

## 2. Data

- [x] 2.1 Importer keeps a known saved date over an estimate; regression test first
- [x] 2.2 Schema version 3: `updates` and `collection_counts`, with a migration test from version 2 and ADR 9 (updates through
  a configured program)
- [x] 2.3 Import records the update and the counts in its transaction, and changes nothing when there is nothing new; tests for
  a partial export, a new collection and a failed import

## 3. Export program

- [x] 3.1 `--update`: stop at the first known page, read only collections whose count is unexplained, full mode; tests with fakes
- [x] 3.2 Dates, pictures of new posts, `progress.json`, exit codes, and no prompt; tests with fakes

## 4. App

- [x] 4.1 `updating.rs`: request file, start, progress, stop, one at a time, clear errors; tests with a stand-in program
- [x] 4.2 `update_command` setting and the server routes; tests for not set up, expired login and rate limit
- [x] 4.3 Update row with last update, progress, Stop, result, errors and the full check; checked in Chrome in both styles and
  modes, by keyboard and at 640 px
- [x] 4.4 README and DESIGN.md

## 5. Real run

- [x] 5.1 With the owner's permission: back up the database, add `update_command` to the configuration, one quick update; check the
  new posts, folders and dates, then a second one that finds nothing
