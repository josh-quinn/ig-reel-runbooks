# 0012. Serve the library over MCP, for reading only and without a dependency

- **Status**: Accepted
- **Date**: 2026-12-29
- **Spec**: [serve-library-over-mcp](../../openspec/changes/serve-library-over-mcp/proposal.md)

## Context

AI tools on the owner's machine cannot look anything up in the library. Most of them speak the Model Context Protocol (MCP). Its version of
2026-07-28 dropped the handshake that all versions before had, and clients of both kinds are in use. The library holds text written by
strangers, which can try to steer an AI. The project keeps to the standard library unless a decision says otherwise.

## Decision

We will add the command `reel-runbooks mcp`. It speaks MCP on stdin and stdout, answers both forms of the protocol, offers four tools that
read, and opens the database for reading only. It is written with the standard library. Reading the library is one module, the protocol
another.

## Consequences

- Any tool that can start a local MCP server can use the library, with nothing to install.
- The names of the tools and their arguments are an interface now. Changing them breaks the habits and permissions of others.
- We follow changes of the protocol ourselves. Only tools are offered, so that is a small part of it.
- A tool that writes would need a new decision, because a caption could then change the library.

## Alternatives considered

- **The official Python package**: follows the protocol for us, but brings a web server and data validation for a program that reads lines.
  The split into two modules keeps this open.
- **A server in the app**: the app would have to run, and its port would need a login.
- **JSON output of `reel-runbooks search` and a skill**: smaller, but only for tools that may run commands.
