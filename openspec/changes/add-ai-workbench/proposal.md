# Proposal

## Why

Search finds words. It cannot answer a question about the whole library, although finding something again or planning with it is
often why a post was saved.

## What Changes

- **Ask AI**, beside the search box: the owner asks in plain words and Claude answers from the saved posts and runbooks.
- An answer shows the posts it used as cards that open in place. It marks what does not come from the library.
- When the library holds too little about a subject, the answer says so.
- Follow-up questions continue the conversation. Conversations are kept, can be opened again and can be deleted.
- Asking changes nothing in the library.

## Capabilities

### New Capabilities

- `ai-workbench`: asking the library in plain words, answers with sources, and conversations

### Modified Capabilities

None.

## Impact

- A new module beside `app/src/ai.rs`, one new table, a new view in `app/web/`.
- Each question is two requests to the owner's own Claude Code, which runs without tools as before.
- README and SECURITY say what is sent.
