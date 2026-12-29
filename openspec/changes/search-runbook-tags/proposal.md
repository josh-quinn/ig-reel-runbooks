# Proposal

## Why

The search box does not look at the tags and topics of runbooks, so a word that is visible on a row can find nothing. The tags
on the page look like buttons but do nothing.

## What Changes

- **The search box finds runbooks by tag and topic**, together with the title and text it searches now.
- **Tags can be clicked**, in the list, the panel and the full view. A click shows the runbooks with that tag.
- The Tag filter shows the same choice, so there is one place to see it and to clear it.
- Tags are real buttons: they work with the keyboard and say what they do.

## Capabilities

### New Capabilities

None.

### Modified Capabilities

- `runbook-library`: what the search covers, and tags as a way to filter

## Impact

- `app/src/runbooks.rs` for the search, `app/web/runbooks.js` for the tags. Tags and topics have tables of their own already.
- The full-text table belongs to `reel-runbooks`. Searching the tag tables beside it avoids a change to that table.
