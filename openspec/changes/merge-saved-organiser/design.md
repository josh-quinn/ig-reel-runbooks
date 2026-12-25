# Design

## Context

See proposal.md for the reasons. What the merge has to deal with, as found on 25 December 2026:

| Fact | Consequence |
|---|---|
| Local `main` (76 commits) and the public `main` on GitHub (17) share no commit. Local `main` is the private history from before the release | The merge starts from `origin/main`. Local `main` is never pushed |
| Public `main` takes pull requests only, and has lint, templates and docs that local `main` lacks | Work happens on a branch from `origin/main` |
| Three local commits are not public: the OpenSpec rule in `AGENTS.md`, the caption repair, and fetching named reels | They go first. Only the last conflicts, in `fetch.py` |
| `reel-runbooks` is an editable install that runs from this checkout, and the app calls it | Switching the branch switches the owner's tool. Do it only when the branch has those three commits |
| Both repositories number their ADRs from 1 | The app's five become 5 to 9 |
| `make check` fails on a vulnerability in pillow (CVE-2026-137940) that had no fixed version | CI would block the pull request |

## Goals / Non-Goals

**Goals:** one checkout, one install, one release; the owner's library, folders and settings keep working on the day of the switch.

**Non-Goals:**
- One language. The app stays Rust and the pipeline Python (the app's ADR 3): each part works, and a rewrite gains the owner nothing.
- A signed or prebuilt app. Installing builds it from source, which takes a few minutes once.
- Collections from Instagram's official data download, and pictures for it (see Risks).
- The open stages of `add-folders-and-runbooks`. They move along and stay open.
- Publishing. Pushing, the pull request, the merge on GitHub and the release each need the owner's yes.

## Decisions

**The app's history arrives as one commit.** Its planning files name a private script, and what is published cannot be taken back. The first
public release was made the same way. The old repository stays on this machine as the archive. The alternative, `git subtree add` with
all 23 commits, gives a better `git blame` and can only be chosen before the first push.

**Layout: the crate goes to `app/`, Python stays in `src/`.** Its ADRs join `docs/adr/`, its OpenSpec changes join `openspec/changes/`, and
`DESIGN.md` stays with the crate. The Stitch downloads in `.stitch/` stay behind; `DESIGN.md` holds what was taken from them. A Cargo
workspace or a `python/` folder would move files without a gain.

**`reel-runbooks` stays the one command, and the app is its own program `reel-runbooks-app`.** `reel-runbooks app` replaces itself with it, so
Ctrl+C and exit codes work as if it had been started directly. The alternative, a Rust front that passes commands on to Python, would
break the skill and every documented command if anything in it went wrong.

**`import` runs both imports, tool first.** The app hands single reels to `reel-runbooks import` when it makes a runbook. That call gets
`--reels-only`, so the two programs cannot call each other in a circle.

**Two settings files in one folder.** `config.yaml` stays the tool's and `app.yaml` is the app's. One shared file would need both programs to
write the same defaults, and neither may rewrite it. The app already finds the database through `config.yaml`; its own fallback
`stash.db` goes. The old folder was never public, so there is no code to read it: the owner's file is moved by hand, once.

**Posts that only a collection lists are read from the collection's file.** Each entry there has the same shape as in `saved_posts.json`. The
importer reads them after the saved list, which wins when both have a post.

**The site goes completely.** `site.py`, `markdown.py` and `web/` have no other user. `check` reports a leftover `site/` once, because it would
otherwise name every page in it. The tool does not delete the folder: it never deletes what it no longer owns.

**CI and `make check` gain the crate:** `cargo fmt --check`, `clippy -D warnings`, tests and `cargo audit`. Dependabot watches Cargo.

**pillow.** Take the fixed version if there is one by then. If not, ignore this one id, with the reason and a date to look again in
`docs/SECURITY-TESTING.md`.

**ADR 10** records the merge, the end of the site and the layout. It says which part of ADR 2 no longer holds; ADR 2 itself stays as it is.

## Risks / Trade-offs

- [Private things reach the public repository] → One commit instead of the history; the mentions of the private script become "the owner's
  export program" before it is made; `gitleaks`, and a search for names, paths and folder names, before asking to push. The ignore
  rule for the private folder goes into `.git/info/exclude`, not into `.gitignore`.
- [The owner's app stops working on the day of the switch] → The old checkout and program stay until the new one has been checked. The
  database format does not change, so going back means starting the old program.
- [For other people the app is plain at first] Instagram's official download has no pictures and lists collections in another form. →
  The README says so. Reading that form is a change of its own.
- [Rust makes the install longer] → The script installs Rust only when it is missing and says that the build takes a few minutes.
- [Specs that change were never archived] `reel-store`, `reel-notes` and `add-saved-organiser` hold the requirements modified here. → Archive
  them before this change, in that order.

## Migration Plan

1. Branch from `origin/main`, three commits, then the app, then each change as its own commit with `make check` green.
2. The owner's machine: back up the database, move `saved-organiser/config.yaml` to `reel-runbooks/app.yaml`, install, start, compare counts
   of posts, folders and runbooks with the old app, one update, one runbook. Then delete `<kb>/site/`.
3. With a yes for each: push the branch and open the pull request, merge, tag and release 1.0.0.

**Back:** start the old program. It reads its old settings folder, which stays until the owner says otherwise.
