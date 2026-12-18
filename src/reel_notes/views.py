"""Build every view (notes, transcripts, thumbnails, index pages, site) from the database, rewriting only what changed."""
from dataclasses import dataclass
from enum import StrEnum

from .config import Config
from .index import index_files
from .kb import note_name
from .notes import note_markdown
from .site import site_files
from .store import NoteView, Store


class Section(StrEnum):
    NOTES = "notes"
    INDEX = "index"
    SITE = "site"


# The folders each section owns: files there that the database no longer explains are removed.
OWNED: dict[Section, tuple[str, ...]] = {
    Section.NOTES: ("notes/*.md", "transcripts/*.txt", "thumbs/*.jpg"),
    Section.INDEX: ("by-tool/*.md", "by-topic/*.md"),
    Section.SITE: ("site/*.html",),
}


@dataclass(frozen=True)
class BuildResult:
    notes: int
    written: int
    unchanged: int
    removed: int


def _render(cfg: Config, views: list[NoteView], section: Section) -> dict[str, bytes]:
    if section is Section.NOTES:
        files = {}
        for view in views:
            code = view.reel.shortcode
            files[f"notes/{note_name(code, view.note.tool)}"] = note_markdown(view).encode()
            files[f"transcripts/{code}.txt"] = view.transcript.encode()
            if view.thumbnail is not None:
                files[f"thumbs/{code}.jpg"] = view.thumbnail
        return files
    texts = index_files(views) if section is Section.INDEX else site_files(cfg, views)
    return {path: text.encode() for path, text in texts.items()}


def build(cfg: Config, store: Store, sections: tuple[Section, ...] = tuple(Section)) -> BuildResult:
    views = store.noted_views()
    written = unchanged = removed = 0
    for section in sections:
        files = _render(cfg, views, section)
        for relative, data in files.items():
            path = cfg.kb_path / relative
            if path.exists() and path.read_bytes() == data:
                unchanged += 1
                continue
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
            written += 1
        for pattern in OWNED[section]:
            for stale in cfg.kb_path.glob(pattern):
                if stale.relative_to(cfg.kb_path).as_posix() not in files:
                    stale.unlink()
                    removed += 1
    return BuildResult(len(views), written, unchanged, removed)
