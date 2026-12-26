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


ALLOWED = ("notes/*.md", "transcripts/*.txt", "by-tool/*.md", "by-topic/*.md", "thumbs/*.jpg", "logs/*", "INDEX.md", "reel-runbooks.db", "reel-runbooks.db.bak-*", "reel-runbooks.db-wal", "reel-runbooks.db-shm")
# What the site of an older version was made of. It is no longer a view, and the tool does not delete what it no longer owns.
OLD_SITE = ("site/*.html", "site/*.css", "site/*.js")


def scan_kb(kb: Path) -> list[str]:
    files = sorted(p.relative_to(kb) for p in kb.rglob("*") if p.is_file())
    site = [p for p in files if any(p.match(pattern) for pattern in OLD_SITE)]
    problems = [f"unexpected file in KB: {p}" for p in files
                if p not in site and not any(p.match(pattern) for pattern in ALLOWED)]
    return problems + (["site/ was made by an older version and can be deleted"] if site else [])
