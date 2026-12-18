"""Small brief files for note writers.

A writer reads one batch file, then the shared rules and each reel's brief, and writes one BODY file per
reel. Every file stays under MAX_BRIEF_CHARS so the harness's file reader returns it whole.
"""
import re
from dataclasses import asdict, dataclass
from pathlib import Path

from .bundle import Bundle, Reel, build_bundle
from .config import Config
from .store import Store
from .taxonomy import load_taxonomy

MAX_BRIEF_CHARS = 3800  # measured 2026-12-18: a subagent Read returns 4 KB whole, cuts 8 KB and up; see design.md
BATCH_SIZE = 5
PART_RESERVE = 60  # room for the "part i of n" line
VOCAB_CHARS = 1500  # cap on each topic/tag list in the rules

RULES = """\
# Writer rules
For each reel in your batch: read its brief file or files (read every part), then use the Write tool to write ONE
body file at {bodies}/<shortcode>.md. Do not run any command. Do not write anywhere else. Reply `done <shortcode>`
per reel.

## Body format
```
---
tool: <the tool, repo or topic name; becomes the file name>
summary: <one line>
area: <one area>
topics: [<one or more topics>]
type: <one type>
tags: [<free tags>]
---
# <Title>
## Overview
- <what it is and why it is useful; AT MOST 5 bullets in total, count them; no intro bullet>
## Runbook
### Tab: <Action name>
**Time:** <estimate>
**First action:** <the very first thing to do>
1. <one bounded action>
**Check it worked:** <how to tell>
**Gotchas:**
- <gotcha or "not shown in the video">
```
Write nothing else in the front matter: the source URL, author, date, thumbnail, repo links and transcript link
are added by code.

## Vocabulary
areas (pick exactly one): {areas}
types (pick exactly one): {types}
topics already used (reuse one when it fits, invent only if none does): {topics}
tags already used (same rule): {tags}

## Rules
- A mini runbook for someone who wants to try the thing today. Be concrete and complete: put the first action first,
  then 3 to 5 numbered steps of one bounded action each wherever the source supports them (fewer only when it truly
  shows fewer), a way to check it worked, at most 5 items in any list.
- `**Time:**` is always YOUR estimate (for example "about 10 minutes"). Never write "not shown in the video" for Time.
- One `### Tab:` per repo, tool, phase or action the reel covers. A reel naming several tools or families gets a
  tab for each (up to 5; group the rest). Do not merge distinct tools into one tab. Advice or ideas become things
  to try, one tab each.
- Tab names are an action plus its subject, TWO WORDS MAXIMUM (count them; validation rejects three), for example
  `Install skill`, `Try Z3`, `Clone repo`, `Review claims`. Never a bare generic verb such as `Read`, `Try` or `Run`.
  Never put numbers in tab names.
- Example tab:
  ### Tab: Install skill
  **Time:** about 5 minutes
  **First action:** Open a Claude Code session in a terminal.
  1. Add the marketplace with `/plugin marketplace add <source>`.
  2. Install it with `/plugin install last30days`.
  3. Run it on a topic with `/last30days <topic>`.
  **Check it worked:** The command returns one brief that cites more than one platform.
  **Gotchas:**
  - The marketplace source is not shown in the video.
- Never write HTML comments or markers such as `<!-- tab -->`. Never write a Transcript line.
- A command inside a sentence is inline code. Several commands or a snippet: one fenced block per command.
- Write URLs in full (`https://...`).
- Never invent a command, version or link. Write "not shown in the video" where the brief does not say.
"""


@dataclass(frozen=True)
class BriefSet:
    rules: Path
    reels: dict[str, list[Path]]


def _fit(items: list[str], limit: int = VOCAB_CHARS) -> str:
    kept, size = [], 0
    for item in items:
        size += len(item) + 2
        if size > limit:
            break
        kept.append(item)
    return ", ".join(kept) or "none yet"


def _split(text: str, first_room: int, room: int) -> list[str]:
    chunks, limit = [], first_room
    while len(text) > limit:
        cut = text.rfind(" ", 0, limit) + 1 or limit
        chunks.append(text[:cut])
        text, limit = text[cut:], room
    return chunks + [text]


def reel_parts(bundle: dict) -> list[str]:
    hashtags = " ".join(dict.fromkeys(re.findall(r"#\w+", bundle["caption"]))) or "none"
    head = (f"# Reel {bundle['shortcode']}\nOwner: {bundle['author']}\nHashtags: {hashtags}\n\n"
            f"## Caption\n{bundle['caption'] or 'none'}\n\n## On-screen text\n{bundle['ocr_text'] or 'none'}\n\n## Transcript\n")
    cont = f"# Reel {bundle['shortcode']} (continued)\n\n## Transcript\n"
    chunks = _split(bundle["transcript"], MAX_BRIEF_CHARS - len(head) - PART_RESERVE,
                    MAX_BRIEF_CHARS - len(cont) - PART_RESERVE)
    parts = [(head if i == 0 else cont) + chunk for i, chunk in enumerate(chunks)]
    if len(parts) == 1:
        return parts
    return [f"{part}\n\n(part {i} of {len(parts)})" for i, part in enumerate(parts, 1)]


def _stored_bundle(store: Store, shortcode: str) -> Bundle:
    reel, extraction = store.get_reel(shortcode), store.get_extraction(shortcode)
    if reel is None or extraction is None:
        raise KeyError(shortcode)
    return build_bundle(Reel(shortcode, reel.url, reel.author, reel.caption, reel.saved_date),
                        extraction.transcript, extraction.ocr_text.splitlines())


def write_briefs(cfg: Config, store: Store, shortcodes: list[str]) -> BriefSet:
    briefs = cfg.work_path / "briefs"
    briefs.mkdir(parents=True, exist_ok=True)
    taxonomy = load_taxonomy()
    topics, tags = store.vocab()
    rules = briefs / "rules.md"
    rules.write_text(RULES.format(bodies=cfg.work_path / "bodies", areas=", ".join(taxonomy.areas),
                                  types=", ".join(taxonomy.types), topics=_fit(topics), tags=_fit(tags)))
    reels = {}
    for shortcode in shortcodes:
        parts = reel_parts(asdict(_stored_bundle(store, shortcode)))
        names = [f"{shortcode}.md"] if len(parts) == 1 else [f"{shortcode}-p{i}.md" for i in range(1, len(parts) + 1)]
        for name, part in zip(names, parts, strict=True):
            (briefs / name).write_text(part)
        reels[shortcode] = [briefs / name for name in names]
    return BriefSet(rules, reels)


def _next_batch_number(briefs: Path) -> int:
    numbers = [int(p.stem.split("-")[1]) for p in briefs.glob("batch-*.md")]
    return max(numbers, default=0) + 1


def write_batches(cfg: Config, briefs: BriefSet) -> list[Path]:
    directory = briefs.rules.parent
    codes = list(briefs.reels)
    number, paths = _next_batch_number(directory), []
    for start in range(0, len(codes), BATCH_SIZE):
        lines = [f"# Batch {number}", f"Read the rules first: {briefs.rules}", "",
                 "Then, for each reel, read every brief file listed and write the body file:"]
        lines += [f"- {code}: read {', '.join(str(p) for p in briefs.reels[code])}; write {cfg.work_path / 'bodies' / f'{code}.md'}"
                  for code in codes[start:start + BATCH_SIZE]]
        path = directory / f"batch-{number}.md"
        path.write_text("\n".join(lines) + "\n")
        paths.append(path)
        number += 1
    return paths
