import re
import shutil
from pathlib import Path

from .config import Config


def slugify(text: str) -> str:
    slug = re.sub(r"[^a-z0-9]+", "-", text.lower()).strip("-")[:40].strip("-")
    return slug or "untitled"


def note_name(shortcode: str, tool: str) -> str:
    return f"{shortcode}-{slugify(tool)}.md"


def note_path(kb: Path, shortcode: str, tool: str) -> Path:
    return kb / "notes" / note_name(shortcode, tool)


def cleanup_media(cfg: Config, shortcode: str) -> None:
    if cfg.keep_media:
        return
    shutil.rmtree(cfg.work_path / shortcode, ignore_errors=True)
    for video in (cfg.work_path / "downloads").glob(f"{shortcode}.*"):
        video.unlink()


ALLOWED = ("notes/*.md", "transcripts/*.txt", "by-tool/*.md", "by-topic/*.md", "thumbs/*.jpg", "site/*.html", "logs/*", "INDEX.md", "reel-runbooks.db", "reel-runbooks.db.bak-*", "reel-runbooks.db-wal", "reel-runbooks.db-shm")


def scan_kb(kb: Path) -> list[str]:
    files = (p.relative_to(kb) for p in kb.rglob("*") if p.is_file())
    return [f"unexpected file in KB: {p}" for p in sorted(files) if not any(p.match(pattern) for pattern in ALLOWED)]
