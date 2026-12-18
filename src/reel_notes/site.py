import html
import json
from dataclasses import asdict, dataclass
from pathlib import Path

from .config import Config
from .markdown import to_html
from .notes import split_tabs
from .prompt import develop_prompt
from .store import NoteView

WEB = Path(__file__).with_name("web")


@dataclass(frozen=True)
class NoteEntry:
    shortcode: str
    title: str
    summary: str
    area: str
    type: str
    topics: list[str]
    tags: list[str]
    saved_date: str
    author: str
    page: str
    thumbnail: str
    search: str


def _asset(name: str) -> str:
    return (WEB / name).read_text()


def _json(value) -> str:
    """JSON safe inside a script element: no tag or comment can start inside it."""
    return json.dumps(value).replace("<", "\\u003c")


def _page(title: str, body: str, scripts: list[str]) -> str:
    return (f'<!doctype html>\n<html lang="en"><head><meta charset="utf-8">'
            f'<meta name="viewport" content="width=device-width, initial-scale=1"><title>{html.escape(title)}</title>'
            f"<style>{_asset('site.css')}</style></head><body>{body}"
            + "".join(f"<script>{s}</script>" for s in scripts) + "</body></html>\n")


def _entry(view: NoteView) -> NoteEntry:
    reel, note = view.reel, view.note
    tabs = split_tabs(note.runbook)
    search = " ".join([note.title, note.summary, reel.author, note.overview, *(t.name + " " + t.body for t in tabs)])
    return NoteEntry(reel.shortcode, note.title, note.summary, note.area, note.type, list(note.topics), list(note.tags),
                     reel.saved_date, reel.author, f"{reel.shortcode}.html", f"../thumbs/{reel.shortcode}.jpg", search.lower())


def _chips(entry: NoteEntry) -> str:
    values = [entry.area, entry.type, *entry.topics, *entry.tags, entry.saved_date, entry.author and "@" + entry.author]
    return '<div class="chips">' + "".join(f'<span class="chip">{html.escape(v)}</span>' for v in values if v) + "</div>"


def note_page(entry: NoteEntry, view: NoteView, prompt: str) -> str:
    note = view.note
    tabs = split_tabs(note.runbook)
    tablist = "".join(
        f'<button role="tab" id="tab-{i}" aria-controls="panel-{i}" aria-selected="false" tabindex="-1">{i + 1}. {html.escape(t.name)}</button>'
        for i, t in enumerate(tabs))
    panels = "".join(f'<div id="panel-{i}" role="tabpanel" aria-labelledby="tab-{i}">{to_html(t.body)}</div>'
                     for i, t in enumerate(tabs))
    source = html.escape(view.reel.url, quote=True)
    repo_list = to_html("\n".join(f"- {u}" for u in note.repo_links)) if note.repo_links else ""
    body = (f'<div class="layout"><div class="main"><p><a href="index.html">All notes</a></p><h1>{html.escape(entry.title)}</h1>{_chips(entry)}'
            f'<div class="top"><section class="overview"><h2>Overview</h2>{to_html(note.overview)}{repo_list}'
            f'<p><a href="{source}">Original reel</a> · <a href="../transcripts/{entry.shortcode}.txt">Transcript</a></p></section>'
            f'<figure class="thumb"><button type="button" class="thumb-play" data-embed="https://www.instagram.com/reel/{entry.shortcode}/embed/" '
            f'aria-label="Play the reel beside the note"><img src="{entry.thumbnail}" alt="First frame of the reel"></button>'
            f'<button type="button" class="thumb-close" aria-label="Close the video" hidden>&#10005;</button></figure></div>'
            f'<h2>Runbook</h2><div role="tablist" aria-label="Runbook tabs">{tablist}</div>{panels}'
            f'<button class="develop" id="develop" type="button">Develop runbook</button>'
            f'<p id="status" role="status"></p>'
            f'<script type="application/json" id="prompt">{_json(prompt)}</script></div><aside id="dock" aria-label="Reel video"></aside></div>')
    return _page(entry.title, body, [_asset("copy.js"), _asset("note.js")])


def index_page(entries: list[NoteEntry]) -> str:
    filters = "".join(f'<label>{label}<select id="{key}"><option value="">any</option></select></label>'
                      for key, label in (("area", "Area"), ("topic", "Topic"), ("type", "Type"), ("tag", "Tag"), ("creator", "Creator")))
    body = ('<h1>Reel notes</h1><div class="filters"><label>Search<input id="text" type="search" placeholder="words in any note"></label>'
            f'{filters}<label>Saved from<input id="from" type="date"></label><label>Saved to<input id="to" type="date"></label></div>'
            '<p id="count" role="status"></p><ul id="results"></ul>'
            f'<script type="application/json" id="notes">{_json([asdict(e) for e in entries])}</script>')
    return _page("Reel notes", body, [_asset("filter.js"), _asset("index.js")])


def site_files(cfg: Config, views: list[NoteView]) -> dict[str, str]:
    """index.html plus one page per note, as path under the KB to text."""
    entries = [_entry(view) for view in views]
    files = {f"site/{e.page}": note_page(e, v, develop_prompt(cfg, v)) for e, v in zip(entries, views, strict=True)}
    files["site/index.html"] = index_page(entries)
    return files
