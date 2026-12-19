import json
import re
from dataclasses import dataclass
from pathlib import Path

import yaml

from .bundle import Bundle
from .store import NoteView
from .taxonomy import Taxonomy, load_taxonomy

TEMPLATE = Path(__file__).with_name("note_template.md")
TAB_BLOCK = re.compile(r"(?m)^(### Tab: .*?)(?=^Transcript:)", re.S)
COMMENT = re.compile(r"<!--.*?-->")
MAX_TAB_WORDS = 2
REQUIRED_KEYS = ("source_url", "author", "saved_date", "tool", "area", "topics", "type", "tags", "repo_links",
                 "thumbnail", "summary")
MAX_LIST = 5


@dataclass(frozen=True)
class Tab:
    name: str
    time: str
    first_action: str
    steps: list[str]
    check: str
    gotchas: list[str]


@dataclass(frozen=True)
class ParsedTab:
    name: str
    body: str


@dataclass(frozen=True)
class ParsedNote:
    meta: dict
    shortcode: str
    title: str
    overview: str
    tabs: list[ParsedTab]
    runbook: str = ""


def render_note(bundle: Bundle, tool: str, summary: str, area: str, topics: list[str], type: str, tags: list[str],
                repo_links: list[str], overview: list[str], tabs: list[Tab]) -> str:
    head, tab_template, tail = re.split(TAB_BLOCK, TEMPLATE.read_text())
    rendered = "".join(
        tab_template.format(
            name=t.name, time=t.time, first_action=t.first_action, check=t.check,
            steps="\n".join(f"{i}. {s}" for i, s in enumerate(t.steps, 1)),
            gotchas="\n".join(f"- {g}" for g in t.gotchas),
        )
        for t in tabs
    )
    return (head + rendered + tail).format(
        source_url=json.dumps(bundle.url), author=json.dumps(bundle.author), saved_date=json.dumps(bundle.saved_date),
        tool=json.dumps(tool), area=json.dumps(area), topics=json.dumps(topics), type=json.dumps(type),
        tags=json.dumps(tags), repo_links=json.dumps(repo_links), thumbnail=json.dumps(f"thumbs/{bundle.shortcode}.jpg"),
        summary=json.dumps(summary), title=tool, overview="\n".join(f"- {o}" for o in overview),
        shortcode=bundle.shortcode,
    )


def front_matter(values: dict) -> str:
    return "\n".join(f"{key}: {json.dumps(values[key])}" for key in REQUIRED_KEYS)


def note_markdown(view: NoteView) -> str:
    """The note file for one stored reel: what render_note wrote, built from rows instead of a bundle."""
    reel, note = view.reel, view.note
    front = front_matter({
        "source_url": reel.url, "author": reel.author, "saved_date": reel.saved_date, "tool": note.tool, "area": note.area,
        "topics": list(note.topics), "type": note.type, "tags": list(note.tags), "repo_links": list(note.repo_links),
        "thumbnail": f"thumbs/{reel.shortcode}.jpg", "summary": note.summary})
    return (f"---\n{front}\n---\n# {note.title}\n## Overview\n{note.overview}\n## Runbook\n{note.runbook}\n"
            f"Transcript: [{reel.shortcode}](../transcripts/{reel.shortcode}.txt)\n")


def parse_front_matter(text: str) -> tuple[dict, str]:
    if not text.startswith("---\n"):
        return {}, text
    head, sep, body = text[4:].partition("\n---\n")
    if not sep:
        return {}, text
    try:
        meta = yaml.safe_load(head)
    except yaml.YAMLError:
        meta = yaml.safe_load("\n".join(_quote_plain_value(line) for line in head.splitlines()))
    return (meta if isinstance(meta, dict) else {}), body
def _quote_plain_value(line: str) -> str:
    """Quote a `key: text` line whose text holds a colon or other YAML syntax, so writers' prose parses."""
    key, sep, value = line.partition(": ")
    value = value.strip()
    if not sep or value[:1] in ("[", '"', "'", "{") or value in ("true", "false"):
        return line
    return f"{key}: {json.dumps(value)}"


