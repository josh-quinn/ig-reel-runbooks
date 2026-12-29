# Tasks

## 1. Steps in the database

- [x] 1.1 Keep an undone step as a redo step in version 7; verify with tests for several steps, a new change, a restart and the upgrade from version 6
- [x] 1.2 Keep suggestions and plans right; verify with tests for a suggestion, a dismissed one, a reused number, a tidy and a newer plan
- [x] 1.3 Keep redo steps right after an import; verify that redo after an import equals an import after the redo

## 2. Page

- [x] 2.1 Add the button, Shift-Command-Z and the message; verify in the browser that each brings a change back
- [x] 2.2 Answer the new route in the demo; verify undo and redo in a built demo
- [x] 2.3 Describe Redo in `app/README.md`, `app/DESIGN.md` and the changelog; verify that the text matches the page

## 3. Whole

- [x] 3.1 Verify that `make check` and `openspec validate add-redo --strict` pass
