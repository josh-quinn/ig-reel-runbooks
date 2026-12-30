# Design

## Context

See proposal.md for the reason and ADR 0013 for the decision to contact Instagram. The server answers one request after the other, and
the page may load only from the app itself.

## Goals / Non-Goals

**Goals:** a start without a wait, little code, no state on disk.

**Non-Goals:** offline playing, playing outside an open post, better quality than the single file with sound, a player of our own design.

## Decisions

- **The single file, not the separate streams of picture and sound.** The browser plays it by itself. The separate streams have better
  quality but need a player in JavaScript.
- **The app passes the bytes on.** The page keeps its strict rule to load only from the app, and the addresses never leave the app.
- **Each lookup and file has its own thread.** The rest of the page keeps the single thread and its one database connection.
- **The beginning is in memory before the press.** A lookup takes about 2 seconds and the first bytes up to one more, so only work done
  before the press makes the start immediate. 512 KB hold a few seconds, in which the browser asks for the rest.
- **The page names the posts, the server keeps the queue.** Each list replaces the one before, so nothing is got ready for posts that are gone.
- **At most 2 MB for each request.** A browser has six connections for a page, and a paused video would hold one. With pieces the browser
  asks again when it needs more.
- **A list that the browser scrolls.** Swiping, a trackpad and touch work without code for them.

## Risks / Trade-offs

- [Instagram limits lookups] -> three at a time, half an hour of rest after a refusal, a setting, and Instagram's player as the way out.
- [An address ends early] -> it is looked up again, once.
- [Instagram closes a slow connection] -> the app goes on from the same place.
- [A lookup names a host that is not Instagram's] -> such an address is dropped.
