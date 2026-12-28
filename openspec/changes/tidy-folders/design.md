# Design

## Context

See proposal.md for the reasons. What the code does today:

- A suggestion is a row in `proposals`: one post into one folder path, or one whole folder into another. Nothing can nest or remove.
- The planning request sees folder names and counts, and is told to prefer existing folders and to merge only what "clearly" means the
  same. Sorting may still answer with a folder that the same run merges away. Applying then makes that folder again: in a test with
  52 folders and 6 merges, 54 were left.
- A folder with one post placed by hand cannot be merged into another (`holds_owner_posts`).
- `folders` links a collection to a folder by id, and `imported` remembers each placement. Both survive renames, moves and merges.
- `edit()` stores groups, links and placements before each change, so one step can undo any number of changes. An import deletes these
  steps, because restoring an old one would drop what was just imported.

### Import, tested with made-up exports in both formats after a merge and a move

| Case | Today |
|---|---|
| New post of a merged collection, from the update program or Instagram's download | Goes to the merged folder |
| Post that was moved elsewhere | Stays there |
| Filed post that joins another collection | Gets a second folder |
| Collection renamed, Instagram's download (no ids) | The old folder comes back with all its posts, now twice in the library |
| Undo after the import | Gone |

### Audit of the present screens

Walked with 400 made-up posts, 52 folders and a stand-in for Claude, in a wide window; contrast measured in light and dark; checked against Nielsen's
heuristics and WCAG 2.2 AA. Severity runs from 1 (cosmetic) to 4 (must fix). Not tested: a real screen reader and a narrow window.

| # | Severity | Finding | Principle | Answer in this change |
|---|---|---|---|---|
| 1 | 4 | 217 single changes in one 512px list, 13 screens long. The result cannot be seen anywhere | Recognition over recall, chunking | Trees before and after, grouped by top-level folder |
| 2 | 3 | The review opens by itself, takes the focus and puts it on "Apply selected (217)". Enter while typing applies everything | Error prevention, user control | A "Review" row in the sidebar; focus on the heading |
| 3 | 3 | Closing the review forgets every unticked box | User control, memory | Choices are stored |
| 4 | 3 | Undo is shown for 10 seconds, then only as Cmd+Z that nothing mentions | Visibility, WCAG 2.2.1 | Undo in the sidebar |
| 5 | 3 | An error, such as a usage limit, disappears after 7 seconds and leaves no trace | Error recovery | The reason stays, with Continue |
| 6 | 3 | 438 tab stops in the review | WCAG 2.4.3, efficiency | One tab stop per tree, arrow keys inside |
| 7 | 2 | "Whole folder and its posts" does not say how many posts, or how many folders remain | Visibility of status | Numbers on every folder and in the summary |
| 8 | 2 | "Dismiss all" throws away a paid run without a message or a way back | User control | Message with "Bring back" |
| 9 | 2 | "Step 2 of 11" says nothing about the work, and progress is not announced | Real-world words, WCAG 4.1.3 | Steps in words, in a status region |
| 10 | 2 | Groups, folders and suggestions are three words for two things; the button promises more than it does | Consistency | "Folder" everywhere, and buttons named after the result |
| 11 | 1 | The sidebar cuts off "AI suggestions (2..." | Visibility | Shorter text on two lines |

Good and kept: nothing moves before approval, Undo restores everything, requests are shown first, checkboxes have a 24px target, and
all measured text has at least 4.8:1 contrast in both modes.

## Goals / Non-Goals

**Goals:** a tree a stranger could follow; a review that takes minutes for a library of thousands; imports that never notice.

**Non-Goals:**
- Tidying without review, or by itself after an import.
- Dragging inside the review. Untick, rename, apply, then drag in the sidebar as usual.
- Choosing cheaper models (tasks 3.1 to 3.4 of `add-folders-and-runbooks`).
- An ICM workspace (the `icm-architect` skill). It arranges instructions and numbered steps for agents, not topics for a reader. Four of
  its rules are used here: take stock first, one job per folder, no catch-all, approve the map before anything moves.

## Decisions

**A plan is a target tree plus one home for every folder, not a list of operations.** The answer has two parts:

```
tree:    [{key, name, parent}]              the folders as they should be
folders: [{id, to: key, sort: [key, ...]}]  every existing folder, exactly once
```

Merging is two folders with the same `to`, nesting is a `parent`, renaming a different `name`, and an emptied folder is one whose posts
went elsewhere. With `sort`, the posts of that folder are placed one by one in the listed folders, and what fits none goes to `to`.
Splitting and unpacking are therefore the same thing. One check covers all: each id once, each key known, no circle, no name twice under
one parent. Alternative: a list of merges, moves and renames. Rejected because their order matters, two can contradict each other, and a
forgotten folder is not noticed.

**Code describes the folders, AI plans, code checks.** Per folder the request holds id, path, number of posts, how many the owner placed,
the eight most common hashtags and five short captions. That is one request of roughly 150 tokens per folder instead of one request per
40 posts. Hard faults (a lost folder, a circle) and missed limits (more than 12 at the top, fewer than 4 posts) go back once, as a list.
After that a hard fault ends the run and a missed limit is shown.

**Only folders with `sort` cost requests per post.** They go in batches of 40 as today, with only the listed folders to choose from. The
start dialog shows the upper bound: two for the plan and one per 40 posts.

**The existing folder keeps its id where it can.** For each folder of the new tree, the largest one that goes there is renamed and moved;
the others merge into it. Links, icons and an open page keep working, and Undo has less to restore.

