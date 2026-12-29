"""Reads the library for other programs: saved posts, runbooks, folders and tags. It cannot write."""
import math
import sqlite3
from collections import defaultdict
from pathlib import Path
from urllib.parse import quote

from .search import match_query

MOST_HITS = 20
MOST_TAGS = 100
PAGE = 8000
PARTS = ("runbook", "caption", "comments", "transcript", "on_screen")


class NotInLibrary(Exception):
    """What was asked for is not there. The text says what to do instead."""


class Library:
    """The app's tables are there only when the app has been used, and runbooks only when some were made."""

    def __init__(self, path: Path):
        if not path.exists():
            raise NotInLibrary(f"There is no library at {path}. Import an Instagram export first: reel-runbooks import <export>")
        self.conn = sqlite3.connect(f"file:{quote(str(path))}?mode=ro", uri=True, timeout=5)
        self.conn.execute("PRAGMA query_only = ON")
        self.tables = {name for (name,) in self.conn.execute("SELECT name FROM sqlite_master WHERE type = 'table'")}

    def __enter__(self) -> "Library":
        return self

    def __exit__(self, *_exc) -> None:
        self.conn.close()

    def _rows(self, needs: str, sql: str, params=()) -> list[tuple]:
        return self.conn.execute(sql, params).fetchall() if needs in self.tables else []

    def search(self, query: str, folder: str = "", tag: str = "", creator: str = "", only_runbooks: bool = False,
               limit: int = 10, offset: int = 0) -> dict:
        """Items that hold most of the words come first. Without words, the newest saves."""
        codes = self._ranked(query.split()) if query.strip() else self._newest()
        for wanted, holders in ((folder, self._in_folder), (tag, self._with_tag), (creator, self._by_creator)):
            if wanted:
                kept = holders(wanted)
                codes = [code for code in codes if code in kept]
        if only_runbooks:
            made = {code for (code,) in self._rows("notes", "SELECT shortcode FROM notes")}
            codes = [code for code in codes if code in made]
        page = codes[offset:offset + min(limit, MOST_HITS)]
        after = offset + len(page)
        return {"found": len(codes), "items": [self._brief(code) for code in page], "next_offset": after if after < len(codes) else None}

    def _ranked(self, words: list[str]) -> list[str]:
        total = max(len(self._newest()), 1)
        held, scores = defaultdict(set), defaultdict(float)
        for number, word in enumerate(words):
            if not any(c.isalnum() for c in word):
                continue
            start, value = match_query([word]) + "*", word.strip("#@,.;:!?").lower()
            lists = [
                self._rows("posts_fts", "SELECT p.shortcode FROM posts_fts JOIN posts p ON p.id = posts_fts.rowid "
                                        "WHERE posts_fts MATCH ? ORDER BY bm25(posts_fts), p.id", (start,)),
                self._rows("notes_fts", "SELECT shortcode FROM notes_fts WHERE notes_fts MATCH ? ORDER BY bm25(notes_fts), shortcode", (start,)),
                [(code,) for code in sorted(self._with_tag(value))],
            ]
            for found in lists:
                rare = math.log(1 + total / max(len(found), 1))
                for rank, (code,) in enumerate(found):
                    held[code].add(number)
                    scores[code] += rare / (10 + rank)
        return sorted(scores, key=lambda code: (-len(held[code]), -scores[code], code))

    def _newest(self) -> list[str]:
        posts = self._rows("posts", "SELECT shortcode, date(saved_at, 'unixepoch') FROM posts ORDER BY saved_at DESC, id")
        known = {code for code, _ in posts}
        reels = self._rows("reels", "SELECT shortcode, saved_date FROM reels ORDER BY saved_date DESC, shortcode")
        both = posts + [row for row in reels if row[0] not in known]
        return [code for code, _ in sorted(both, key=lambda row: row[1], reverse=True)]

    def _by_creator(self, creator: str) -> set[str]:
        name = creator.lstrip("@").lower()
        found = self._rows("posts", "SELECT shortcode FROM posts WHERE lower(creator) = ?", (name,))
        return {code for (code,) in found + self._rows("reels", "SELECT shortcode FROM reels WHERE lower(author) = ?", (name,))}

    def _with_tag(self, value: str) -> set[str]:
        value = value.strip().lower().replace(" ", "-")
        return {code for (code,) in self._rows("note_tags", "SELECT shortcode FROM note_tags WHERE value = ? UNION "
                                               "SELECT shortcode FROM note_topics WHERE value = ?", (value, value))}

    def _paths(self) -> list[tuple]:
        """Number, section and path of every folder."""
        return self._rows("groups", "WITH RECURSIVE tree (id, section, path) AS (SELECT id, section, name FROM groups WHERE parent_id IS NULL "
                                    "UNION ALL SELECT g.id, g.section, path || ' / ' || g.name FROM tree JOIN groups g ON g.parent_id = tree.id) "
                                    "SELECT id, section, path FROM tree ORDER BY section, path")

    def _in_folder(self, path: str) -> set[str]:
        wanted = path.strip().lower()
        inside = [id for id, _, p in self._paths() if p.lower() == wanted or p.lower().startswith(wanted + " / ")]
        if not inside:
            raise NotInLibrary(f"There is no folder {path!r}. Folders are named by their whole path, as list_folders gives it.")
        marks = ",".join("?" * len(inside))
        found = self._rows("membership", "SELECT p.shortcode FROM membership m JOIN posts p ON p.id = m.post_id "
                                         f"WHERE m.group_id IN ({marks})", inside)  # nosec B608 - only question marks
        return {code for (code,) in found}

    def _post(self, code: str) -> dict:
        """Creator, caption, date and address, from the app's table or from the reels."""
        found = self._rows("posts", "SELECT creator, caption, date(saved_at, 'unixepoch'), url, kind FROM posts WHERE shortcode = ?", (code,))
        found = found or self._rows("reels", "SELECT author, caption, saved_date, url, 'video' FROM reels WHERE shortcode = ?", (code,))
        if not found:
            raise NotInLibrary(f"There is no item {code!r}. Use an id that search_library gave.")
        return dict(zip(("creator", "caption", "saved", "url", "kind"), found[0], strict=True))

    def _brief(self, code: str) -> dict:
        post = self._post(code)
        note = self._rows("notes", "SELECT title, summary FROM notes WHERE shortcode = ?", (code,))
        paths = {id: path for id, _, path in self._paths()}
        held = self._rows("membership", "SELECT group_id FROM membership m JOIN posts p ON p.id = m.post_id WHERE p.shortcode = ?", (code,))
        title, about = note[0] if note else ("", " ".join(post["caption"].split()))
        return {"id": code, "title": title or about[:80], "about": about[:200], "creator": post["creator"], "kind": post["kind"],
                "saved": post["saved"], "has_runbook": bool(note), "folders": sorted({paths[g] for (g,) in held if g in paths}), "url": post["url"]}

    def read(self, code: str, part: str = "", offset: int = 0) -> dict:
        """One part of an item, a page at a time. Without a part, its runbook if it has one, else its caption."""
        texts = {"caption": self._post(code)["caption"]}
        for overview, runbook in self._rows("notes", "SELECT overview, runbook FROM notes WHERE shortcode = ?", (code,)):
            texts["runbook"] = f"{overview}\n\n{runbook}"
        for transcript, on_screen in self._rows("extractions", "SELECT transcript, ocr_text FROM extractions WHERE shortcode = ?", (code,)):
            texts |= {"transcript": transcript, "on_screen": on_screen}
        comments = self._rows("comments", "SELECT c.username, c.text FROM comments c JOIN posts p ON p.id = c.post_id WHERE p.shortcode = ? "
                                          "ORDER BY c.likes DESC, c.created_at", (code,))
        texts["comments"] = "\n".join(f"{name}: {text}" for name, text in comments)
        there = [name for name in PARTS if texts.get(name)]
        part = part or (there[0] if there else "caption")
        if part not in there and part != "caption":
            raise NotInLibrary(f"This item has no {part}. It has: {', '.join(there) or 'nothing to read'}.")
        text = texts[part]
        after = offset + PAGE
        return {"item": self._brief(code), "part": part, "parts": there, "text": text[offset:after], "next_offset": after if after < len(text) else None}

    def folders(self) -> list[dict]:
        counts = dict(self._rows("membership", "SELECT group_id, count(*) FROM membership GROUP BY group_id"))
        return [{"path": path, "section": section, "items": counts.get(id, 0)} for id, section, path in self._paths()]

    def tags(self, start: str = "") -> list[dict]:
        found = self._rows("note_tags", "SELECT value, count(DISTINCT shortcode) FROM (SELECT * FROM note_tags UNION ALL SELECT * FROM note_topics) "
                                        "GROUP BY value ORDER BY 2 DESC, 1")
        start = start.strip().lower()
        return [{"tag": value, "runbooks": count} for value, count in found if value.startswith(start)][:MOST_TAGS]
