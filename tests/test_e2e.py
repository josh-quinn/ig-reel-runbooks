"""Whole pipeline on the fixture reel: stub download, faked extraction tools, stub note writer, database only."""
import shutil
from pathlib import Path

from stubs import put_reel
from test_assemble import BODY
from test_cli import fake_tools

from reel_runbooks.cli import main
from reel_runbooks.config import load_config
from reel_runbooks.store import Status, Store

FIXTURE = Path(__file__).parent / "fixtures" / "reel.mp4"


def test_fixture_reel_goes_from_downloaded_to_noted_in_the_database_with_no_media(isolated_config_root, tmp_path, monkeypatch):
    monkeypatch.setattr("reel_runbooks.cli.Tools", fake_tools)
    kb, work = tmp_path / "kb", tmp_path / "work"
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\nwork_path: {work}\n")
    video = work / "downloads" / "e2e1.mp4"
    video.parent.mkdir(parents=True)
    shutil.copy(FIXTURE, video)
    with Store(load_config().db_path) as store:
        put_reel(store, "e2e1", Status.DOWNLOADED)

    assert main(["budget", "spend"]) == 0
    assert main(["extract"]) == 0
    body = tmp_path / "body.md"
    body.write_text(BODY)
    assert main(["assemble", "e2e1", str(body)]) == 0

    with Store(load_config().db_path) as store:
        assert store.get_reel("e2e1").status is Status.NOTED
        assert store.get_note("e2e1").tool == "Stub Tool"
        assert store.get_extraction("e2e1").transcript == "brew install ffmpeg"
        assert [r[0] for r in store.conn.execute("SELECT status FROM status_events WHERE shortcode = 'e2e1' ORDER BY rowid")] == [
            "saved", "downloaded", "extracted", "noted"]
    assert not video.exists() and not (work / "e2e1").exists()
    assert main(["check"]) == 0