**One table `plans`, one row per section.** It holds the plan, the finished batches, the choices and names of the owner, and the state
(planning, ready, failed, discarded). It refers to folders and posts by id, so drift is resolved when it is shown and when it is
applied. Suggestions that merge folders are dropped from `proposals` in the upgrade; the ones for posts stay.

**The new tree is always computed from plan and choices, in one function in Rust.** The review shows its result and applying writes it, so
what was shown is what happens. An unticked folder keeps its parent; a parent that would go stays while it holds one.

**AI may move posts placed by hand.** `owner` stays recorded with the placement while a post only travels with its folder, and is what
the review marks. The checks in `suggest`, `apply` and `open_to_suggestions` go.

**Instagram decides which posts come in, the app decides where they live (ADR 11).** An import places a post only if it had no folder when
the import began. `imported` is still written for each entry, so the request to the update program does not change. The cost: adding a
filed post to a collection on Instagram no longer moves it here. Alternative: file it a second time. Rejected because after a tidy most
posts sit in folders that match no collection, and each import would bring the old ones back.

**A renamed collection is recognised by its posts.** Only without an id, only against known collections missing from the source, and only if
they share more than half of the posts recorded for the known one and more than half of the library's posts in the unknown one. The best
match wins and a tie counts as none.

**An import adds itself to the stored undo steps instead of deleting them.** For each step it adds the new links and the placements, using
the folder that the link feeds in that step. A new folder gets an id that no step uses, because SQLite gives freed ids out again.

**New posts of a split folder wait in it.** They are placed as `new` when their folder has folders inside. The sidebar counts these and offers
to sort them, as a normal run over only those posts. Any other edit of the post clears the mark. Alternative: sort them during the
import. Rejected because an import sends nothing to Claude today and should not start to.

**Backup.** Before applying, the database is copied to one file beside it, replaced by the next tidy. Undo is the normal way back; the
copy is for a fault in the app itself.

**The review is a full view, like reading a runbook.** On top a line such as "52 folders become 24, 9 of them at the top level. 31 posts are
sorted one by one." Below, two trees:

```
Now                    After
  Hikes        12      [x] Outdoors              33
  Hiking things 1          [x] Hiking            13   from Hikes, Hiking things
  Surf         20          [x] Surf              20   moved in
  Code        200      [x] Tech                 200
                           [x] Code             200   split, 5 placed by you
                               [x] AI agents    110   new
                               [x] Open source   70   new
[Discard]                              [Apply: 52 folders become 24]
```

Both are ARIA trees with one tab stop each. In the right one the arrow keys move, Space ticks, F2 or a double-click renames, and Right
opens a folder down to the sorted posts. Choosing a folder in one tree marks its counterpart in the other. Origins are words ("from",
"new", "split"), so colour is never needed. Below 1240px only the new tree is shown.

**Wording.** The button becomes "Tidy folders". Its dialog offers "Tidy all folders" and "File unsorted posts" (or the selected ones),
with one field for a note. Steps read "Reading your folders", "Planning the new folders", "Sorting posts, 2 of 5" and "Ready to review".

**Organizing one folder is a plan with a root.** It uses the same table, review, choices and Undo, with the folder it is about stored
beside the plan. Claude gets only that folder and those inside it, with more captions than usual, and answers with what should be inside.
The folder itself keeps its name, place and id. Folders outside are not in the plan, so the function that computes the new tree leaves
them as they are. A section still has one plan at a time: starting another says that it replaces the waiting one. Alternative: a plan
per folder. Rejected because two plans that touch the same folder would need rules for which one wins.

**The order is a number beside the folder, empty until the owner drags.** Folders with a number come first, in that order, then the others by
name. Dragging numbers all folders on that level. A folder that goes to another level any other way loses its number and joins the end.
A tidy keeps the numbers of folders that stay on their level. The upper and lower quarter of a row place a folder above or below it,
the middle puts it inside as before. "Move up" and "Move down" in the menu do the same without dragging (WCAG 2.5.7).

**One level for the first rows.** "All posts", "Unsorted" and "New folder" start where the names of top-level folders start, to the right of
the column for arrows.

**Top-level folders with folders inside hold no posts.** A number on such a folder that is larger than the sum of the folders under it
hides posts that nobody finds. Claude is asked to plan a place for every post, and code makes sure: when a folder's posts would stay
in such a folder, they are sorted among the folders inside it, without the choice to stay. Its collections stay linked to it, so new
posts wait there with the button to sort them. Nothing stops the owner from placing a post there by hand. Folders on other levels
keep the choice, because their loose posts are close to where people look. Alternative: a folder "Other" inside. Rejected as a
catch-all.

**The actions stand beside the number.** They took its place on hover and focus, so the selected folder lost its number after a click.

## Risks / Trade-offs

- [A tidy tree is a matter of taste] → Everything can be unticked or renamed, the note steers the plan, and one Undo takes it back.
- [The plan for a very large tree gets long] → Captions are cut to 100 characters and dropped first; above 300 folders only names, counts
  and hashtags are sent.
- [Captions are written by strangers and reach the plan] → As today: no tools, data marked as data. Names are checked for length and
  separators and are only ever shown as text.
- [Undo steps change during an import] → One function does it, tested against importing first and tidying afterwards.
- [Two collections that share most posts could be confused] → A tie is a new collection, which at worst makes one folder.
- [Running it twice could shuffle folders again] → The request says that the present tree is the starting point and to keep what is clear.

## Migration Plan

Version 4 of the app's tables adds `plans` and drops waiting folder merges, version 5 adds the order of folders and the folder a plan is
about, after the usual backup. An older app refuses the newer
database, so going back means restoring that backup. The first tidy is tried on a copy of the owner's library.
