# Design

## Context

An undo step holds the folders, links and placements before a change, and the suggestions that the change used up. Undo restores it and
deletes the step. An import adds its posts to every stored step.

## Goals / Non-Goals

**Goals:** Redo with the same guarantees as Undo, from the same code.

**Non-Goals:** choosing a step out of order.

## Decisions

**Redo steps live in the table of undo steps, with a mark.** Everything that keeps undo steps right, such as an import or the choice of an
unused folder number, then covers redo steps too. The alternative, a table of its own, would need all of that twice.

**Going back and going forward are one function.** It stores the present state as a step of the other kind, then restores the wanted
step. The alternative, recording each change and running it again, would need a second form of every edit. A step also names the
suggestions that its restoring takes away, each with its post, because the database gives a free number out again.

**A step of a tidy holds the plan it applied.** Redo marks a waiting plan as applied only if it is still that plan. The alternative, going by the section
alone, would mark a newer plan as applied before its review.

## Risks / Trade-offs

- [Steps are whole copies] → Undo and Redo together hold at most 20 steps, because a step only changes its kind.

## Migration Plan

Version 7 of the app's tables adds the mark. Existing undo steps stay. The database is backed up first, as in earlier upgrades. To go back, put
the backup in place, because an older app refuses the new version.