def without_comments(body: str) -> str:
    """Drop HTML comments (copied template markers) outside code fences."""
    out, fenced = [], False
    for line in body.splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
        out.append(line if fenced else COMMENT.sub("", line))
    return "\n".join(out)


def parse_note(text: str) -> ParsedNote:
    meta, body = parse_front_matter(text)
    body = without_comments(body)
    title = next((m.group(1) for m in re.finditer(r"^# (.+)$", body, re.M)), "")
    overview = re.search(r"^## Overview\n(.*?)(?=^## |\Z)", body, re.M | re.S)
    runbook = re.search(r"^## Runbook\n(.*?)(?=^## |^Transcript:|\Z)", body, re.M | re.S)
    link = re.search(r"^Transcript: \[([^\]]+)\]", body, re.M)
    return ParsedNote(meta, link.group(1) if link else "", title, overview.group(1).strip() if overview else "",
                      split_tabs(runbook.group(1) if runbook else ""), runbook.group(1).strip() if runbook else "")


def split_tabs(runbook: str) -> list[ParsedTab]:
    tabs = re.split(r"^### Tab: ", runbook, flags=re.M)[1:]
    return [ParsedTab(t.split("\n", 1)[0].strip(), t.split("\n", 1)[1] if "\n" in t else "") for t in tabs]


def _outside_fences(text: str) -> list[str]:
    lines, fenced = [], False
    for line in text.splitlines():
        if line.lstrip().startswith("```"):
            fenced = not fenced
        elif not fenced:
            lines.append(line)
    return lines


def _list_problems(where: str, text: str) -> list[str]:
    lines = _outside_fences(text)
    bullets = sum(bool(re.match(r"- ", line)) for line in lines)
    steps = sum(bool(re.match(r"\d+\. ", line)) for line in lines)
    return [f"{where}: more than {MAX_LIST} {kind}" for kind, n in (("bullets", bullets), ("steps", steps)) if n > MAX_LIST]


def _tab_problems(tab: ParsedTab) -> list[str]:
    needs = (("**Time:**", "a time estimate"), ("**First action:**", "a first action"),
             ("**Check it worked:**", "a check"))
    problems = []
    if len(tab.name.split()) > MAX_TAB_WORDS:
        problems.append(f"tab {tab.name}: name has more than {MAX_TAB_WORDS} words; use one or two, action verb first")
    problems += [f"tab {tab.name}: missing {what}" for marker, what in needs if marker not in tab.body]
    if not re.search(r"^1\. ", tab.body, re.M):
        problems.append(f"tab {tab.name}: missing numbered steps")
    return problems + _list_problems(f"tab {tab.name}", tab.body)


def _meta_problems(meta: dict, taxonomy: Taxonomy) -> list[str]:
    problems = [f"missing front matter key: {k}" for k in REQUIRED_KEYS if k not in meta]
    for key, allowed in (("area", taxonomy.areas), ("type", taxonomy.types)):
        if key in meta and meta[key] not in allowed:
            problems.append(f"{key} {meta[key]!r} is not allowed; use one of: {', '.join(allowed)}")
    if "topics" in meta and not (isinstance(meta["topics"], list) and meta["topics"]):
        problems.append("topics needs at least one topic")
    if "thumbnail" in meta and not meta["thumbnail"]:
        problems.append("thumbnail path is empty")
    return problems


def validate_note(text: str, taxonomy: Taxonomy | None = None) -> list[str]:
    note = parse_note(text)
    _, body = parse_front_matter(text)
    problems = _meta_problems(note.meta, taxonomy or load_taxonomy())
    if any(COMMENT.search(line) for line in _outside_fences(body)):
        problems.append("note contains an HTML comment marker such as <!-- tab -->; never write comment markers")
    problems += [f"missing section: {s}" for s in ("Overview", "Runbook") if f"## {s}" not in body]
    problems += _list_problems("overview", note.overview)
    if "## Runbook" in body and not note.tabs:
        problems.append("Runbook needs at least one tab ('### Tab: <name>')")
    for tab in note.tabs:
        problems += _tab_problems(tab)
    if "transcripts/" not in body:
        problems.append("missing transcript link")
    return problems
