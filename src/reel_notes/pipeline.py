from dataclasses import dataclass
from pathlib import Path
from typing import Callable

from .bundle import Bundle, Reel
from .config import Config
from .extract import Tools, extract_batch
from .index import build_index
from .kb import cleanup_media
from .ledger import Ledger, LedgerEntry, Status
from .notes import validate_note


@dataclass
class SyncReport:
    new: int = 0
    noted: int = 0
    skipped: int = 0
    avg_seconds: float = 0.0


def finish_reel(cfg: Config, ledger: Ledger, shortcode: str) -> None:
    matches = sorted((cfg.kb_path / "notes").glob(f"{shortcode}-*.md"))
    if not matches:
        raise FileNotFoundError(f"no note written for {shortcode}")
    problems = validate_note(matches[0].read_text())
    if problems:
        raise ValueError(f"{matches[0].name}: {'; '.join(problems)}")
    cleanup_media(cfg, shortcode)
    ledger.record(LedgerEntry(shortcode, Status.NOTED, f"notes/{matches[0].name}"))


def skip_reel(cfg: Config, ledger: Ledger, shortcode: str) -> None:
    ledger.record(LedgerEntry(shortcode, Status.SKIPPED))
    cleanup_media(cfg, shortcode)


def pending_items(items: list[tuple[Reel, Path]], ledger: Ledger) -> list[tuple[Reel, Path]]:
    return [(reel, video) for reel, video in items if not ledger.done(reel.shortcode)]


def process_pending(items: list[tuple[Reel, Path]], cfg: Config, tools: Tools,
                    write_note: Callable[[Bundle], None]) -> SyncReport:
    ledger = Ledger.load(cfg.kb_path)
    pending = pending_items(items, ledger)
    report = SyncReport(new=len(pending))

    def on_reel(reel: Reel, bundle: Bundle | None) -> None:
        if bundle is None:
            skip_reel(cfg, ledger, reel.shortcode)
            report.skipped += 1
            return
        write_note(bundle)
        finish_reel(cfg, ledger, reel.shortcode)
        report.noted += 1

    report.avg_seconds = extract_batch(pending, cfg, tools, on_reel=on_reel).avg_seconds
    build_index(cfg.kb_path)
    return report
