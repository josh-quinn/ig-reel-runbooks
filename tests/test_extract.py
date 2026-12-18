from dataclasses import replace
from pathlib import Path

from reel_notes.bundle import Reel
from reel_notes.config import load_config
from reel_notes.extract import Tools, extract_batch, extract_reel
from stubs import fake_thumbnail


def fake_tools(transcript="spoken", ocr="on screen"):
    return Tools(
        extract_audio=lambda video, wav: None,
        transcribe=lambda audio, model: transcript,
        sample_frames=lambda video, out_dir, cap: [Path("f1.png"), Path("f2.png")],
        ocr=lambda image: ocr,
        thumbnail=fake_thumbnail,
    )


def config_for(tmp_path):
    return replace(load_config(), kb_path=tmp_path / "kb", work_path=tmp_path / "work")


def test_extract_reel_writes_bundle_and_caches_transcript(tmp_path):
    cfg = config_for(tmp_path)
    bundle = extract_reel(Reel(shortcode="s1"), Path("v.mp4"), cfg, fake_tools())
    assert bundle.transcript == "spoken"
    assert bundle.ocr_text == "on screen"
    assert (cfg.work_path / "bundles" / "s1.json").exists()
    assert (cfg.kb_path / "transcripts" / "s1.txt").read_text() == "spoken"
    assert (cfg.kb_path / "thumbs" / "s1.jpg").read_bytes() == b"jpg"


def test_empty_reel_returns_none_and_writes_nothing(tmp_path):
    cfg = config_for(tmp_path)
    assert extract_reel(Reel(shortcode="s2"), Path("v.mp4"), cfg, fake_tools("", "")) is None
    assert not (cfg.work_path / "bundles").exists()
    assert not (cfg.kb_path / "transcripts" / "s2.txt").exists()
    assert not (cfg.kb_path / "thumbs" / "s2.jpg").exists()


def test_batch_reports_average_seconds_per_reel(tmp_path):
    ticks = iter([0.0, 10.0, 10.0, 40.0])  # reel one takes 10s, reel two takes 30s
    result = extract_batch(
        [(Reel(shortcode="a"), Path("a.mp4")), (Reel(shortcode="b"), Path("b.mp4"))],
        config_for(tmp_path), fake_tools(), clock=lambda: next(ticks),
    )
    assert [b.shortcode for b in result.bundles] == ["a", "b"]
    assert result.avg_seconds == 20.0


def test_video_without_audio_still_extracts_on_screen_text(tmp_path):
    cfg = config_for(tmp_path)
    tools = replace(fake_tools(), extract_audio=lambda video, wav: False,
                    transcribe=lambda audio, model: (_ for _ in ()).throw(AssertionError("no audio to transcribe")))
    bundle = extract_reel(Reel(shortcode="s2"), Path("v.mp4"), cfg, tools)
    assert bundle.transcript == "" and bundle.ocr_text == "on screen"
