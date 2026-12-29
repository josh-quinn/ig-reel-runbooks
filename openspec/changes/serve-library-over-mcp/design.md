# Design

## Context

The app and the command share one SQLite file. The app's tables hold all posts, those of the command hold the runbooks, and either can be
missing. Decision record 0012 says why there is a server and why it has no dependency.

## Goals / Non-Goals

**Goals:** a small set of tools that any client can use, with answers that fit in its context.

**Non-Goals:** tools that write, resources and prompts of the protocol, a server on the network.

## Decisions

**Items that hold some of the words are found too, those with the most words first.** The alternative, asking for all words as the search box
does, gives a model that sends six words an empty answer.

**The database is opened for each call, for reading only.** The alternative, one open connection, would keep an old file open after the
library was moved or restored.

**A mistake in the arguments is an answer of the tool.** The model reads it and corrects itself. The alternative, an error of the protocol,
often does not reach the model.

**The newer form is recognised by the version in a request, the older one by its absence.** The alternative, keeping what the client said
first, needs a state that the newer form no longer has.

**All folders can be read.** Leaving some out was considered. It needs a setting and a rule for items in two folders, and nobody asked for it.

## Risks / Trade-offs

- [A caption steers the AI that reads it] → No tool writes, and the README warns about sessions that can send data out.
- [The app changes its tables] → One test runs the server on a database that the app made.
