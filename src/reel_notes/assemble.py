"""Build the final note from a writer's BODY file plus fields derived from the reel row, and store it."""
import re
from pathlib import Path

from .config import Config
from .kb import cleanup_media
from .notes import front_matter, parse_front_matter, parse_note, validate_note, without_comments
from .store import NoteRecord, Status, Store

WRITER_KEYS = ("tool", "summary", "area", "topics", "type", "tags")
REPO_URL = re.compile(r"(?<![\w.-])(?:https?://)?((?:www\.)?(?:github\.com|gitlab\.com|pypi\.org|npmjs\.com)/[^\s)\]>\"'<,;]+)")


class AssembleError(Exception):
    def __init__(self, problems: list[str]):
        super().__init__("; ".join(problems))
        self.problems = problems


def find_repo_links(*texts: str) -> list[str]:
    links = []
    for text in texts:
        for match in REPO_URL.finditer(text):
            links.append("https://" + match.group(1).rstrip(".:!?"))
    return list(dict.fromkeys(links))


def _writer_problems(meta: dict) -> list[str]:
    problems = [f"missing front matter key: {k}" for k in WRITER_KEYS if meta.get(k) in (None, "") or (meta.get(k) == [] and k != "tags")]
    for key in ("tool", "summary", "area", "type"):
        if key in meta and meta[key] not in (None, "") and not isinstance(meta[key], str):
            problems.append(f"{key} must be text")
    for key in ("topics", "tags"):
        if meta.get(key) not in (None, []) and not (isinstance(meta[key], list) and all(isinstance(v, str) for v in meta[key])):
            problems.append(f"{key} must be a list such as [a, b]")
    return problems


def fold_overview(body: str) -> str:
    """Merge overview bullets beyond the fifth into the fifth, since validation caps the list at five."""
    head, sep, rest = body.partition("## Overview\n")
    overview, sep2, tail = rest.partition("## Runbook")
    if not sep or not sep2:
        return body
    lines = overview.rstrip("\n").split("\n")
    bullets = [line for line in lines if line.startswith("- ")]
    if len(bullets) <= 5:
        return body
    folded = bullets[:4] + ["; ".join([bullets[4]] + [b[2:] for b in bullets[5:]])]
    return head + sep + "\n".join(folded) + "\n" + sep2 + tail


def assemble_note(cfg: Config, store: Store, shortcode: str, body_file: Path) -> NoteRecord:
    reel, extraction = store.get_reel(shortcode), store.get_extraction(shortcode)
    if reel is None or extraction is None:
        raise AssembleError([f"no extraction for {shortcode}: run extract first"])
    if reel.status is not Status.EXTRACTED:
        raise AssembleError([f"{shortcode} is {reel.status}, only an extracted reel can be given a note"])
    meta, body = parse_front_matter(body_file.read_text())
    problems = _writer_problems(meta)
    if problems:
        raise AssembleError(problems)
    body = fold_overview(body)
    body = "\n".join(line for line in without_comments(body).splitlines() if not line.startswith("Transcript:"))
    derived = {"source_url": reel.url, "author": reel.author, "saved_date": reel.saved_date,
               "repo_links": find_repo_links(reel.caption, extraction.ocr_text), "thumbnail": f"thumbs/{shortcode}.jpg"}
    values = {**{k: meta[k] for k in WRITER_KEYS}, **derived}
    text = f"---\n{front_matter(values)}\n---\n{body.strip()}\nTranscript: [{shortcode}](../transcripts/{shortcode}.txt)\n"
    problems = validate_note(text)
    if problems:
        raise AssembleError(problems)
    note = parse_note(text)
    record = NoteRecord(shortcode, meta["tool"], note.title, meta["summary"], meta["area"], meta["type"], note.overview,
                        note.runbook, tuple(derived["repo_links"]), tuple(meta["topics"]), tuple(meta.get("tags") or ()))
    store.store_note(record)
    cleanup_media(cfg, shortcode)
    return record
