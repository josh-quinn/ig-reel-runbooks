"""The one database that holds every fact about every saved reel."""

import json
import sqlite3
import time
from contextlib import contextmanager
from dataclasses import dataclass
from datetime import UTC, datetime
from enum import StrEnum
from pathlib import Path

SCHEMA_VERSION = 1
BUSY_TIMEOUT_MS = 30_000


class Status(StrEnum):
    SAVED = "saved"
    DOWNLOADED = "downloaded"
    EXTRACTED = "extracted"
    NOTED = "noted"
    SKIPPED = "skipped"
    UNAVAILABLE = "unavailable"


# The only place that says which status moves are legal. skipped and unavailable
# are exits from any state before noted. skipped is final; unavailable can go back
# to saved so the user can retry it.
MOVES: dict[Status, frozenset[Status]] = {
    Status.SAVED: frozenset({Status.DOWNLOADED, Status.SKIPPED, Status.UNAVAILABLE}),
    Status.DOWNLOADED: frozenset({Status.EXTRACTED, Status.SKIPPED, Status.UNAVAILABLE}),
    Status.EXTRACTED: frozenset({Status.NOTED, Status.SKIPPED, Status.UNAVAILABLE}),
    Status.NOTED: frozenset(),
    Status.SKIPPED: frozenset(),
    Status.UNAVAILABLE: frozenset({Status.SAVED}),
}


# The legal route from a new reel to each status; import_reel records one event per step.
ROUTES: dict[Status, tuple[Status, ...]] = {
    Status.SAVED: (Status.SAVED,),
    Status.DOWNLOADED: (Status.SAVED, Status.DOWNLOADED),
    Status.EXTRACTED: (Status.SAVED, Status.DOWNLOADED, Status.EXTRACTED),
    Status.NOTED: (Status.SAVED, Status.DOWNLOADED, Status.EXTRACTED, Status.NOTED),
    Status.SKIPPED: (Status.SAVED, Status.SKIPPED),
}
class IllegalMove(ValueError):
    pass


class SchemaTooNew(RuntimeError):
    pass


def advance(current: Status, target: Status) -> Status:
    if target not in MOVES[current]:
        raise IllegalMove(f"cannot move a reel from {current} to {target}")
    return target


@dataclass(frozen=True)
class ReelRecord:
    shortcode: str
    url: str
    author: str = ""
    caption: str = ""
    saved_date: str = ""
    status: Status = Status.SAVED
    status_at: str = ""
    source_export: str = ""


@dataclass(frozen=True)
class Extraction:
    shortcode: str
    transcript: str
    ocr_text: str
    thumbnail: bytes | None = None


@dataclass(frozen=True)
class NoteRecord:
    shortcode: str
    tool: str
    title: str
    summary: str
    area: str
    type: str
    overview: str
    runbook: str
    repo_links: tuple[str, ...] = ()
    topics: tuple[str, ...] = ()
    tags: tuple[str, ...] = ()
    updated_at: str = ""


@dataclass(frozen=True)
class NoteView:
    """Everything the views need to show one noted reel."""
    reel: ReelRecord
    note: NoteRecord
    transcript: str
    thumbnail: bytes | None


SCHEMA = """
CREATE TABLE IF NOT EXISTS reels (
    shortcode TEXT PRIMARY KEY, url TEXT NOT NULL, author TEXT NOT NULL, caption TEXT NOT NULL,
    saved_date TEXT NOT NULL, status TEXT NOT NULL, status_at TEXT NOT NULL, source_export TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS extractions (
    shortcode TEXT PRIMARY KEY REFERENCES reels(shortcode),
    transcript TEXT NOT NULL, ocr_text TEXT NOT NULL, thumbnail BLOB);
CREATE TABLE IF NOT EXISTS notes (
    shortcode TEXT PRIMARY KEY REFERENCES reels(shortcode),
    tool TEXT NOT NULL, title TEXT NOT NULL, summary TEXT NOT NULL, area TEXT NOT NULL, type TEXT NOT NULL,
    overview TEXT NOT NULL, runbook TEXT NOT NULL, repo_links TEXT NOT NULL, updated_at TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS note_topics (shortcode TEXT NOT NULL REFERENCES reels(shortcode), value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS note_tags (shortcode TEXT NOT NULL REFERENCES reels(shortcode), value TEXT NOT NULL);
CREATE TABLE IF NOT EXISTS status_events (
    shortcode TEXT NOT NULL REFERENCES reels(shortcode), status TEXT NOT NULL, at TEXT NOT NULL);
CREATE VIRTUAL TABLE IF NOT EXISTS notes_fts USING fts5(shortcode UNINDEXED, title, summary, author, overview, runbook);
"""


