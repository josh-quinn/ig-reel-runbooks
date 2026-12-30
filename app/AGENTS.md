# app/: rules for agents, on top of the root AGENTS.md
- Small commits, Conventional Commits, tests in the same commit, `make check` passes.
- Change OpenSpec artifacts only through the `openspec-*` skills or the `openspec` CLI.
- Never commit real exports, pictures, captions, comments or databases. Samples are made up.
- Tests use temporary directories. They never touch `~/.config`, the real data directory or the network.
- The app contacts Instagram only to play a post, without a login and without storing anything (ADR 0013). It listens on 127.0.0.1 only.
- A new dependency needs an ADR in `docs/adr/`.
- Look and feel: `DESIGN.md`.
