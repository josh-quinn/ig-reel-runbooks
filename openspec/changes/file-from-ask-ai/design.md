# Design

## Context

A question is two requests to Claude without tools: one for search words, one for the answer. Captions are written by strangers and are
part of the second request. See proposal.md for why.

## Goals / Non-Goals

**Goals:** every folder change in words, with the same guarantees as those made by hand.

**Non-Goals:** editing or deleting posts, the order and the icons of folders.

## Decisions

**Claude proposes and the owner applies.** The alternative, applying at once with Undo afterwards, would let a misread sentence or an
instruction in a caption change the library unseen. The proposal costs one press.

**The first request also says whether the question asks for a folder.** It reads the question, not the captions. Only then does the second
request have a place for changes in its answer. The alternative, always allowing changes, would leave that to the text of posts.

**All that was found is read.** A highest number of items leaves out some that fit, and nobody can see which. What is left is the size of a
request: the best 45 are read with the start of their runbook and the others with 250 characters, which holds about 900 items. Above that,
Claude first goes through all of them in parts and picks. The alternative, less and less text of each, makes the choice worse as the library
grows.

**A proposal is a list of eight kinds of change, done in order as one step.** The alternative, a new tree for the whole library, is what
"Tidy folders" does; it says too much for "merge these two". Folders are named by the path they have before the first change, so that
Claude does not have to follow its own renames.

**Sorting takes posts out of the folder that is sorted, not out of all.** Claude names that folder. The alternative loses the places that a
post has elsewhere.

**An open wish gets the plan of "Tidy folders" instead of a list.** That plan checks its own answer and sorts each post in batches. The
owner starts it, because it takes many requests and replaces a waiting plan.

**Earlier answers are given with the row numbers of their items.** The text alone does not tell which post "the second one" is.

**A proposed folder is stored by its path, and what is done is read from the library.** The alternative, storing that it was applied, is wrong
after Undo. A number could belong to another folder later.

## Risks / Trade-offs

- [A folder is renamed after it was proposed] → The proposal offers the old name as a new folder, and says that it is new.
- [A question that needs the whole library takes long and many tokens] → The page shows how far it is, it can be stopped, and the answer
  says what it used.
- [The number of a folder that is gone goes to another one] → Numbers that an answer names are not used again.
