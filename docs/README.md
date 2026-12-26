# reel-runbooks documentation

The [project README](../README.md) is the front page. This page is the short version of the basics.

## Install
Needs a Mac with Apple Silicon and [Homebrew](https://brew.sh). Clone the repository, run `./scripts/install.sh`, then
`reel-runbooks doctor` to confirm every tool is found. Details: [Quick start](../README.md#quick-start) and the
[requirements table](../README.md#requirements).

## Start and use
1. `reel-runbooks import path/to/saved_posts.json` records the reels from your Instagram export.
2. `reel-runbooks fetch --count 10` downloads and extracts the newest ones.
3. Ask Claude Code to write the notes (the `reel-runbooks` skill drives it), which `reel-runbooks assemble` checks and stores.
4. `reel-runbooks build` writes the notes and index pages. `reel-runbooks search <words>` finds a runbook.

Or do it all in the app: `reel-runbooks app`, then **Update** to upload the export and **Make runbooks**.

A step-by-step guide with a diagram is in [START-HERE.md](START-HERE.md). Every command and config key is listed in
[Commands](../README.md#commands) and [Config](../README.md#config). The design is in [design.md](design.md) and the
architecture decisions in [adr/](adr/).

## Use it securely
- The tool never logs in to Instagram, uses no cookies and performs no write actions.
- Speech to text and OCR run on your machine. Writing notes and the app's AI buttons send post text to Claude, through
  your own Claude Code.
- Keep your Instagram export in `data/`, which git ignores. Never commit exports, notes, transcripts, videos or the database.
- Read a command in a note before you run it. Notes are written from reels, and the tool checks their shape, not their truth.
- Report a vulnerability privately as described in [SECURITY.md](../SECURITY.md). The scans run on the code are in
  [SECURITY-TESTING.md](SECURITY-TESTING.md).
