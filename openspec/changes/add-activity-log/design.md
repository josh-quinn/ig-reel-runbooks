# Design

## Context

Answers, plans and updates each keep their own data. Failures, stops, undo and what a run used were only in memory. See proposal.md for the
reason.

## Goals / Non-Goals

**Goals:** one list that is written at the place where the work ends.

**Non-Goals:** work started in the terminal, messages about wrong input, money, removing single entries, undoing from the list.

## Decisions

- **One table with a title in words.** The page needs no knowledge of the work behind it. The kind is for filters and totals.
- **The title names the work, and a flag says that it failed.** So one title fits every ending.
- **Post and question by id, without a foreign key.** The text comes from their own tables when the page is shown, so deleting them takes it away
  everywhere, while the fact that something happened stays.
- **Folder changes are recorded in the transaction of the change.** All of them go through one place, which is also where undo is kept.
- **A plan and a run of runbooks record what they added.** Their own counts go on across several runs.
- **Undo and this list stay separate.** Undo keeps states to go back to and at most 20 of them.

## Risks / Trade-offs

- [The table grows] -> an entry is a few hundred bytes; `activity_days` removes old ones.
- [Terminal work is missing] -> the readme says so.
