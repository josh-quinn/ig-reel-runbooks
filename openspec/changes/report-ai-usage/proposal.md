# Proposal

## Why

The app runs AI on the owner's own Claude account but never says which model it used or how much. The owner cannot tell a cheap question
from an expensive one.

## What Changes

- Every AI answer shows the model, the effort and the tokens in and out: questions to the library, prompts on a post, fuller runbooks.
- So does other AI work when it ends: plans for folders, filing posts, and runs that make runbooks.
- A setting `ai_effort` says how hard Claude thinks. The default is the level that was used until now.

## Capabilities

### New Capabilities

- `ai-usage`: what the app reports about the AI work it runs

### Modified Capabilities

None.

## Impact

- The requests to Claude Code get a module of their own, `app/src/claude.rs`. The app's tables get a new version.
- The pages for answers, plans, suggestions and runbooks in `app/web/`, and the stand-in server of the demo.
- No new dependency.
