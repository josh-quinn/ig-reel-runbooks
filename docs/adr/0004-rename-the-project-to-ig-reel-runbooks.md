# 0004. Rename the project to ig-reel-runbooks

- **Status**: Accepted
- **Date**: 2026-12-19

## Context

The tool turns saved Instagram reels into mini runbooks, but it was named `reel-notes`. The owner
wants a name that says what it does and where the reels come from.

## Decision

We will use these names:

| Thing | Name |
|---|---|
| GitHub repository and distribution | `ig-reel-runbooks` |
| Python package | `reel_runbooks` |
| CLI command and agent skill | `reel-runbooks` |
| Config directory | `~/.config/jq-tools/reel-runbooks/` |
| Default database file | `<kb_path>/reel-runbooks.db` |
| Default work directory | `~/.local/share/reel-runbooks/work` |

GitHub redirects the old repository URL. Accepted ADRs and OpenSpec history keep the old name, because
they record what was true when they were written.

## Consequences

Existing installs must move their config directory, database file and work directory once; the code
does not read the old locations. Anyone with the old CLI installed must reinstall it.

## Alternatives considered

- Rename only the repository and docs. Rejected: the CLI, package and config would keep a name that
  matches nothing else.
- Read the old locations as a fallback. Rejected: it adds code that exists only for one user's
  one-time move.
