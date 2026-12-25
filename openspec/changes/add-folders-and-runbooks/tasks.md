# Tasks

Each group ends in a working app and its own commit. Tests come with the code.

## 1. One database

- [x] 1.1 Add the `database` setting and open the reel-runbooks file, with the app's tables, its own version table and no change to `user_version`
- [x] 1.2 Move `library.db` once: back up, copy in one transaction, compare counts, keep the old file; test failure and second start
- [x] 1.3 Test the app and the real `reel-runbooks` commands on one file at the same time, then the move on a copy of the owner's two databases
- [x] 1.4 Record the decision in ADR 7

## 2. Folders and sub-folders

- [x] 2.1 Add parent, icon and section to folders; nested counts and listing; move, combine and delete rules; undo for each
- [x] 2.2 Link imports to folders by collection id or name; test every import scenario in `folder-tree`
- [x] 2.3 Write `collections.json` in the owner's export program, with a test
- [x] 2.4 Sidebar tree from `.stitch/designs/nested-folders.html`: open and close, drag to combine, move inside and to the top, hints while dragging
- [x] 2.5 Double-click to rename and to change the icon, and the folder menu for the keyboard

## 3. Cheaper AI organising

- [ ] 3.1 Separate model and effort settings for sorting and planning; batches of 150; folder paths in requests and suggestions
- [ ] 3.2 Remember checked posts, store after each batch, resume a stopped run, add "Check again"
- [ ] 3.3 Show posts, requests and approximate cost before a run, and the reported use after it
- [ ] 3.4 With the owner's yes, compare Haiku and Sonnet on 100 posts the owner already filed; keep Sonnet as the default if Haiku is clearly worse

## 4. Runbooks library

- [x] 4.1 Read runbooks, search and filters from the shared database; file them by area and topic the first time and after each new one
- [x] 4.2 Posts / Runbooks switch, list and panel from `.stitch/designs/runbooks-library.html`
- [x] 4.3 Full view from `.stitch/designs/runbook-reading.html`: tabs, copy buttons, transcript, text on screen, caption, links both ways
- [x] 4.4 Copy prompt and Develop with AI

## 5. Making runbooks

- [x] 5.1 In ig-reel-runbooks: `fetch` accepts shortcodes, and `import` decodes export captions correctly, with regression tests
- [x] 5.2 Make runbooks from selected posts: fetch, write with a small model, assemble, one correction, build
- [x] 5.3 Waiting, Unavailable and Skipped lists, progress, stop, resume, retry and the missing tool message
- [x] 5.4 Play videos and swipe carousels in Instagram's player, loaded only on a press, in the post panel and beside a runbook
- [x] 5.5 With the owner's yes, make two real runbooks end to end

## 6. Review

- [ ] 6.1 Measure the three screens against the Stitch pages at the same window size, light and dark
- [ ] 6.2 Design critique and accessibility audit, including folders by keyboard only; fix what they find
- [ ] 6.3 Trial with a copy of the owner's data: speed with 1,652 posts and 250 runbooks, and a second import after reorganising
- [ ] 6.4 Update DESIGN.md, README and the ADR for the runbook pipeline
