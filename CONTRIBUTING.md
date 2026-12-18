# Contributing

1. `scripts/install.sh`, then `uv sync`.
2. Write a failing test first, then the change. Tests live in `tests/`.
3. `uv run pytest -q` must pass. Tests never touch the real config or notes folder (`TOOLS_CONFIG` points at a temp folder).
4. No test may use the network or Instagram. Use fixtures and fakes.
5. Use conventional commit messages (`feat:`, `fix:`, `docs:`).

Do not commit Instagram exports, notes, transcripts, videos, cookies or session files. `.gitignore` covers them.