def check_database(path: Path) -> list[str]:
    """Problems found by SQLite's integrity check; an absent database has none. Opens read-only, never creates."""
    if not path.exists():
        return []
    try:
        conn = sqlite3.connect(f"file:{path}?mode=ro", uri=True)
        try:
            results = [r[0] for r in conn.execute("PRAGMA integrity_check")]
        finally:
            conn.close()
    except sqlite3.DatabaseError as err:
        return [f"database {path} is damaged: {err}"]
    return [] if results == ["ok"] else [f"database {path} failed integrity_check: {r}" for r in results]


def _now() -> str:
    return datetime.now(UTC).isoformat(timespec="seconds")


class Store:
    def __init__(self, path: Path):
        self.path = Path(path)
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.conn = sqlite3.connect(self.path, timeout=BUSY_TIMEOUT_MS / 1000, isolation_level=None)
        try:
            self._open()
        except BaseException:
            self.conn.close()
            raise

    def _open(self) -> None:
        # Read the version before any pragma that writes, so a newer file stays untouched.
        found = self.conn.execute("PRAGMA user_version").fetchone()[0]
        if found > SCHEMA_VERSION:
            raise SchemaTooNew(f"database schema is version {found} but this tool supports up to version {SCHEMA_VERSION}; upgrade reel-runbooks")
        self.conn.execute(f"PRAGMA busy_timeout = {BUSY_TIMEOUT_MS}")
        self._enable_wal()
        self.conn.execute("PRAGMA foreign_keys = ON")
        with self._tx():
            # Re-read inside the write lock: a concurrent opener may have created the schema.
            if self.conn.execute("PRAGMA user_version").fetchone()[0] < SCHEMA_VERSION:
                for statement in SCHEMA.split(";\n"):
                    if statement.strip():
                        self.conn.execute(statement)
                self.conn.execute(f"PRAGMA user_version = {SCHEMA_VERSION}")

    def _enable_wal(self) -> None:
        # Switching journal mode ignores the busy timeout when several processes open a fresh file at once.
        deadline = time.monotonic() + BUSY_TIMEOUT_MS / 1000
        while True:
            try:
                self.conn.execute("PRAGMA journal_mode = WAL")
                return
            except sqlite3.OperationalError:
                if time.monotonic() > deadline:
                    raise
                time.sleep(0.01)

    def close(self) -> None:
        self.conn.close()

    def __enter__(self) -> "Store":
        return self

    def __exit__(self, *_exc) -> None:
        self.close()

    @contextmanager
    def _tx(self):
        self.conn.execute("BEGIN IMMEDIATE")
        try:
            yield
        except BaseException:
            self.conn.execute("ROLLBACK")
            raise
        self.conn.execute("COMMIT")

    def _move(self, shortcode: str, target: Status) -> None:
        row = self.conn.execute("SELECT status FROM reels WHERE shortcode = ?", (shortcode,)).fetchone()
        if row is None:
            raise KeyError(shortcode)
        advance(Status(row[0]), target)
        at = _now()
        self.conn.execute("UPDATE reels SET status = ?, status_at = ? WHERE shortcode = ?", (target, at, shortcode))
        self.conn.execute("INSERT INTO status_events VALUES (?, ?, ?)", (shortcode, target, at))

    def add_reel(self, reel: ReelRecord) -> bool:
        """Insert a reel; a shortcode already held keeps its row and status. True if added."""
        at = _now()
        with self._tx():
            cur = self.conn.execute(
                "INSERT INTO reels VALUES (?, ?, ?, ?, ?, ?, ?, ?) ON CONFLICT (shortcode) DO NOTHING",
                (reel.shortcode, reel.url, reel.author, reel.caption, reel.saved_date, reel.status, at, reel.source_export),
            )
            if cur.rowcount:
                self.conn.execute("INSERT INTO status_events VALUES (?, ?, ?)", (reel.shortcode, reel.status, at))
        return bool(cur.rowcount)

    def move(self, shortcode: str, target: Status) -> None:
        with self._tx():
            self._move(shortcode, target)

    def get_reel(self, shortcode: str) -> ReelRecord | None:
        row = self.conn.execute(
            "SELECT shortcode, url, author, caption, saved_date, status, status_at, source_export FROM reels WHERE shortcode = ?",
            (shortcode,),
        ).fetchone()
        return ReelRecord(*row[:5], Status(row[5]), *row[6:]) if row else None

    def next_reels(self, count: int, statuses: tuple[Status, ...] = (Status.SAVED,)) -> list[ReelRecord]:
        """The newest reels (by saved date) in any of the given statuses."""
        marks = ", ".join("?" * len(statuses))
        rows = self.conn.execute(
            "SELECT shortcode, url, author, caption, saved_date, status, status_at, source_export FROM reels "  # nosec B608 - only ? marks are interpolated
            f"WHERE status IN ({marks}) ORDER BY saved_date DESC, shortcode LIMIT ?",
            (*statuses, count),
        )
        return [ReelRecord(*r[:5], Status(r[5]), *r[6:]) for r in rows]

    def status_counts(self) -> dict[Status, int]:
        counts = {s: 0 for s in Status}
        for status, n in self.conn.execute("SELECT status, COUNT(*) FROM reels GROUP BY status"):
            counts[Status(status)] = n
        return counts

    def import_reel(self, reel: ReelRecord, extraction: Extraction | None = None, note: NoteRecord | None = None) -> bool:
        """Add a reel that already reached reel.status elsewhere, with its rows and one event per legal step, in one transaction.

        A shortcode already held is left untouched. True if added. advance() still guards every step."""
        at = _now()
        with self._tx():
            if self.conn.execute("SELECT 1 FROM reels WHERE shortcode = ?", (reel.shortcode,)).fetchone():
                return False
            route = ROUTES[reel.status]
            self.conn.execute("INSERT INTO reels VALUES (?, ?, ?, ?, ?, ?, ?, ?)",
                              (reel.shortcode, reel.url, reel.author, reel.caption, reel.saved_date, reel.status, at, reel.source_export))
            self.conn.execute("INSERT INTO status_events VALUES (?, ?, ?)", (reel.shortcode, route[0], at))
            for current, target in zip(route, route[1:], strict=False):
                advance(current, target)
                self.conn.execute("INSERT INTO status_events VALUES (?, ?, ?)", (reel.shortcode, target, at))
            if extraction:
                self._insert_extraction(extraction)
            if note:
                self._insert_note(note, at)
        return True

    def _insert_extraction(self, extraction: Extraction) -> None:
        self.conn.execute(
            "INSERT OR REPLACE INTO extractions VALUES (?, ?, ?, ?)",
            (extraction.shortcode, extraction.transcript, extraction.ocr_text, extraction.thumbnail),
        )

    def store_extraction(self, extraction: Extraction) -> None:
        with self._tx():
            self._move(extraction.shortcode, Status.EXTRACTED)
            self._insert_extraction(extraction)

    def get_extraction(self, shortcode: str) -> Extraction | None:
        row = self.conn.execute(
            "SELECT shortcode, transcript, ocr_text, thumbnail FROM extractions WHERE shortcode = ?", (shortcode,)
        ).fetchone()
        return Extraction(row[0], row[1], row[2], row[3]) if row else None

    def store_note(self, note: NoteRecord) -> None:
        """Note rows, FTS row and the move to noted commit together or not at all."""
        with self._tx():
            self._move(note.shortcode, Status.NOTED)
            self._insert_note(note, _now())

    def _insert_note(self, note: NoteRecord, at: str) -> None:
        self.conn.execute(
            "INSERT INTO notes VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)",
            (note.shortcode, note.tool, note.title, note.summary, note.area, note.type,
             note.overview, note.runbook, json.dumps(list(note.repo_links)), at),
        )
        self.conn.executemany("INSERT INTO note_topics VALUES (?, ?)", ((note.shortcode, t) for t in note.topics))
        self.conn.executemany("INSERT INTO note_tags VALUES (?, ?)", ((note.shortcode, t) for t in note.tags))
        self.conn.execute(
            "INSERT INTO notes_fts SELECT ?, ?, ?, author, ?, ? FROM reels WHERE shortcode = ?",
            (note.shortcode, note.title, note.summary, note.overview, note.runbook, note.shortcode),
        )

    def vocab(self) -> tuple[list[str], list[str]]:
        """Topics and tags already used by stored notes, so the note writer reuses them."""
        values = lambda table: [r[0] for r in self.conn.execute(f"SELECT DISTINCT value FROM {table} ORDER BY value")]  # noqa: E731  # nosec B608 - table is one of two literals
        return values("note_topics"), values("note_tags")

    def get_note(self, shortcode: str) -> NoteRecord | None:
        row = self.conn.execute(
            "SELECT shortcode, tool, title, summary, area, type, overview, runbook, repo_links, updated_at FROM notes WHERE shortcode = ?",
            (shortcode,),
        ).fetchone()
        if row is None:
            return None
        values = lambda table: tuple(  # noqa: E731
            r[0] for r in self.conn.execute(f"SELECT value FROM {table} WHERE shortcode = ? ORDER BY rowid", (shortcode,))  # nosec B608 - table is one of two literals
        )
        return NoteRecord(*row[:8], tuple(json.loads(row[8])), values("note_topics"), values("note_tags"), row[9])

    def get_view(self, shortcode: str) -> NoteView | None:
        reel, note = self.get_reel(shortcode), self.get_note(shortcode)
        if reel is None or note is None:
            return None
        extraction = self.get_extraction(shortcode)
        return NoteView(reel, note, extraction.transcript if extraction else "", extraction.thumbnail if extraction else None)

    def noted_views(self) -> list[NoteView]:
        """One view per noted reel, ordered by shortcode."""
        codes = [r[0] for r in self.conn.execute("SELECT shortcode FROM reels WHERE status = ? ORDER BY shortcode", (Status.NOTED,))]
        return [view for view in map(self.get_view, codes) if view]
