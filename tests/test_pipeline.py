from dataclasses import replace
from pathlib import Path

import pytest

from reel_notes.bundle import Reel
from reel_notes.config import load_config
from reel_notes.extract import Tools
from reel_notes.kb import note_path
from reel_notes.ledger import Ledger, Status
from reel_notes.pipeline import finish_reel, process_pending
from stubs import fake_thumbnail, stub_note_writer


def fake_tools(transcripts):
    return Tools(
        extract_audio=lambda video, wav: None,
        transcribe=lambda audio, model: transcripts.get(audio.parent.name, "speech"),
        sample_frames=lambda video, out_dir, cap: [],
        ocr=lambda image: "",
        thumbnail=fake_thumbnail,
    )


def setup(tmp_path):
    cfg = replace(load_config(), kb_path=tmp_path / "kb", work_path=tmp_path / "work")
    items = []
    for i in range(1, 6):
        video = cfg.work_path / "downloads" / f"r{i}.mp4"
        video.parent.mkdir(parents=True, exist_ok=True)
        video.write_bytes(b"v")
        items.append((Reel(shortcode=f"r{i}"), video))
    return cfg, items


def test_second_run_writes_no_new_notes(tmp_path):
    cfg, items = setup(tmp_path)
    process_pending(items, cfg, fake_tools({}), stub_note_writer(cfg))
    notes = sorted((cfg.kb_path / "notes").glob("*.md"))
    assert len(notes) == 5
    report = process_pending(items, cfg, fake_tools({}), stub_note_writer(cfg))
    assert report.new == 0
    assert sorted((cfg.kb_path / "notes").glob("*.md")) == notes


def test_run_killed_after_reel_two_resumes_at_reel_three(tmp_path):
    cfg, items = setup(tmp_path)
    write = stub_note_writer(cfg)

    def dies_on_third(bundle):
        if bundle.shortcode == "r3":
            raise KeyboardInterrupt
        write(bundle)

    with pytest.raises(KeyboardInterrupt):
        process_pending(items, cfg, fake_tools({}), dies_on_third)
    assert set(Ledger.load(cfg.kb_path).entries) == {"r1", "r2"}

    seen = []
    process_pending(items, cfg, fake_tools({}), lambda b: (seen.append(b.shortcode), write(b)))
    assert seen == ["r3", "r4", "r5"]


def test_empty_reel_is_recorded_as_skipped_with_no_note(tmp_path):
    cfg, items = setup(tmp_path)
    report = process_pending(items[:1], cfg, fake_tools({"r1": ""}), stub_note_writer(cfg))
    assert report.skipped == 1
    assert Ledger.load(cfg.kb_path).entries["r1"].status is Status.SKIPPED
    assert not (cfg.kb_path / "notes").exists()


def test_finish_rejects_missing_or_invalid_note(tmp_path):
    cfg, items = setup(tmp_path)
    with pytest.raises(FileNotFoundError):
        finish_reel(cfg, Ledger.load(cfg.kb_path), "r1")
    bad = note_path(cfg.kb_path, "r1", "x")
    bad.parent.mkdir(parents=True)
    bad.write_text("no front matter")
    with pytest.raises(ValueError):
        finish_reel(cfg, Ledger.load(cfg.kb_path), "r1")
    assert not Ledger.load(cfg.kb_path).done("r1")
