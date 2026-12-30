# Tasks

## 1. Server

- [x] 1.1 Look up a post and keep its addresses in memory until they end; verify with tests for videos, silent videos, carousels, refusals and private posts
- [x] 1.2 Pass a file on in pieces, from any place; verify with tests for ranges, a closed connection, an ended address and foreign hosts
- [x] 1.3 Answer beside the page and only for its own page; verify with a slow lookup in a test
- [x] 1.4 Add `media_command` and `media_ahead`; verify with a test, and describe them in `app/README.md`
- [x] 1.5 Get posts ready in the background, the most wanted first; verify with tests for memory, the queue and double requests

## 2. Page

- [x] 2.1 Play videos and carousels in the place of the picture; verify in the browser with real posts
- [x] 2.2 Fall back to Instagram's player; verify in the browser with a post that cannot be looked up
- [x] 2.3 Describe it in the readmes, `SECURITY.md`, `DESIGN.md` and the changelog; verify that the text matches the page

- [x] 2.4 Name the posts on screen when scrolling stops; verify in the browser that a press starts a video within a tenth of a second

## 3. Whole

- [x] 3.1 Verify that `make check` and `openspec validate play-media-in-place --strict` pass
