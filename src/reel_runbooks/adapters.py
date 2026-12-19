"""Thin wrappers over external programs. Tests replace the callables they take."""

import shutil
import subprocess
import tempfile
from pathlib import Path


class EngineUnavailable(RuntimeError):
    pass


class OcrMissing(RuntimeError):
    pass


def extract_audio(video: Path, wav: Path, run=subprocess.run) -> bool:
    """Write the audio track to wav. Returns False when the video has no audio stream."""
    probe = run(["ffprobe", "-v", "error", "-select_streams", "a", "-show_entries", "stream=index", "-of", "csv=p=0", str(video)],
                check=True, capture_output=True, text=True)
    if not probe.stdout.strip():
        return False
    run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(video), "-vn", "-ac", "1", "-ar", "16000", str(wav)], check=True)
    return True


def transcribe(audio: Path, model: str, run=subprocess.run) -> str:
    with tempfile.TemporaryDirectory() as out:
        run(
            ["mlx_whisper", str(audio), "--model", model, "--output-dir", out, "--output-format", "txt", "--verbose", "False"],
            check=True,
            capture_output=True,
        )
        return (Path(out) / f"{audio.stem}.txt").read_text().strip()


def vision_ocr(image: Path) -> str:
    try:
        from ocrmac import ocrmac
    except ImportError as err:
        raise EngineUnavailable("ocrmac is not installed") from err
    return "\n".join(text for text, _, _ in ocrmac.OCR(str(image)).recognize())


def tesseract_ocr(image: Path, run=subprocess.run) -> str:
    if not shutil.which("tesseract"):
        raise EngineUnavailable("tesseract is not installed")
    return run(["tesseract", str(image), "-"], check=True, capture_output=True, text=True).stdout.strip()


def ocr_text(image: Path, vision=vision_ocr, tesseract=tesseract_ocr) -> str:
    for engine in (vision, tesseract):
        try:
            return engine(image)
        except EngineUnavailable:
            continue
    raise OcrMissing("no OCR engine available: install ocrmac or tesseract")


def thumbnail(video: Path, dest: Path, run=subprocess.run) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    run(["ffmpeg", "-y", "-loglevel", "error", "-i", str(video), "-frames:v", "1", "-q:v", "3", str(dest)], check=True)
