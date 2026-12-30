# Design

## Context

Runbooks have tags, titles and summaries. Posts have a caption and hashtags, and many have little of either. See proposal.md for the reason.

## Goals / Non-Goals

**Goals:** few and right connections with a reason that the owner can check.

**Non-Goals:** long lists, and connections without a reason.

## Decisions

- **Shared words, weighted by how rare they are.** The words come from the caption, hashtags, tags, title, summary and overview. The
  owner can check each reason by reading both items.
- **Rare is also counted by creator.** Some creators put the same hashtags under everything, which would connect all their posts.
- **At least two words, and a lowest score.** The owner marked 106 pairs from an earlier version: 84 % were useful, but only 5 of 9 with one shared
  word. With both limits and a longer list of filler words, 65 of the 71 marked pairs that are left are useful. The limits were chosen on those
  same pairs, so the real share can be lower.
- **Worked out when a post opens, without a table.** It takes about 45 ms for 1,800 posts and is always up to date. The page asks for it apart from
  the post, so that the post does not wait.

## Risks / Trade-offs

- [Two items about one subject in different words or languages are not found] -> accepted; a wrong connection costs more than a missing one.
- [The time grows with the library] -> the list comes later, the post does not.
