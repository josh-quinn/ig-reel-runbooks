# 0013. Play posts by passing them on from memory

- **Status**: Accepted
- **Date**: 2026-12-30
- **Spec**: [play-media-in-place](../../openspec/changes/play-media-in-place/proposal.md)

## Context

Until now the app never contacted Instagram. A press on "Play video" loaded Instagram's own player, which took about 1.5 seconds, needed a
second press and looked different from the app. The owner wants posts to play at once in the place of their picture, and wants no videos on
disk. On 2026-12-30 `yt-dlp` found the files of 5 out of 5 public videos and of public carousels without a login, in 2 to 6 seconds. Each
video had a single file with its sound. The addresses end after about two days.

## Decision

The app will look up a post with `yt-dlp`, without a login or cookies as in [0003](0003-download-reels-without-an-instagram-login.md), and
pass its files on to the page with `curl` while they play. Nothing is written to disk: the addresses stay in memory, and the browser is told
not to store the files. Only files at Instagram's own hosts are fetched, and only for posts in the library.

A lookup takes seconds, so it cannot wait for the press. The app gets the posts on screen and the next screenful ready while the owner looks
at them: it looks them up, three at a time, and keeps the first 512 KB of each first file in memory, for 128 files at most. Scrolling on
drops what was not begun. After Instagram refuses because of too many requests, the app asks nothing for half an hour. `media_ahead: no`
waits for the press. A post that the app cannot get plays in Instagram's own player, as before.

## Consequences

- A video on screen starts within a tenth of a second. Right after opening the app or scrolling far, it can still take a few seconds.
- Instagram sees which posts are on screen, not only which are played, unless `media_ahead` is `no`.
- Browsing costs data: up to half a megabyte for each post that comes on screen.
- Instagram's terms restrict automated access. This is for the owner's own viewing of public posts, like 0003, and each owner has to decide
  whether to use it. An empty `media_command` turns it off.
- A change at Instagram can break the lookup until `yt-dlp` is updated. The app then falls back to Instagram's player.
- Making runbooks uses the same access, so browsing very many posts in a short time can get in its way. How many lookups Instagram allows
  is not known. More than a hundred in one evening were not refused.

## Alternatives considered

- **Instagram's player, loaded early behind the picture**: no lookup, but it still needs its own press, has no controls of ours and loads
  Instagram's scripts for every post that is opened.
- **Send the addresses to the page**: less work for the app, but the page would have to be allowed to load from Instagram's hosts.
- **An HTTPS library**: `curl` is part of macOS, so a dependency brings nothing yet.
- **Store the videos**: plays offline, but the owner does not want videos on disk.
