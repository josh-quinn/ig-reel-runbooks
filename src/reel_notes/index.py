from .kb import note_name, slugify
from .store import NoteView


def _fields(view: NoteView) -> str:
    note = view.note
    return f"area: {note.area}; type: {note.type}; topics: {', '.join(note.topics)}; tags: {', '.join(note.tags)}"


def _group_page(name: str, members: list[NoteView]) -> str:
    body = [f"# {name}", ""]
    for view in members:
        file = note_name(view.reel.shortcode, view.note.tool)
        body.append(f"- [{file.removesuffix('.md')}](../notes/{file}) - {_fields(view)}")
    return "\n".join(body) + "\n"


def index_files(views: list[NoteView]) -> dict[str, str]:
    """INDEX.md, by-tool/ and by-topic/ pages as relative path to text."""
    lines = ["# Reel notes", ""]
    by_tool: dict[str, list[NoteView]] = {}
    by_topic: dict[str, list[NoteView]] = {}
    for view in views:
        note = view.note
        lines.append(f"- [{note.tool}](notes/{note_name(view.reel.shortcode, note.tool)}) - {note.summary} ({_fields(view)})")
        by_tool.setdefault(note.tool, []).append(view)
        for topic in note.topics:
            by_topic.setdefault(topic, []).append(view)
    files = {"INDEX.md": "\n".join(lines) + "\n"}
    for folder, groups in (("by-tool", by_tool), ("by-topic", by_topic)):
        files.update({f"{folder}/{slugify(name)}.md": _group_page(name, members) for name, members in groups.items()})
    return files
