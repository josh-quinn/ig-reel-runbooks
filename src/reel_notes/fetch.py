"""Download public reels listed in an Instagram data export, with no login, cookies or session.

Extraction of one reel runs during the pacing pause before the next download, so each reel costs
max(pause, download + extract) rather than their sum.
"""
import datetime
import json
import random
import re
import subprocess
import time
from concurrent.futures import Executor
from dataclasses import dataclass, field
from pathlib import Path
from typing import Callable, Iterator

from .brief import BATCH_SIZE, write_batches, write_briefs
from .bundle import Bundle, Reel
from .config import Config
from .ledger import Ledger
from .pipeline import skip_reel

PAUSE_RANGE = (0.7, 1.3)


@dataclass(frozen=True)
class Download:
    ok: bool
    rate_limited: bool = False
    error: str = ""


@dataclass(frozen=True)
class Clock:
    monotonic: Callable[[], float] = time.monotonic
    sleep: Callable[[float], None] = time.sleep


@dataclass
class FetchSummary:
    fetched: int = 0
    extracted: int = 0
    skipped: int = 0
    failed: int = 0
    rate_limited: bool = False
    download_seconds: list[float] = field(default_factory=list)
    extract_seconds: list[float] = field(default_factory=list)
    pause_seconds: list[float] = field(default_factory=list)

    def avg(self, name: str) -> float:
        values = getattr(self, f"{name}_seconds")
        return sum(values) / len(values) if values else 0.0

    avg_download = property(lambda self: self.avg("download"))
    avg_extract = property(lambda self: self.avg("extract"))
    avg_pause = property(lambda self: self.avg("pause"))


Downloader = Callable[[str, Path], Download]
Extractor = Callable[[Reel, Path], Bundle | None]


def ytdlp_command(url: str, dest: Path) -> list[str]:
    return ["yt-dlp", "--no-cookies-from-browser", "--no-playlist", "-q", "-o", str(dest), "--", url]


def ytdlp_download(url: str, dest: Path) -> Download:
    proc = subprocess.run(ytdlp_command(url, dest), capture_output=True, text=True)
    stderr = proc.stderr.strip()
    return Download(dest.exists(), "429" in stderr or "rate" in stderr.lower(), stderr[-120:])


def _label(values: list, name: str) -> str:
    for value in values:
        if value.get("label") == name:
            return value.get("value", "")
        for sub in value.get("dict", []):
            for inner in sub.get("dict", []):
                if inner.get("label") == name:
                    return inner.get("value", "")
    return ""


def export_reels(export: Path) -> Iterator[Reel]:
    for item in json.loads(Path(export).read_text()):
        values = item["label_values"]
        match = re.search(r"instagram\.com/reel/([\w-]+)", _label(values, "URL"))
        if match:
            yield Reel(match.group(1), f"https://www.instagram.com/reel/{match.group(1)}/", _label(values, "Username"),
                       _label(values, "Caption"), datetime.datetime.fromtimestamp(item["timestamp"]).date().isoformat())


def fetch_export(cfg: Config, export, count: int, sleep: float, downloader: Downloader, extract: Extractor,
                 clock: Clock, executor: Executor, emit: Callable[[str], None] = print,
                 rand: Callable[[float, float], float] = random.uniform) -> FetchSummary:
    ledger = Ledger.load(cfg.kb_path)
    manifest_path = cfg.work_path / "manifest.json"
    manifest = json.loads(manifest_path.read_text()) if manifest_path.exists() else []
    have = {e["shortcode"] for e in manifest}
    todo = [r for r in export_reels(export) if r.shortcode not in have and not ledger.done(r.shortcode)][:count]
    (cfg.work_path / "downloads").mkdir(parents=True, exist_ok=True)
    summary, awaiting = FetchSummary(), []

    def flush() -> None:
        for path in write_batches(cfg, write_briefs(cfg, awaiting)):
            emit(f"batch {path}")
        awaiting.clear()

    def timed_extract(reel: Reel, video: Path):
        started = clock.monotonic()
        try:
            return extract(reel, video), clock.monotonic() - started, ""
        except Exception as err:  # one bad reel must not stop the run; extract can be retried from the manifest
            return None, 0.0, f"{type(err).__name__}: {err}"

    def record(reel: Reel, outcome) -> None:
        bundle, seconds, error = outcome
        if error:
            summary.failed += 1
            emit(f"failed {reel.shortcode} extract: {error}")
        elif bundle is None:
            skip_reel(cfg, ledger, reel.shortcode)
            summary.skipped += 1
            emit(f"skipped {reel.shortcode}")
        else:
            summary.extracted += 1
            summary.extract_seconds.append(seconds)
            emit(f"extracted {reel.shortcode}")
            awaiting.append(reel.shortcode)
            if len(awaiting) == BATCH_SIZE:
                flush()

    for n, reel in enumerate(todo):
        started = clock.monotonic()
        video = cfg.work_path / "downloads" / f"{reel.shortcode}.mp4"
        result = downloader(reel.url, video)
        summary.download_seconds.append(clock.monotonic() - started)
        pending = None
        if result.ok:
            manifest.append({**reel.__dict__, "video": str(video)})
            manifest_path.write_text(json.dumps(manifest, indent=1))
            summary.fetched += 1
            emit(f"fetched {reel.shortcode}")
            pending = executor.submit(timed_extract, reel, video)
        else:
            summary.failed += 1
            emit(f"failed {reel.shortcode} {result.error}")
            if result.rate_limited:
                summary.rate_limited = True
                emit("rate limited, stopping")
                break
        if n < len(todo) - 1:
            remaining = sleep * rand(*PAUSE_RANGE) - (clock.monotonic() - started)
            if remaining > 0:
                clock.sleep(remaining)
                summary.pause_seconds.append(remaining)
        if pending:
            record(reel, pending.result())
    if awaiting:
        flush()
    executor.shutdown(wait=True)
    emit(f"done: fetched {summary.fetched}, extracted {summary.extracted}, skipped {summary.skipped}, "
         f"failed {summary.failed}; avg download {summary.avg_download:.1f}s, avg extract {summary.avg_extract:.1f}s, "
         f"avg pause {summary.avg_pause:.1f}s")
    return summary
