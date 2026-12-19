# Contributing

1. `scripts/install.sh`, then `uv sync` and `make hooks` (Conventional Commits check and secret scan).
2. Write a failing test first, then the change. Tests live in `tests/`. **Test policy:** every new feature and every bug fix comes with automated tests in the same pull request, and a pull request without them is not merged.
3. `make check` (tests, `pip-audit`, `bandit`, `gitleaks`) must pass. `make test` runs only the tests. Tests never touch the real config or notes folder (`TOOLS_CONFIG` points at a temp folder).
4. No test may use the network or Instagram. Use fixtures and fakes.
5. Use conventional commit messages (`feat:`, `fix:`, `docs:`). The hook rejects anything else.
6. Record hard-to-reverse decisions as an ADR in `docs/adr/`. Open a pull request; `main` is protected.

Be kind: see the [code of conduct](CODE_OF_CONDUCT.md).

Do not commit Instagram exports, notes, transcripts, videos, cookies or session files. `.gitignore` covers them.

## Reporting bugs and asking for features
Open an [issue](https://github.com/josh-quinn/ig-reel-runbooks/issues/new/choose) and fill in the form. For a security problem, do not open an issue: use a
[private security advisory](https://github.com/josh-quinn/ig-reel-runbooks/security/advisories/new) as described in [SECURITY.md](SECURITY.md).
