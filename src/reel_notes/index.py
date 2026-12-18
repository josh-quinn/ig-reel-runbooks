from pathlib import Path

from .kb import slugify
from .notes import parse_front_matter


def _fields(meta: dict) -> str:
    return (f"area: {meta.get('area', '')}; type: {meta.get('type', '')}; "
            f"topics: {', '.join(meta.get('topics', []))}; tags: {', '.join(meta.get('tags', []))}")


def _write_group(directory: Path, groups: dict[str, list[tuple[Path, dict]]]) -> None:
    directory.mkdir(exist_ok=True)
    for stale in directory.glob("*.md"):
        stale.unlink()
    for name, members in groups.items():
        body = [f"# {name}", ""] + [f"- [{p.stem}](../notes/{p.name}) - {_fields(meta)}" for p, meta in members]
        (directory / f"{slugify(name)}.md").write_text("\n".join(body) + "\n")


def build_index(kb: Path) -> None:
    notes = [(path, parse_front_matter(path.read_text())[0]) for path in sorted((kb / "notes").glob("*.md"))]
    lines = ["# Reel notes", ""]
    by_tool: dict[str, list[tuple[Path, dict]]] = {}
    by_topic: dict[str, list[tuple[Path, dict]]] = {}
    for path, meta in notes:
        tool = meta.get("tool", path.stem)
        lines.append(f"- [{tool}](notes/{path.name}) - {meta.get('summary', '')} ({_fields(meta)})")
        by_tool.setdefault(tool, []).append((path, meta))
        for topic in meta.get("topics", []):
            by_topic.setdefault(topic, []).append((path, meta))
    (kb / "INDEX.md").write_text("\n".join(lines) + "\n")
    _write_group(kb / "by-tool", by_tool)
    _write_group(kb / "by-topic", by_topic)


def kb_vocab(kb: Path) -> tuple[list[str], list[str]]:
    """Topics and tags already used in the KB, so the note writer reuses them."""
    metas = [parse_front_matter(p.read_text())[0] for p in sorted((kb / "notes").glob("*.md"))]
    topics = sorted({t for m in metas for t in m.get("topics", [])})
    tags = sorted({t for m in metas for t in m.get("tags", [])})
    return topics, tags
