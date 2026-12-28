# Tasks

Each group ends in a working app, with `make check` passing and its own commits. Tests are written first.

## 1. Imports that respect the tree

- [ ] 1.1 File only posts without a folder; tests run the same new posts through both export formats and compare the folders
- [ ] 1.2 Recognise a renamed collection without an id; tests for a rename, a look-alike, a tie, and a source that still lists the old name
- [ ] 1.3 Make a folder for a new collection only when a post goes into it; test with a collection of filed posts
- [ ] 1.4 Add an import to the stored undo steps; test that undoing after an import equals importing after the undo, also with a reused folder id
- [ ] 1.5 Write ADR 11 and its index entry, update ADR 9 where it describes placements, README and changelog; `openspec validate --strict` passes

## 2. Plan and apply without AI

- [ ] 2.1 Add the `plans` table as version 4; test the upgrade from version 3 with waiting suggestions of both kinds
- [ ] 2.2 Check a plan: lost, doubled and unknown folders, circles, equal names, depth, limits; one test per fault
- [ ] 2.3 Compute the new tree from plan and choices; tests for merge, nest, rename, split, unpack, unticked folder, unticked post and drift
- [ ] 2.4 Apply it in one step after a backup; tests that no post loses its last folder, links follow, one Undo restores all, a failed backup changes nothing
- [ ] 2.5 Import after a tidy: run every import scenario of `folder-tree` and `post-library` on a tidied library, in both formats

## 3. Ask Claude

- [ ] 3.1 Describe the folders for the plan; test sizes, hashtags, captions and the cut for large trees
- [ ] 3.2 Request the plan, check it, ask once for a correction; tests with a stand-in for a good, a corrected and a twice wrong answer
- [ ] 3.3 Sort posts of folders marked for it in stored batches, with stop and continue; test that continuing sends only what is missing
- [ ] 3.4 Let AI file and move posts placed by hand; remove the old checks and single folder merges with their tests

## 4. Screens

- [ ] 4.1 Start dialog with two choices, upper bound of requests and note; check wording and focus in the browser
- [ ] 4.2 Sidebar row for progress, ready, failure and new posts to sort, announced as status; check that typing keeps its focus when a plan is ready
- [ ] 4.3 Review with both trees, summary, ticks, names and marks; check with 400 posts and 52 folders in light, dark, plain and bordered
- [ ] 4.4 Keyboard and roles of the trees; check that Apply is under 10 Tab presses away, Enter after opening does nothing, and run VoiceOver once
- [ ] 4.5 Narrow window and 200% zoom without sideways scrolling; check at 1240, 860 and 400px
- [ ] 4.6 Undo in the sidebar and "Bring back" after discarding; check after a reload
- [ ] 4.7 Group the review of filed posts by folder; check with 80 suggestions
- [ ] 4.8 Update `DESIGN.md`, `app/README.md` and the changelog; check that no text says "group" where it means folder

## 5. Runbooks

- [ ] 5.1 Tidy the folders of runbooks with their area and topic links; test that a new runbook lands in the tidied folder
- [ ] 5.2 Offer the button in Runbooks; check a whole run in the browser with made-up runbooks

## 6. Trial

- [ ] 6.1 Tidy a copy of the owner's library with the real Claude, after the owner's yes; report folders before and after, requests and misplaced posts in a sample of 50, without names of folders in the repository
- [ ] 6.2 On that copy import a newer export in both formats and undo; compare the number of posts and folders with what is expected
- [ ] 6.3 Repeat the audit in design.md on the finished screens; no finding of severity 3 or higher is left
