# Proposal

## Why

"Ask AI" gathers posts that belong together, but putting them in a folder then means finding and selecting each of them again. Merging,
splitting and renaming folders means a menu for each, and "Tidy folders" always plans anew. Words are more flexible than both.

## What Changes

- The owner can ask in words to put posts in a folder, move them or take them out, with the posts of the conversation or others.
- The owner can ask in words to make, rename, move, merge, split and delete folders, one or many at once.
- The answer lists the changes. The owner can untick any, down to a single post, and one button makes the rest as one step.
- One Undo takes it back. A question on its own still changes nothing.
- When the owner leaves the whole choice to Claude, the answer offers a plan with the review of "Tidy folders".
- An answer is written from everything that was found. There is no longer a highest number of posts.

## Capabilities

### New Capabilities

- `ask-to-file`: folder changes that the owner asks for in words

### Modified Capabilities

None.

## Impact

- `app/src/asking.rs`, `db.rs` and the new `changing.rs`, one route in `server.rs`, `app/web/asking.js`, and the stand-in server of the demo.
- Answers are stored with the proposed change. Conversations from before stay readable. No new dependency.
