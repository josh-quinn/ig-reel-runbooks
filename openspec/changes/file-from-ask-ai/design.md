# Design

## Context

A question is two requests to Claude without tools: one for search words, one for the answer. Captions are written by strangers and are
part of the second request. See proposal.md for why.

## Goals / Non-Goals

**Goals:** folder changes in words, with the same guarantees as other folder changes.

**Non-Goals:** renaming, merging, moving or deleting folders in words. The answer says that the sidebar does that.

## Decisions

**Claude proposes and the owner applies.** The alternative, applying at once with Undo afterwards, would let a misread sentence or an
instruction in a caption change the library unseen. The proposal costs one press.

**The first request also says whether the question asks for a folder.** It reads the question, not the captions. Only then does the second
request have a place for changes in its answer. The alternative, always allowing changes, would leave that to the text of posts.

**Up to 120 items are offered for a folder, with less text of each, instead of 45.** For an answer the best few are enough; a folder should
hold all that fit. More items would make the request slower.

**Earlier answers are given with the row numbers of their items.** The text alone does not tell which post "the second one" is.

**A proposed folder is stored by its path, and what is done is read from the library.** The alternative, storing that it was applied, is wrong
after Undo. A number could belong to another folder later.

## Risks / Trade-offs

- [A folder is renamed after it was proposed] → The proposal offers the old name as a new folder, and says that it is new.
- [More than 120 items fit] → The proposal says that there can be more.
