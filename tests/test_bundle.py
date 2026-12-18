import json
import logging

from reel_notes.bundle import MAX_INPUT_CHARS, Bundle, Reel, build_bundle, write_bundle

REEL = Reel(shortcode="abc123", url="https://instagram.com/reel/abc123", author="dev", caption="cool tool",
            saved_date="2026-12-01")


def test_bundle_has_all_keys_with_empty_values(tmp_path):
    bundle = build_bundle(Reel(shortcode="abc123"), transcript="spoken words", ocr_lines=[])
    path = write_bundle(bundle, tmp_path)
    data = json.loads(path.read_text())
    assert data == {"shortcode": "abc123", "url": "", "author": "", "caption": "", "saved_date": "",
                    "transcript": "spoken words", "ocr_text": ""}


def test_ocr_lines_repeated_across_frames_are_kept_once():
    bundle = build_bundle(REEL, transcript="", ocr_lines=["brew install x", "", "brew install x", "then run"])
    assert bundle.ocr_text == "brew install x\nthen run"


def test_reel_without_speech_or_text_is_skipped_and_logged(caplog):
    with caplog.at_level(logging.INFO):
        assert build_bundle(REEL, transcript="  ", ocr_lines=["", " "]) is None
    assert "skipped abc123" in caplog.text


def test_input_is_capped_for_the_note_writer():
    bundle = build_bundle(REEL, transcript="word " * 10_000, ocr_lines=["line " * 2_000])
    assert isinstance(bundle, Bundle)
    total = len(bundle.caption) + len(bundle.transcript) + len(bundle.ocr_text)
    assert total <= MAX_INPUT_CHARS
    assert bundle.transcript and bundle.ocr_text
