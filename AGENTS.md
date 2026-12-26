# reel-runbooks: instructions for AI coding agents
The rules for every change:
1. **Small, green, Conventional Commits.** One purpose per commit, `type(scope): subject`,
   tests in the same commit, `make check` passes at every commit.
2. **Test first**, including a regression test for every bug and security fix.
3. **ADRs** in `docs/adr/` for hard-to-reverse decisions, in the same commit; keep the
   index current; supersede, never rewrite.
4. **No secrets in history.** Run `make hooks` once per clone; never use `--no-verify`.
5. **Scope and dependencies**: a local Instagram-reels-to-runbooks tool for one user on Apple Silicon.
   Standard library first (SQLite, argparse); a new dependency needs an ADR.
6. Ask the owner before outward-facing actions (releases, settings, publishing).
Project rules:
- Create and change OpenSpec artifacts only through the `openspec-*` skills or the `openspec` CLI. Never write them
  from inference.
- Tests use `tmp_path` and fakes. No test touches the real `~/.config`, the real notes folder or database,
  the network or Instagram. `TOOLS_CONFIG` redirects the config root.
- All state lives in the SQLite database. Notes, transcripts and index pages are generated views; the app reads and writes the database.
- Config lives in `~/.config/jq-tools/reel-runbooks/`. It is created once and never rewritten.
- No Instagram login, cookies, CAPTCHA bypass or write actions.
- Never commit Instagram exports, notes, transcripts, videos, databases, cookies or sessions.
Commands: `make test`, `make check` (everything CI runs), `make hooks`.
