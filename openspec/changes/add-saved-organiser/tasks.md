## 1. Ground work

- [x] 1.1 Rust project with `AGENTS.md`, `.gitignore` for data, a check target and the dependency ADR; `cargo test` passes
- [x] 1.2 Made-up sample export folder generator covering every optional file; test that it matches the import format

## 2. Library

- [x] 2.1 Database and importer, including comments and pictures; test post-list-only and a second import
- [x] 2.2 Loopback server with `Origin` and `Host` checks; test a foreign request is refused
- [x] 2.3 Search and filter API; test across captions, creators, hashtags, type and Unsorted

## 3. Screens

- [x] 3.1 Grid and list with switch and kept selection, per `DESIGN.md`; verify in a browser
- [x] 3.2 Detail panel with comments and placeholders; verify in a browser
- [x] 3.3 Light and dark switch that is remembered; verify both with screenshots and a contrast check

## 4. Manual grouping

- [x] 4.1 Create, rename, merge, delete, move, add and remove; test that posts are never deleted

## 5. Prompts

- [x] 5.1 Presets, free text and saved results with comments and no tools; test a hostile caption and check the flags
- [x] 5.2 Optional transcription command and the no-transcript fallback; test both with a fake

## 6. AI grouping

- [x] 6.1 Proposals with review, apply and undo; test with a fake AI, including manual placements

## 7. Finish

- [x] 7.1 Design critique, accessibility check and fixes; trial with a real export; verify with screenshots
