# Proposal

## Why

Folders show one place for each item. They do not show that two saved items are about the same tool, subject or song when they are in
different folders.

## What Changes

- The panel of an open post or runbook lists up to five related items, each with the reason.
- A related item opens in the panel. In Runbooks, a post without a runbook opens in Posts.
- An item with too little in common with any other shows no list.

## Capabilities

### New Capabilities

- `item-connections`: which saved items are connected and why, and how the owner goes from one to the next

### Modified Capabilities

None.

## Impact

- New module `app/src/related.rs`, `GET /api/related/<post>`, a section in the panels of `app/web/`.
- No new dependency, no table, no AI and no request.
