# Design

## Context

The app reads the tables of `reel-runbooks` and must not change them. The Tag filter of the page covers tags and topics together.

## Goals / Non-Goals

**Goals:** one search box that finds what the page shows.

**Non-Goals:** changing the search of the command.

## Decisions

**Each word is looked up in the full text or in the tags.** A runbook is found when every word is in one of them. Asking for all words in one
of the two would miss "docker tutorial" when only "tutorial" is a tag.

**A chosen tag replaces folder, search and filters.** Adding it to them often gives an empty list, and the reason would not be plain.
The alternative, adding it, stays possible with the filters.

**Tags in rows are left out of the tab order.** Four more stops on each of some hundred rows would make the list hard to walk through. The
panel, the full view and the filter offer the same with the keyboard.

## Risks / Trade-offs

- [A word is looked up three times] → The tag tables are small, and the list is only read when the search text changes.
