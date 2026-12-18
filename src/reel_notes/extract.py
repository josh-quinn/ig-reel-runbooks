import time
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable

from . import adapters
from .bundle import Bundle, Reel, build_bundle, write_bundle
from .config import Config
from .frames import sample_frames


@dataclass(frozen=True)
class Tools:
    extract_audio: Callable = adapters.extract_audio
    transcribe: Callable = adapters.transcribe
    sample_frames: Callable = sample_frames
    ocr: Callable = adapters.ocr_text
    thumbnail: Callable = adapters.thumbnail


@dataclass
class BatchResult:
    bundles: list[Bundle] = field(default_factory=list)
    skipped: list[str] = field(default_factory=list)
    avg_seconds: float = 0.0


def extract_reel(reel: Reel, video: Path, cfg: Config, tools: Tools) -> Bundle | None:
    scratch = cfg.work_path / reel.shortcode
    scratch.mkdir(parents=True, exist_ok=True)
    wav = scratch / "audio.wav"
    has_audio = tools.extract_audio(video, wav) is not False
    transcript = tools.transcribe(wav, cfg.whisper_model) if has_audio else ""
    frames = tools.sample_frames(video, scratch / "frames", cfg.frame_cap)
    bundle = build_bundle(reel, transcript, [line for frame in frames for line in tools.ocr(frame).splitlines()])
    if bundle is None:
        return None
    write_bundle(bundle, cfg.work_path / "bundles")
    tools.thumbnail(video, cfg.kb_path / "thumbs" / f"{reel.shortcode}.jpg")
    if transcript.strip():
        cached = cfg.kb_path / "transcripts" / f"{reel.shortcode}.txt"
        cached.parent.mkdir(parents=True, exist_ok=True)
        cached.write_text(transcript.strip())
    return bundle


def extract_batch(items: list[tuple[Reel, Path]], cfg: Config, tools: Tools, clock=time.monotonic,
                  on_reel: Callable[[Reel, Bundle | None], None] = lambda reel, bundle: None) -> BatchResult:
    result = BatchResult()
    seconds = []
    for reel, video in items:
        started = clock()
        bundle = extract_reel(reel, video, cfg, tools)
        seconds.append(clock() - started)
        on_reel(reel, bundle)
        if bundle:
            result.bundles.append(bundle)
        else:
            result.skipped.append(reel.shortcode)
    result.avg_seconds = sum(seconds) / len(seconds) if seconds else 0.0
    return result
