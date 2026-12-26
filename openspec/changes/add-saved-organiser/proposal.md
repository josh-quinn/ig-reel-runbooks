## Why

Saved posts pile up in overlapping folders and many are in none. Instagram offers no good way to browse, regroup or act
on them. This is separate from the runbooks: it covers every post, photos included. The app is built for the export
format, not for any particular set of posts.

## What Changes

- New local web app, in its own repository, with a Rust backend and a plain HTML, CSS and JavaScript front end.
- Browse all saved posts in a grid or a list, with a view switch, search, filters and groups.
- Reorganise by hand: move, add and remove posts in groups; create, rename and merge groups.
- AI proposes regrouping; nothing changes until the owner applies it.
- Run a preset or free-text AI prompt on a post (runbook, recipe, summary) and keep the result with the post.
- Show each post's comments and include them in AI prompts.
- Look: `DESIGN.md` ("Stark Minimal"), light and dark with a switch.

## Capabilities

### New Capabilities

- `post-library`: import the export, keep thumbnails, browse, search and filter in grid and list views.
- `post-grouping`: manual grouping and AI-proposed regrouping.
- `post-prompts`: run AI prompts on a post and keep the results.

### Modified Capabilities

None.

## Impact

- First Rust code in a Python repository; new Rust dependencies.
- Input is one export folder as written by the owner's export program. The app has no code or build dependency on it.
- AI features send captions, hashtags, creator names, folder names and transcripts to Claude through the `claude` CLI.
- Not in this change: fetching anything from Instagram, any write to Instagram, phone layout.
