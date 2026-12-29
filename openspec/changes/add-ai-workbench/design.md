# Design

## Context

See proposal.md for why. The library has about 2,000 posts, most with only a caption, and full-text tables for posts and for runbooks.
The present search asks for every word, so a question in plain words finds nothing. The AI worker runs one job after another.

## Goals / Non-Goals

**Goals:** a good answer in well under a minute, sources that can be trusted, no new dependency.

**Non-Goals:** changing how the search box works. Asking only reads the library.

## Decisions

**Two requests with a local search between them.** The first request turns the question into search terms and picks folders that fit. The app
searches with them. The second request answers from the posts that were found. Sending all captions instead would be some
100,000 tokens for each question.

**Each term is searched by itself, and the ranks are added up.** Rare terms count more, and folders that fit add to the rank. The scores
of the two full-text tables cannot be compared, but ranks can. Terms of four letters or more match the start of a word.
Terms of several words also match as one word, as in hashtags.

**The answer comes in parts, each with the numbers of its sources.** The app drops numbers it did not give out and marks parts without
a source. Free text with marks inside would have to be parsed and could not be checked as well.

**A module of its own with its own thread, state and stop,** like updating and making runbooks. In the queue of the AI worker a question
would wait behind a tidy of many minutes, and its stop ends everything.

**One table, `questions`.** A row is a question with its answer as JSON; the first question gives a conversation its number. Only answered
questions are stored.

**A full view over the Posts section,** like the review of a plan. A source then opens in the panel that posts have already.

## Risks / Trade-offs

- [Terms miss a post that fits] → many terms, folders as a second way in, and four real questions tried on a copy of the library.
- [Captions are written by strangers and can hold instructions] → Claude runs without tools, sources are checked, and answers are shown as
  text without links.
- [A longer wait than for a search] → the posts found are shown as soon as they are there.

## Migration Plan

Version 6 of the app's tables adds `questions`. The database is backed up first, as in earlier upgrades. An older app refuses the
newer database; the backup is the way back.
