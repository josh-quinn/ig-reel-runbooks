"""One unfaked run over the fixture reel: real ffmpeg, mlx-whisper and Apple Vision, no network."""
import shutil
from pathlib import Path

import pytest
from stubs import put_reel

from reel_runbooks.cli import main
from reel_runbooks.config import load_config
from reel_runbooks.store import Status, Store

FIXTURE = Path(__file__).parent / "fixtures" / "reel.mp4"

pytestmark = pytest.mark.skipif(not (shutil.which("ffmpeg") and shutil.which("mlx_whisper")), reason="needs ffmpeg and mlx_whisper")


def test_fixture_reel_extracts_speech_and_on_screen_command(isolated_config_root, tmp_path, capsys):
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    video = tmp_path / "work" / "downloads" / "fix1.mp4"
    video.parent.mkdir(parents=True)
    shutil.copy(FIXTURE, video)
    with Store(load_config().db_path) as store:
        put_reel(store, "fix1", Status.DOWNLOADED)

    assert main(["extract"]) == 0

    with Store(load_config().db_path) as store:
        extraction = store.get_extraction("fix1")
    assert "homebrew" in extraction.transcript.lower()
    assert "brew install ffmpeg" in extraction.ocr_text
    assert extraction.thumbnail[:3] == b"\xff\xd8\xff"
    assert "avg" in capsys.readouterr().out
