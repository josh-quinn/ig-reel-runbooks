"""One unfaked run over the fixture reel: real ffmpeg, mlx-whisper and Apple Vision, no network."""
import json
import shutil
from pathlib import Path

import pytest

from reel_notes.cli import main

FIXTURE = Path(__file__).parent / "fixtures" / "reel.mp4"

pytestmark = pytest.mark.skipif(not (shutil.which("ffmpeg") and shutil.which("mlx_whisper")), reason="needs ffmpeg and mlx_whisper")


def test_fixture_reel_extracts_speech_and_on_screen_command(isolated_config_root, tmp_path, capsys):
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    manifest = tmp_path / "manifest.json"
    manifest.write_text(json.dumps([{"shortcode": "fix1", "url": "https://instagram.com/reel/fix1", "video": str(FIXTURE)}]))

    assert main(["extract", str(manifest)]) == 0

    transcript = (tmp_path / "kb" / "transcripts" / "fix1.txt").read_text().lower()
    bundle = json.loads((tmp_path / "work" / "bundles" / "fix1.json").read_text())
    assert "homebrew" in transcript
    assert "brew install ffmpeg" in bundle["ocr_text"]
    assert (tmp_path / "kb" / "thumbs" / "fix1.jpg").read_bytes()[:3] == b"\xff\xd8\xff"
    assert "avg" in capsys.readouterr().out
