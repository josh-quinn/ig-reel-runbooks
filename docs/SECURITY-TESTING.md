# Security testing

Run on 2026-12-18 against the code in this repository. Results describe that day. Re-run them
(commands below) before trusting them later. CI repeats the dependency, bandit and secret scans.

## Results

| Check | Tool | Result |
| --- | --- | --- |
| Known vulnerabilities in the 15 locked Python packages | `pip-audit` (PyPI advisory data) | No known vulnerabilities |
| Known vulnerabilities in the `mlx-whisper` tool environment (36 packages) | `pip-audit` | No known vulnerabilities |
| Static security scan of `src/` (1,752 lines) | `bandit` | 0 high, 0 medium, 7 low. All 7 are "this code uses `subprocess`". Calls pass a list of arguments, never a shell string. The reel URL is built from a validated shortcode and passed after `--`. |
| Secrets in git history (64 commits at the time) | `gitleaks` 8.30.1 | No leaks |
| Secrets in tracked files | `detect-secrets` | 1 finding, a false positive: the pinned commit hash in `guard.py` |
| Dependency licences | `pip-licenses` | All MIT, BSD, Apache-2.0 or MIT-CMU |
| Unit and end-to-end tests | `pytest`, 206 tests | Pass. They use fixtures and fakes, no network and no Instagram. They never touch your real config or notes folder. |

After the move to a database, the tests, `bandit`, `pip-audit` (locked packages) and `gitleaks` were re-run. The `detect-secrets`, licence and `mlx-whisper` environment rows are from the earlier run.
| Output escaping of the generated site (removed in 1.0.0) | `pytest` | Note text containing `<script>` was escaped on every page. The app that replaced it never builds HTML from text, and its Content-Security-Policy allows only its own scripts. |

`yt-dlp` and `ffmpeg` are installed from Homebrew, not scanned here. `mlx-whisper` is installed
with `uv tool`. Their licences (yt-dlp: Unlicense, mlx-whisper: MIT) come from their upstream
projects and were not checked by a tool. Keep them current: `brew upgrade yt-dlp ffmpeg`.

## Optional Instagram connector (not needed for the default route)

An earlier design logged in through [YoppaV/instagram-mcp](https://github.com/YoppaV/instagram-mcp).
Login was blocked by CAPTCHA, so the default route is now the Instagram data export plus `yt-dlp`.
The connector was still audited before use:

- Read the code for where personal data goes (privacy audit).
- Ran it in a Docker sandbox with planted fake credentials behind a logging proxy. Its own 329 tests passed there.
- Found that it needs `mcp>=1.30.0,<2`. The tool refuses to use it otherwise (`reel-runbooks guard`).
- A Snyk agent scan did **not** complete (daily quota). A local tool listing (18 tools) showed no hidden instructions.

## Not tested

- No penetration test and no fuzzing.
- No CodeQL or other deep static analysis beyond bandit.
- The app's JavaScript has no dependencies, so there is nothing to audit there, but it has no automated tests. `make app` tests the Rust server behind it.
- Behaviour of reels that try to steer the note-writing model. Notes are validated for shape only.
- Windows and Linux. The tool needs an Apple Silicon Mac.

## Re-run it

```sh
uv export --no-hashes --no-emit-project -q > /tmp/req.txt
uvx pip-audit -r /tmp/req.txt --no-deps --disable-pip
uvx bandit -r src -q -ll
gitleaks git . --no-banner --redact
uv run pytest -q
```

## Accepted finding: pillow CVE-2026-137940

Ignored in `make check` and CI since 2026-12-25 because no fixed version exists. It is a crash in `ImageMath` integer division, and
nothing here imports `ImageMath` (`frames.py` uses `Image`, `ImageChops` and `ImageStat`). Look again by 2027-02-01, and drop the
ignore as soon as pillow ships a fix.
