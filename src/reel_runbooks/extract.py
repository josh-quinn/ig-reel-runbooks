import time
from collections.abc import Callable
from dataclasses import dataclass, field
from pathlib import Path

from . import adapters
from .bundle import Reel, build_bundle
from .config import Config
from .frames import sample_frames
from .kb import cleanup_media
from .store import Extraction, Status, Store


@dataclass(frozen=True)
class Tools:
    extract_audio: Callable = adapters.extract_audio
    transcribe: Callable = adapters.transcribe
    sample_frames: Callable = sample_frames
    ocr: Callable = adapters.ocr_text
    thumbnail: Callable = adapters.thumbnail


@dataclass
class BatchResult:
    extracted: list[str] = field(default_factory=list)
    skipped: list[str] = field(default_factory=list)
    avg_seconds: float = 0.0


def extract_reel(reel: Reel, video: Path, cfg: Config, tools: Tools) -> Extraction | None:
    """Transcribe, OCR and thumbnail one video. None when it has no speech and no on-screen text.

    Touches only the scratch folder, so it can run on a worker thread; the caller records the result.
    """
    scratch = cfg.work_path / reel.shortcode
    scratch.mkdir(parents=True, exist_ok=True)
    wav = scratch / "audio.wav"
    has_audio = tools.extract_audio(video, wav) is not False
    transcript = tools.transcribe(wav, cfg.whisper_model) if has_audio else ""
    frames = tools.sample_frames(video, scratch / "frames", cfg.frame_cap)
    bundle = build_bundle(reel, transcript, [line for frame in frames for line in tools.ocr(frame).splitlines()])
    if bundle is None:
        return None
    thumb = scratch / "thumb.jpg"
    tools.thumbnail(video, thumb)
    return Extraction(reel.shortcode, transcript.strip(), bundle.ocr_text, thumb.read_bytes() if thumb.exists() else None)


def record_extraction(cfg: Config, store: Store, shortcode: str, extraction: Extraction | None) -> None:
    """Move a downloaded reel to extracted, or to skipped when it had nothing to read."""
    if extraction is None:
        store.move(shortcode, Status.SKIPPED)
        cleanup_media(cfg, shortcode)
    else:
        store.store_extraction(extraction)


def extract_batch(items: list[tuple[Reel, Path]], cfg: Config, tools: Tools, store: Store,
                  clock=time.monotonic) -> BatchResult:
    result = BatchResult()
    seconds = []
    for reel, video in items:
        started = clock()
        extraction = extract_reel(reel, video, cfg, tools)
        seconds.append(clock() - started)
        record_extraction(cfg, store, reel.shortcode, extraction)
        (result.skipped if extraction is None else result.extracted).append(reel.shortcode)
    result.avg_seconds = sum(seconds) / len(seconds) if seconds else 0.0
    return result
