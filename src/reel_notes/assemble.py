"""Build the final note from a writer's BODY file plus fields derived from the bundle."""
import json
import re
from pathlib import Path

from .config import Config
from .kb import note_path
from .notes import parse_front_matter, validate_note, without_comments

WRITER_KEYS = ("tool", "summary", "area", "topics", "type", "tags")
FRONT_ORDER = ("source_url", "author", "saved_date", "tool", "area", "topics", "type", "tags", "repo_links",
               "thumbnail", "summary")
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
    bullets = [l for l in lines if l.startswith("- ")]
    if len(bullets) <= 5:
        return body
    folded = bullets[:4] + ["; ".join([bullets[4]] + [b[2:] for b in bullets[5:]])]
    return head + sep + "\n".join(folded) + "\n" + sep2 + tail


def assemble_note(cfg: Config, shortcode: str, body_file: Path) -> Path:
    bundle_path = cfg.work_path / "bundles" / f"{shortcode}.json"
    if not bundle_path.exists():
        raise AssembleError([f"no bundle for {shortcode}: run extract first"])
    bundle = json.loads(bundle_path.read_text())
    meta, body = parse_front_matter(body_file.read_text())
    problems = _writer_problems(meta)
    if problems:
        raise AssembleError(problems)
    body = fold_overview(body)
    body = "\n".join(line for line in without_comments(body).splitlines() if not line.startswith("Transcript:"))
    derived = {"source_url": bundle["url"], "author": bundle["author"], "saved_date": bundle["saved_date"],
               "repo_links": find_repo_links(bundle["caption"], bundle["ocr_text"]), "thumbnail": f"thumbs/{shortcode}.jpg"}
    values = {**{k: meta[k] for k in WRITER_KEYS}, **derived}
    front = "\n".join(f"{key}: {json.dumps(values[key])}" for key in FRONT_ORDER)
    text = f"---\n{front}\n---\n{body.strip()}\nTranscript: [{shortcode}](../transcripts/{shortcode}.txt)\n"
    problems = validate_note(text)
    if problems:
        raise AssembleError(problems)
    path = note_path(cfg.kb_path, shortcode, meta["tool"])
    path.parent.mkdir(parents=True, exist_ok=True)
    for old in path.parent.glob(f"{shortcode}-*.md"):
        old.unlink()
    path.write_text(text)
    return path
