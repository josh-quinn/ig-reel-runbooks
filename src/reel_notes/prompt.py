import json
from pathlib import Path

from .config import Config
from .notes import parse_front_matter, parse_note

GOAL = """\
I saved an Instagram reel to try what it shows. Build a fuller runbook from the note and sources below so I can
act on it today.

Write it in ADHD-friendly style: the first action first, numbered steps of one bounded action each, a time
estimate per step or tab, a way to check each step worked, at most 5 items per list, one next action at the end.
Keep one `### Tab: <name>` per repo, tool, phase or action.

Rules:
- Read the transcript and the bundle first and verify every claim in the note against them. Fix what they contradict.
- Where the sources do not say (a command, version, link), write "not shown in the video" instead of guessing.
  List those gaps at the end so I can fill them in.
- Do not invent commands or links. If you check the live docs, say which page you used."""


def note_path_for(cfg: Config, shortcode: str) -> Path | None:
    notes = sorted((cfg.kb_path / "notes").glob(f"{shortcode}-*.md"))
    return next((p for p in notes if parse_note(p.read_text()).shortcode == shortcode), None)


def develop_prompt(cfg: Config, shortcode: str) -> str:
    path = note_path_for(cfg, shortcode)
    if path is None:
        raise FileNotFoundError(f"no note for {shortcode}")
    note = path.read_text()
    meta, _ = parse_front_matter(note)
    bundle = cfg.work_path / "bundles" / f"{shortcode}.json"
    caption = json.loads(bundle.read_text()).get("caption", "") if bundle.exists() else ""
    return "\n".join([
        GOAL, "", f"Source URL: {meta.get('source_url', 'not available')}",
        f"Caption: {caption or 'not available'}",
        f"Transcript file: {cfg.kb_path / 'transcripts' / f'{shortcode}.txt'}",
        f"Bundle file (transcript, caption and on-screen text): {bundle}", "", "Note:", "", note,
    ])
