from pathlib import Path

import pytest

from reel_runbooks.adapters import EngineUnavailable, OcrMissing, ocr_text, transcribe


def test_transcribe_runs_mlx_whisper_and_reads_text(tmp_path):
    calls = []

    def fake_run(argv, **kwargs):
        calls.append(argv)
        out_dir = Path(argv[argv.index("--output-dir") + 1])
        (out_dir / "clip.txt").write_text("  hello there \n")

    audio = tmp_path / "clip.wav"
    audio.write_bytes(b"")
    assert transcribe(audio, "small-model", run=fake_run) == "hello there"
    argv = calls[0]
    assert argv[0] == "mlx_whisper"
    assert argv[argv.index("--model") + 1] == "small-model"


def test_ocr_prefers_apple_vision():
    assert ocr_text(Path("f.png"), vision=lambda p: "from vision", tesseract=lambda p: "from tesseract") == "from vision"


def unavailable(path):
    raise EngineUnavailable("nope")


def test_ocr_falls_back_to_tesseract():
    assert ocr_text(Path("f.png"), vision=unavailable, tesseract=lambda p: "from tesseract") == "from tesseract"


def test_ocr_reports_missing_when_no_engine():
    with pytest.raises(OcrMissing):
        ocr_text(Path("f.png"), vision=unavailable, tesseract=unavailable)


def test_thumbnail_writes_a_jpeg_of_the_first_frame(tmp_path):
    import shutil

    from reel_runbooks.adapters import thumbnail

    if not shutil.which("ffmpeg"):
        pytest.skip("needs ffmpeg")
    dest = tmp_path / "thumbs" / "fix1.jpg"
    thumbnail(Path(__file__).parent / "fixtures" / "reel.mp4", dest)
    assert dest.read_bytes()[:3] == b"\xff\xd8\xff"
