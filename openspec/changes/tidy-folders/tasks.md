# Tasks

Each group ends in a working app, with `make check` passing and its own commits. Tests are written first.

## 1. Imports that respect the tree

- [x] 1.1 File only posts without a folder; tests run the same new posts through both export formats and compare the folders
- [x] 1.2 Recognise a renamed collection without an id; tests for a rename, a look-alike, a tie, and a source that still lists the old name
- [x] 1.3 Make a folder for a new collection only when a post goes into it; test with a collection of filed posts
- [x] 1.4 Add an import to the stored undo steps; test that undoing after an import equals importing after the undo, also with a reused folder id
- [x] 1.5 Write ADR 11, which refers to ADR 9, and its index entry, README and changelog; `openspec validate --strict` passes

## 2. Plan and apply without AI

- [x] 2.1 Add the `plans` table as version 4; test the upgrade from version 3 with waiting suggestions of both kinds
- [x] 2.2 Check a plan: lost, doubled and unknown folders, circles, equal names, depth, limits; one test per fault
- [x] 2.3 Compute the new tree from plan and choices; tests for merge, nest, rename, split, unpack, unticked folder, unticked post and drift
- [x] 2.4 Apply it in one step after a backup; tests that no post loses its last folder, links follow, one Undo restores all, a failed backup changes nothing
- [x] 2.5 Import after a tidy: run every import scenario of `folder-tree` and `post-library` on a tidied library, in both formats

## 3. Ask Claude

- [x] 3.1 Describe the folders for the plan; test sizes, hashtags, captions and the cut for large trees
- [x] 3.2 Request the plan, check it, ask once for a correction; tests with a stand-in for a good, a corrected and a twice wrong answer
- [x] 3.3 Sort posts of folders marked for it in stored batches, with stop and continue; test that continuing sends only what is missing
- [x] 3.4 Let AI file and move posts placed by hand; remove the old checks and single folder merges with their tests

## 4. Screens

- [x] 4.1 Start dialog with two choices, upper bound of requests and note; check wording and focus in the browser
- [x] 4.2 Sidebar row for progress, ready, failure and new posts to sort, announced as status; check that typing keeps its focus when a plan is ready
- [x] 4.3 Review with both trees, summary, ticks, names and marks; check with 400 posts and 52 folders in light, dark, plain and bordered
- [ ] 4.4 Keyboard and roles of the trees; check that Apply is under 10 Tab presses away, Enter after opening does nothing, and run VoiceOver once
- [x] 4.5 Narrow window and 200% zoom without sideways scrolling; check at 1240, 860 and 400px
- [x] 4.6 Undo in the sidebar and "Bring back" after discarding; check after a reload
- [x] 4.7 Group the review of filed posts by folder; check with 80 suggestions
- [x] 4.8 Update `DESIGN.md`, `app/README.md` and the changelog; check that no text says "group" where it means folder

## 5. Runbooks

- [x] 5.1 Tidy the folders of runbooks with their area and topic links; test that a new runbook lands in the tidied folder
- [x] 5.2 Offer the button in Runbooks; check a whole run in the browser with made-up runbooks

## 6. Trial

- [x] 6.1 Tidy a copy of the owner's library with the real Claude, after the owner's yes; report folders before and after, requests and misplaced posts in a sample of 50, without names of folders in the repository
- [x] 6.2 On that copy import a newer export in both formats and undo; compare the number of posts and folders with what is expected
- [x] 6.3 Repeat the audit in design.md on the finished screens; no finding of severity 3 or higher is left

## 7. After the owner's first look

- [x] 7.1 Put "All posts" and "Unsorted" on the level of the top-level folders; measure in the browser
- [x] 7.2 Store an order as version 5; tests for the upgrade, moving within and between levels, imports, a tidy, older undo steps and Undo
- [x] 7.3 Drag above and below in the sidebar, "Move up" and "Move down" in the menu; check both in the browser
- [x] 7.4 Plan, check, apply and undo one folder; tests that nothing outside it changes, also when it is nested, unticked or gone
- [x] 7.5 "Organize folder" in the menu with its dialog, sidebar row and review; check a whole run in the browser

## 8. After the owner's first tidy

- [x] 8.1 Leave no post directly in a top-level folder that has folders inside; tests for one folder, the whole tree, an answer that ignores it, a deeper folder and an unticked post
- [x] 8.2 File posts only into folders that may hold them, and let new posts wait until they have such a place; tests
- [x] 8.3 Keep the number visible beside the button for actions; check selected, hovered, focused and long names in the browser
- [x] 8.4 Organize one top-level folder with loose posts on a copy with the real Claude; report how many posts are left in it

## 9. Dragging posts

- [x] 9.1 Move posts that are dropped on a folder; check one, several and Undo in the browser
