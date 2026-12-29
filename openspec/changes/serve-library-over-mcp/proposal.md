# Proposal

## Why

The runbooks and saved posts can only be used inside the app. AI tools on the same machine, such as Claude Code, cannot look anything up in
them while they help with other work.

## What Changes

- A command `reel-runbooks mcp` gives AI tools on this machine four tools: search, read one item in pages, list folders, list tags.
- It only reads, and it opens no network port: the AI tool starts it.
- The README shows how to add it to Claude Code, and says what then goes to the AI behind a tool.

## Capabilities

### New Capabilities

- `library-mcp-server`: what AI tools on this machine can read from the library, and what they cannot do

### Modified Capabilities

None.

## Impact

- Two new modules in `src/reel_runbooks/`, one command in `cli.py`, and a decision record (0012). No new dependency.
- The names of the tools become an interface that others rely on.
