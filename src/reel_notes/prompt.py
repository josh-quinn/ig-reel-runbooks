from .config import Config
from .notes import note_markdown
from .store import NoteView

GOAL = """\
I saved an Instagram reel to try what it shows. Build a fuller runbook from the note and sources below so I can
act on it today.

Write it in ADHD-friendly style: the first action first, numbered steps of one bounded action each, a time
estimate per step or tab, a way to check each step worked, at most 5 items per list, one next action at the end.
Keep one `### Tab: <name>` per repo, tool, phase or action.

Rules:
- Read the transcript and the caption first and verify every claim in the note against them. Fix what they contradict.
- Where the sources do not say (a command, version, link), write "not shown in the video" instead of guessing.
  List those gaps at the end so I can fill them in.
- Do not invent commands or links. If you check the live docs, say which page you used."""


def develop_prompt(cfg: Config, view: NoteView) -> str:
    reel = view.reel
    return "\n".join([
        GOAL, "", f"Source URL: {reel.url}",
        f"Caption: {reel.caption or 'not available'}",
        f"Transcript file: {cfg.kb_path / 'transcripts' / f'{reel.shortcode}.txt'}",
        "", "Note:", "", note_markdown(view),
    ])
