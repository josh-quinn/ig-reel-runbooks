"""Whole pipeline on the fixture reel: stub download, real extraction, stub note writer."""
import json
import shutil
from pathlib import Path

from reel_notes.bundle import Bundle
from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.notes import validate_note
from stubs import stub_note_writer

FIXTURE = Path(__file__).parent / "fixtures" / "reel.mp4"


def stub_instagram_download(work: Path, shortcode: str) -> dict:
    video = work / "downloads" / f"{shortcode}.mp4"
    video.parent.mkdir(parents=True, exist_ok=True)
    shutil.copy(FIXTURE, video)
    return {"shortcode": shortcode, "url": f"https://instagram.com/reel/{shortcode}", "author": "dev",
            "saved_date": "2026-12-01", "video": str(video)}


def test_fixture_reel_becomes_one_valid_note_with_index_and_no_media(isolated_config_root, tmp_path):
    kb, work = tmp_path / "kb", tmp_path / "work"
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\nwork_path: {work}\n")
    entry = stub_instagram_download(work, "e2e1")
    manifest = work / "manifest.json"
    manifest.write_text(json.dumps([entry]))

    assert main(["budget", "spend"]) == 0
    assert main(["extract", str(manifest)]) == 0
    bundle = Bundle(**json.loads((work / "bundles" / "e2e1.json").read_text()))
    stub_note_writer(load_config())(bundle)
    assert main(["finish", "e2e1"]) == 0
    assert main(["index"]) == 0

    notes = list((kb / "notes").glob("*.md"))
    assert len(notes) == 1 and validate_note(notes[0].read_text()) == []
    assert "Stub Tool" in (kb / "INDEX.md").read_text()
    assert (kb / "transcripts" / "e2e1.txt").read_text()
    assert not Path(entry["video"]).exists() and not (work / "e2e1").exists()
    assert main(["check"]) == 0
