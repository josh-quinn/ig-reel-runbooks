"""Ranked full-text search over stored notes."""
from dataclasses import dataclass

from .store import Store


@dataclass(frozen=True)
class SearchFilters:
    area: str | None = None
    topic: str | None = None
    type: str | None = None
    tag: str | None = None
    creator: str | None = None
    date_from: str | None = None
    date_to: str | None = None


@dataclass(frozen=True)
class SearchHit:
    shortcode: str
    tool: str
    title: str
    snippet: str


def match_query(words: list[str]) -> str:
    """Every word as a quoted phrase, so FTS operators and punctuation in user input are plain text."""
    return " ".join('"' + word.replace('"', '""') + '"' for word in words)


def search(store: Store, words: list[str], filters: SearchFilters = SearchFilters(), limit: int = 20) -> list[SearchHit]:
    conditions, params = [], []
    for sql, value in (
        ("n.area = ?", filters.area), ("n.type = ?", filters.type), ("r.author = ?", filters.creator),
        ("r.saved_date >= ?", filters.date_from), ("r.saved_date <= ?", filters.date_to),
        ("EXISTS (SELECT 1 FROM note_topics t WHERE t.shortcode = n.shortcode AND t.value = ?)", filters.topic),
        ("EXISTS (SELECT 1 FROM note_tags g WHERE g.shortcode = n.shortcode AND g.value = ?)", filters.tag),
    ):
        if value is not None:
            conditions.append(sql)
            params.append(value)
    rows = store.conn.execute(
        "SELECT n.shortcode, n.tool, n.title, snippet(notes_fts, -1, '[', ']', '...', 12) "  # nosec B608 - fixed fragments, values bound with ?
        "FROM notes_fts JOIN notes n ON n.shortcode = notes_fts.shortcode JOIN reels r ON r.shortcode = n.shortcode "
        "WHERE notes_fts MATCH ?" + "".join(f" AND {c}" for c in conditions) + " ORDER BY bm25(notes_fts), n.shortcode LIMIT ?",
        (match_query(words), *params, limit),
    )
    return [SearchHit(*row) for row in rows]
