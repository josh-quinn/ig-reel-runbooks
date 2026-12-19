from dataclasses import replace
from pathlib import Path

from stubs import fake_thumbnail, put_reel

from reel_runbooks.bundle import Reel
from reel_runbooks.config import load_config
from reel_runbooks.extract import Tools, extract_batch, extract_reel, record_extraction
from reel_runbooks.store import Extraction, Status, Store


def fake_tools(transcript="spoken", ocr="on screen"):
    return Tools(
        extract_audio=lambda video, wav: None,
        transcribe=lambda audio, model: transcript,
        sample_frames=lambda video, out_dir, cap: [Path("f1.png"), Path("f2.png")],
        ocr=lambda image: ocr,
        thumbnail=fake_thumbnail,
    )


def config_for(tmp_path):
    return replace(load_config(), kb_path=tmp_path / "kb", work_path=tmp_path / "work", db_path=tmp_path / "kb" / "t.db")


def test_extract_reel_returns_text_and_thumbnail_bytes_and_writes_no_kb_files(tmp_path):
    cfg = config_for(tmp_path)
    extraction = extract_reel(Reel(shortcode="s1"), Path("v.mp4"), cfg, fake_tools())
    assert extraction == Extraction("s1", "spoken", "on screen", b"jpg")
    assert not cfg.kb_path.exists()


def test_empty_reel_returns_none(tmp_path):
    assert extract_reel(Reel(shortcode="s2"), Path("v.mp4"), config_for(tmp_path), fake_tools("", "")) is None


def test_recorded_extraction_lands_in_the_database_and_moves_to_extracted(tmp_path):
    cfg = config_for(tmp_path)
    with Store(cfg.db_path) as store:
        put_reel(store, "s1", Status.DOWNLOADED)
        record_extraction(cfg, store, "s1", extract_reel(Reel(shortcode="s1"), Path("v.mp4"), cfg, fake_tools()))
        assert store.get_reel("s1").status is Status.EXTRACTED
        assert store.get_extraction("s1") == Extraction("s1", "spoken", "on screen", b"jpg")


def test_reel_with_no_speech_and_no_text_becomes_skipped_and_loses_its_scratch(tmp_path):
    cfg = config_for(tmp_path)
    with Store(cfg.db_path) as store:
        put_reel(store, "s2", Status.DOWNLOADED)
        record_extraction(cfg, store, "s2", extract_reel(Reel(shortcode="s2"), Path("v.mp4"), cfg, fake_tools("", "")))
        assert store.get_reel("s2").status is Status.SKIPPED
        assert store.get_extraction("s2") is None
    assert not (cfg.work_path / "s2").exists()


def test_batch_reports_average_seconds_per_reel_and_records_each_reel(tmp_path):
    cfg = config_for(tmp_path)
    ticks = iter([0.0, 10.0, 10.0, 40.0])  # reel one takes 10s, reel two takes 30s
    with Store(cfg.db_path) as store:
        for code in "ab":
            put_reel(store, code, Status.DOWNLOADED)
        result = extract_batch([(Reel(shortcode="a"), Path("a.mp4")), (Reel(shortcode="b"), Path("b.mp4"))],
                               cfg, fake_tools(), store, clock=lambda: next(ticks))
        assert result.extracted == ["a", "b"] and result.avg_seconds == 20.0
        assert store.status_counts()[Status.EXTRACTED] == 2


def test_video_without_audio_still_extracts_on_screen_text(tmp_path):
    tools = replace(fake_tools(), extract_audio=lambda video, wav: False,
                    transcribe=lambda audio, model: (_ for _ in ()).throw(AssertionError("no audio to transcribe")))
    extraction = extract_reel(Reel(shortcode="s2"), Path("v.mp4"), config_for(tmp_path), tools)
    assert extraction.transcript == "" and extraction.ocr_text == "on screen"
