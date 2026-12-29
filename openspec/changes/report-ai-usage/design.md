# Design

## Context

Claude Code ends each reply with `usage` and `modelUsage`. Tried with version 2.1.358: `usage.input_tokens` was 2 while 3,553 tokens went to
the cache, and no field names the effort.

## Goals / Non-Goals

**Goals:** one place that counts, so that no kind of AI work is left out.

**Non-Goals:** amounts of money. A subscription has no bill for each request.

## Decisions

**Tokens in are the sum of new, cached and cache-writing tokens from `modelUsage`.** The alternative, `usage.input_tokens`, leaves out nearly
all of them. `modelUsage` also names the full model where the settings only hold a short name.

**The app always passes the effort and reports what it passed.** The alternative, leaving it to Claude Code, gives nothing to report. An
environment variable that would win over it is removed for the request.

**A `Claude` value stands for one piece of work and adds up its requests.** The alternative, returning the use beside each answer, would
have to be passed through every step of a plan.

**The use is stored as JSON beside the answer or plan.** The alternative, a table of its own, needs links to three kinds of owners and has to
be cleaned up with them.

## Risks / Trade-offs

- [A later Claude Code changes these fields] → The app then says that nothing was reported, and the work itself goes on.
- [A model lacks the level that was set] → Claude Code uses the nearest lower one, and the report names the level that was set.

## Migration Plan

Version 8 of the app's tables adds one column to three tables. The database is backed up first. To go back, put the backup in place.
