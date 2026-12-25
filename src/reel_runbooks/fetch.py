"""Import reels from an Instagram data export into the database, then download the saved ones with no login, cookies or session.

Extraction of one reel runs during the pacing pause before the next download, so each reel costs
max(pause, download + extract) rather than their sum.
"""
import datetime
import json
import random
import re
import subprocess
import time
from collections.abc import Callable, Iterator, Sequence
from concurrent.futures import Executor
from dataclasses import dataclass, field
from pathlib import Path

from .brief import BATCH_SIZE, write_batches, write_briefs
from .bundle import Reel
from .config import Config
from .extract import record_extraction
from .store import Extraction, ReelRecord, Status, Store

PAUSE_RANGE = (0.7, 1.3)


@dataclass(frozen=True)
class Download:
    ok: bool
    rate_limited: bool = False
    error: str = ""
    unavailable: bool = False  # Instagram withholds the reel from anyone not logged in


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
Extractor = Callable[[Reel, Path], Extraction | None]


def ytdlp_command(url: str, dest: Path) -> list[str]:
    return ["yt-dlp", "--no-cookies-from-browser", "--no-playlist", "-q", "-o", str(dest), "--", url]


def ytdlp_download(url: str, dest: Path) -> Download:
    proc = subprocess.run(ytdlp_command(url, dest), capture_output=True, text=True)
    stderr = proc.stderr.strip()
    unavailable = "isn't available to everyone" in stderr
    limited = not unavailable and ("429" in stderr or "rate" in stderr.lower())
    return Download(dest.exists(), limited, stderr[-120:], unavailable)


def _label(values: list, name: str) -> str:
    for value in values:
        if value.get("label") == name:
            return value.get("value", "")
        for sub in value.get("dict", []):
            for inner in sub.get("dict", []):
                if inner.get("label") == name:
                    return inner.get("value", "")
    return ""


def _repair(text: str) -> str:
    """Undo the export's encoding fault: it writes each UTF-8 byte as a character. Correct text comes back as it is."""
    try:
        return text.encode("latin-1").decode()
    except UnicodeError:
        return text


def export_reels(export: Path) -> Iterator[Reel]:
    for item in json.loads(Path(export).read_text()):
        values = item["label_values"]
        match = re.search(r"instagram\.com/reel/([\w-]+)", _label(values, "URL"))
        if match:
            yield Reel(match.group(1), f"https://www.instagram.com/reel/{match.group(1)}/", _label(values, "Username"),
                       _repair(_label(values, "Caption")), datetime.datetime.fromtimestamp(item["timestamp"]).date().isoformat())


def import_export(store: Store, export) -> int:
    """Record every reel in the export as saved. Reels the database already holds are left alone. No network."""
    name = Path(export).name
    return sum(store.add_reel(ReelRecord(r.shortcode, r.url, r.author, r.caption, r.saved_date, source_export=name))
               for r in export_reels(export))


def fetch_reels(cfg: Config, store: Store, count: int, sleep: float, downloader: Downloader, extract: Extractor,
                clock: Clock, executor: Executor, emit: Callable[[str], None] = print,
                rand: Callable[[float, float], float] = random.uniform, retry_unavailable: bool = False, shortcodes: Sequence[str] = ()) -> FetchSummary:
    """Fetch the `count` newest saved reels, or the ones named in `shortcodes`, each from the step it stopped at."""
    wanted = (Status.SAVED, Status.UNAVAILABLE) if retry_unavailable else (Status.SAVED,)
    todo = [store.get_reel(code) for code in shortcodes] if shortcodes else store.next_reels(count, wanted)
    (cfg.work_path / "downloads").mkdir(parents=True, exist_ok=True)
    summary, awaiting = FetchSummary(), []

    def flush() -> None:
        for path in write_batches(cfg, write_briefs(cfg, store, awaiting)):
            emit(f"batch {path}")
        awaiting.clear()

    def timed_extract(reel: Reel, video: Path):
        started = clock.monotonic()
        try:
            return extract(reel, video), clock.monotonic() - started, ""
        except Exception as err:  # one bad reel must not stop the run; `reel-runbooks extract` retries it from the downloaded status
            return None, 0.0, f"{type(err).__name__}: {err}"

    def record(reel: Reel, outcome) -> None:
        extraction, seconds, error = outcome
        if error:
            summary.failed += 1
            emit(f"failed {reel.shortcode} extract: {error}")
        elif extraction is None:
            record_extraction(cfg, store, reel.shortcode, None)
            summary.skipped += 1
            emit(f"skipped {reel.shortcode}")
        else:
            record_extraction(cfg, store, reel.shortcode, extraction)
            summary.extracted += 1
            summary.extract_seconds.append(seconds)
            emit(f"extracted {reel.shortcode}")
            awaiting.append(reel.shortcode)
            if len(awaiting) >= BATCH_SIZE:
                flush()

    for reel in [r for r in todo if r.status in (Status.EXTRACTED, Status.NOTED, Status.SKIPPED)]:
        todo.remove(reel)
        if reel.status is Status.EXTRACTED:
            awaiting.append(reel.shortcode)
        else:
            emit(f"left {reel.shortcode}: {reel.status}")
    for n, reel in enumerate(todo):
        started = clock.monotonic()
        video = cfg.work_path / "downloads" / f"{reel.shortcode}.mp4"
        have_video = reel.status is Status.DOWNLOADED and video.exists()
        result = Download(ok=True) if have_video else downloader(reel.url, video)
        summary.download_seconds.append(clock.monotonic() - started)
        pending = None
        if result.ok:
            if reel.status is Status.UNAVAILABLE:
                store.move(reel.shortcode, Status.SAVED)
            if reel.status is not Status.DOWNLOADED:
                store.move(reel.shortcode, Status.DOWNLOADED)
            reel = Reel(reel.shortcode, reel.url, reel.author, reel.caption, reel.saved_date)
            summary.fetched += 1
            emit(f"fetched {reel.shortcode}")
            pending = executor.submit(timed_extract, reel, video)
        else:
            summary.failed += 1
            emit(f"failed {reel.shortcode} {result.error}")
            if result.unavailable and reel.status is not Status.UNAVAILABLE:
                store.move(reel.shortcode, Status.UNAVAILABLE)
            if result.rate_limited:
                summary.rate_limited = True
                emit("rate limited, stopping")
                break
        if n < len(todo) - 1 and not have_video:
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
