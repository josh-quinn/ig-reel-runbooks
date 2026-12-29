# Proposal

## Why

"Ask AI" gathers posts that belong together, but putting them in a folder then means finding and selecting each of them again.

## What Changes

- The owner can ask in words to put posts in a folder: a new one or one that is there, with the posts of the conversation or others.
- The answer shows the folder and the posts. The owner can untick some, and one button makes the change.
- One Undo takes it back. A question on its own still changes nothing.

## Capabilities

### New Capabilities

- `ask-to-file`: folder changes that the owner asks for in words

### Modified Capabilities

None.

## Impact

- `app/src/asking.rs` and `db.rs`, one route in `server.rs`, `app/web/asking.js`, and the stand-in server of the demo.
- Answers are stored with the proposed change. Conversations from before stay readable. No new dependency.
