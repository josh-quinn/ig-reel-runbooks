#!/usr/bin/env bash
# Installs Reel Runbooks (the reel-runbooks command and the app) and the tools they need. Safe to run twice.
# Needs: a Mac with Apple Silicon and Homebrew (https://brew.sh).
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
  echo "reel-runbooks needs a Mac with Apple Silicon (mlx-whisper and Apple Vision OCR)." >&2
  exit 1
fi
command -v brew >/dev/null || { echo "Install Homebrew first: https://brew.sh" >&2; exit 1; }

echo "1/5 system tools"
brew list uv >/dev/null 2>&1 || brew install uv
brew list ffmpeg >/dev/null 2>&1 || brew install ffmpeg
brew list yt-dlp >/dev/null 2>&1 || brew install yt-dlp
command -v cargo >/dev/null || [ -x "$HOME/.cargo/bin/cargo" ] || brew install rust

echo "2/5 speech to text"
command -v mlx_whisper >/dev/null || uv tool list 2>/dev/null | grep -q '^mlx-whisper ' || uv tool install mlx-whisper

echo "3/5 reel-runbooks"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
uv tool install --editable "$here"

echo "4/5 the app (built from source; the first build takes a few minutes)"
user_path="$PATH"
apps="${CARGO_INSTALL_ROOT:-$HOME/.cargo}/bin"
PATH="$PATH:$HOME/.cargo/bin"
cargo install --quiet --locked --path "$here/app"
PATH="$PATH:$apps"

echo "5/5 check"
reel-runbooks doctor
echo
case ":$user_path:" in
  *":$apps:"*) ;;
  *) echo "Add $apps to your PATH, or reel-runbooks will not find the app." ;;
esac
echo "Done. Next: read docs/START-HERE.md"
