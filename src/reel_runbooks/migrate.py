"""One-time migration of the old file layout (ledger, manifest, bundles, notes, transcripts, thumbnails) into the database."""
import json
import re
import sqlite3
import tempfile
from dataclasses import dataclass, replace
from datetime import datetime
from pathlib import Path

import yaml

from .config import Config
from .kb import note_name
from .notes import parse_note, validate_note
from .store import Extraction, NoteRecord, ReelRecord, Status, Store
from .views import Section, build

SOURCE = "migrated"
SHORTCODE_IN_URL = re.compile(r"/(?:reel|reels|p)/([^/?#]+)")


@dataclass(frozen=True)
class LegacyReel:
    """Everything the old layout holds about one reel."""
    shortcode: str
    url: str
    author: str
    caption: str
    saved_date: str
    status: Status
    transcript: str = ""
    ocr_text: str = ""
    thumbnail: bytes | None = None
    note_text: str | None = None
    warnings: tuple[str, ...] = ()


@dataclass(frozen=True)
class MigrationReport:
    added: dict[Status, int]
    counts: dict[Status, int]
    warnings: tuple[str, ...]
    differences: tuple[str, ...]
    backup: Path | None


def _json(path: Path, default):
    return json.loads(path.read_text()) if path.exists() else default


def _text(path: Path) -> str | None:
    return path.read_text() if path.exists() else None


def _note_shortcode(text: str) -> str:
    note = parse_note(text)
    url = SHORTCODE_IN_URL.search(str(note.meta.get("source_url", "")))
    return note.shortcode or (url.group(1) if url else "")


def _status(ledger: str | None, has_note: bool, has_bundle: bool, has_video: bool) -> Status:
    """The one place that turns legacy evidence into a status."""
    if ledger == "skipped":
        return Status.SKIPPED
    for status, holds in ((Status.NOTED, has_note), (Status.EXTRACTED, has_bundle), (Status.DOWNLOADED, has_video)):
        if holds:
            return status
    return Status.SAVED


def read_legacy(cfg: Config) -> list[LegacyReel]:
    """Read the old files (never writes) into one LegacyReel per shortcode."""
    kb, work = cfg.kb_path, cfg.work_path
    ledger = {k: v.get("status") for k, v in _json(kb / "processed.json", {}).items()}
    manifest = {e["shortcode"]: e for e in _json(work / "manifest.json", [])}
    bundles = {p.stem: _json(p, {}) for p in (work / "bundles").glob("*.json")}
    notes = {}
    for path in sorted((kb / "notes").glob("*.md")):
        text = path.read_text()
        if code := _note_shortcode(text):
            notes[code] = text
    reels = []
    for code in sorted({*ledger, *manifest, *bundles, *notes}):
        note, bundle, entry = notes.get(code), bundles.get(code, {}), manifest.get(code, {})
        meta = parse_note(note).meta if note else {}
        video = any((work / "downloads").glob(f"{code}.*")) or Path(entry.get("video", "")).is_file()
        status = _status(ledger.get(code), note is not None, bool(bundle), video)
        warnings = [f"{code}: {problem}" for problem in validate_note(note)] if note else []
        if ledger.get(code) == "noted" and note is None:
            warnings.append(f"{code}: ledger says noted but no note file was found; recorded as {status}")
        pick = lambda key, meta=meta, bundle=bundle, entry=entry: str(meta.get(key) or bundle.get(key) or entry.get(key) or "")  # noqa: E731
        reels.append(LegacyReel(
            code, meta.get("source_url") or bundle.get("url") or entry.get("url") or f"https://www.instagram.com/reel/{code}/",
            pick("author"), str(bundle.get("caption") or entry.get("caption") or ""), pick("saved_date"), status,
            _text(kb / "transcripts" / f"{code}.txt") or bundle.get("transcript", ""), bundle.get("ocr_text", ""),
            (kb / "thumbs" / f"{code}.jpg").read_bytes() if (kb / "thumbs" / f"{code}.jpg").exists() else None,
            note, tuple(warnings)))
    return reels


def to_writes(old: LegacyReel) -> tuple[ReelRecord, Extraction | None, NoteRecord | None]:
    """What the store must hold for one legacy reel."""
    reel = ReelRecord(old.shortcode, old.url, old.author, old.caption, old.saved_date, old.status, source_export=SOURCE)
    extraction = Extraction(old.shortcode, old.transcript, old.ocr_text, old.thumbnail) \
        if old.status in (Status.EXTRACTED, Status.NOTED) else None
    if old.note_text is None or old.status is not Status.NOTED:
        return reel, extraction, None
    parsed = parse_note(old.note_text)
    meta = parsed.meta
    text = lambda key: str(meta.get(key) or "")  # noqa: E731
    listed = lambda key: tuple(str(v) for v in meta.get(key) or ())  # noqa: E731
    note = NoteRecord(old.shortcode, text("tool"), parsed.title, text("summary"), text("area"), text("type"),
                      parsed.overview, parsed.runbook, listed("repo_links"), listed("topics"), listed("tags"))
    return reel, extraction, note


def back_up(db_path: Path, now: datetime) -> Path | None:
    """Copy an existing database next to itself with a dated name; None when there is nothing to copy."""
    if not db_path.exists():
        return None
    backup = db_path.with_name(f"{db_path.name}.bak-{now:%Y%m%d-%H%M%S}")
    source, target = sqlite3.connect(db_path), sqlite3.connect(backup)
    try:
        source.backup(target)  # consistent even when the write-ahead log holds recent changes
    finally:
        source.close()
        target.close()
    return backup


def _meaning(note_text: str) -> tuple[dict, tuple[str, ...]]:
    """What a note says, ignoring blank lines and how front matter values are quoted."""
    _, front, body = note_text.split("---\n", 2)
    fields = {k: [str(x) for x in v] if isinstance(v, list) else str(v) for k, v in yaml.safe_load(front).items()}
    return fields, tuple(line.rstrip() for line in body.splitlines() if line.strip())
def compare_notes(cfg: Config, store: Store, reels: list[LegacyReel]) -> tuple[str, ...]:
    """Build the notes from the database into a temporary folder and name every one that differs from the old note."""
    differences = []
    with tempfile.TemporaryDirectory() as tmp:
        scratch = replace(cfg, kb_path=Path(tmp))
        build(scratch, store, (Section.NOTES,))
        for old in (r for r in reels if r.note_text is not None):
            note = store.get_note(old.shortcode)
            built = scratch.kb_path / "notes" / note_name(old.shortcode, note.tool) if note else None
            if built is None or not built.exists():
                differences.append(f"{old.shortcode}: no note was built from the database")
                continue
            if _meaning(built.read_text()) != _meaning(old.note_text):
                differences.append(f"{old.shortcode}: text differs")
    return tuple(differences)


def migrate(cfg: Config, now: datetime) -> MigrationReport:
    reels = read_legacy(cfg)
    backup = back_up(cfg.db_path, now)
    added = {status: 0 for status in Status}
    with Store(cfg.db_path) as store:
        for old in reels:
            if store.import_reel(*to_writes(old)):
                added[old.status] += 1
        counts = store.status_counts()
        differences = compare_notes(cfg, store, reels)
    return MigrationReport(added, counts, tuple(w for r in reels for w in r.warnings), differences, backup)
