#!/usr/bin/env bash
# Installs reel-runbooks and the tools it needs. Safe to run twice.
# Needs: a Mac with Apple Silicon and Homebrew (https://brew.sh).
set -euo pipefail

if [ "$(uname -s)" != "Darwin" ] || [ "$(uname -m)" != "arm64" ]; then
  echo "reel-runbooks needs a Mac with Apple Silicon (mlx-whisper and Apple Vision OCR)." >&2
  exit 1
fi
command -v brew >/dev/null || { echo "Install Homebrew first: https://brew.sh" >&2; exit 1; }

echo "1/4 system tools"
brew list uv >/dev/null 2>&1 || brew install uv
brew list ffmpeg >/dev/null 2>&1 || brew install ffmpeg
brew list yt-dlp >/dev/null 2>&1 || brew install yt-dlp

echo "2/4 speech to text"
uv tool list 2>/dev/null | grep -q '^mlx-whisper ' || uv tool install mlx-whisper

echo "3/4 reel-runbooks"
here="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
uv tool install --editable "$here"

echo "4/4 check"
reel-runbooks doctor
echo
echo "Done. Next: read docs/START-HERE.md"
