import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.kb import scan_kb
from reel_notes.notes import Tab
from reel_notes.prompt import develop_prompt
from reel_notes.site import WEB
from reel_notes.store import Store
from reel_notes.views import Section, build
from stubs import fixture_config, put_noted

TABS = [Tab("Install", "~5 min", "Run `brew install x`.", ["Run `x --version`"], "It prints a version.", ["Needs brew"]),
        Tab("Use <it>", "~10 min", "Open a terminal.", ["Run `x go`"], "Output appears.", ["not shown in the video"])]


def fixture_kb(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "a1", caption="cap a1", saved_date="2026-12-01", transcript="t", tool="Ripgrep", tabs=TABS, topics=["repos"], tags=["cli"])
        put_noted(store, "b2", caption="cap b2", saved_date="2026-12-02", transcript="t", tool="<script>alert(1)</script>",
                  area="life", type="guide", topics=["habits"], tags=[])
    return cfg.kb_path


def build_site(cfg):
    with Store(cfg.db_path) as store:
        return build(cfg, store, (Section.SITE,))


def prompt_for(cfg, shortcode):
    with Store(cfg.db_path) as store:
        return develop_prompt(cfg, store.get_view(shortcode))


def embedded(page: str, element_id: str):
    return json.loads(re.search(rf'<script type="application/json" id="{element_id}">(.*?)</script>', page, re.S).group(1))


def test_site_files_are_written_and_pass_the_kb_scan(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    assert sorted(p.name for p in (kb / "site").iterdir()) == ["a1.html", "b2.html", "index.html"]
    assert scan_kb(kb) == []


def test_index_embeds_every_note_for_search_and_filters(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    notes = embedded((kb / "site" / "index.html").read_text(), "notes")
    first = next(n for n in notes if n["shortcode"] == "a1")
    assert first["title"] == "Ripgrep" and first["area"] == "coding" and first["topics"] == ["repos"]
    assert first["page"] == "a1.html" and first["thumbnail"] == "../thumbs/a1.jpg"
    assert first["saved_date"] == "2026-12-01" and "brew install x" in first["search"]
    assert first["author"] == "dev" and "dev" in first["search"]
    assert 'id="creator"' in (kb / "site" / "index.html").read_text()


def test_note_page_has_overview_left_thumbnail_right_tabs_and_prompt(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    page = (kb / "site" / "a1.html").read_text()
    assert page.index('class="overview"') < page.index('class="thumb"')
    assert '<img src="../thumbs/a1.jpg"' in page
    assert re.search(r"\.thumb\s*\{[^}]*flex:\s*0 0 20%", page)
    tabs = re.findall(r'role="tab"[^>]*aria-controls="([^"]+)"', page)
    assert len(tabs) == 2
    for panel_id in tabs:
        assert f'id="{panel_id}" role="tabpanel"' in page
    labels = re.findall(r'role="tab"[^>]*>([^<]*)</button>', page)
    assert labels == ["1. Install", "2. Use &lt;it&gt;"]
    assert "brew install x" in page
    assert 'Develop runbook' in page
    assert embedded(page, "prompt") == prompt_for(load_config(), "a1")
    assert 'href="../transcripts/a1.txt"' in page


def test_pages_are_offline_and_escape_note_text(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    for page in (kb / "site").glob("*.html"):
        text = page.read_text()
        assert not re.search(r'<script[^>]+src=|<link |@import|url\(http|<img[^>]+src="http', text), page.name
    hostile = (kb / "site" / "b2.html").read_text()
    assert "<script>alert(1)</script>" not in hostile and "&lt;script&gt;alert(1)&lt;/script&gt;" in hostile
    assert "<script>alert(1)" not in (kb / "site" / "index.html").read_text()


def test_rebuild_removes_pages_of_unknown_reels(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    (kb / "site" / "zz9.html").write_text("old")
    build_site(load_config())
    assert not (kb / "site" / "zz9.html").exists() and (kb / "site" / "b2.html").exists()


def test_site_command_reports_page_count(tmp_path, isolated_config_root, capsys):
    kb = fixture_kb(tmp_path, isolated_config_root)
    assert main(["site"]) == 0
    assert "2 notes" in capsys.readouterr().out and (kb / "site" / "index.html").exists()


NOTES = [
    {"area": "coding", "type": "guide", "topics": ["repos"], "tags": ["go"], "saved_date": "2026-12-02", "author": "ana", "search": "ripgrep fast grep"},
    {"area": "coding", "type": "tool-demo", "topics": ["repos", "perf"], "tags": [], "saved_date": "2026-11-20", "author": "bo", "search": "zoxide cd"},
    {"area": "life", "type": "guide", "topics": ["habits"], "tags": ["go"], "saved_date": "2026-12-05", "author": "ana", "search": "resilience"},
]


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
@pytest.mark.parametrize("query,expected", [
    ({}, [2, 0, 1]),
    ({"creator": "ana"}, [2, 0]),
    ({"creator": "bo", "area": "coding"}, [1]),
    ({"area": "coding", "topic": "repos", "from": "2026-12-01"}, [0]),
    ({"text": "GREP fast"}, [0]),
    ({"text": "grep zoxide"}, []),
    ({"tag": "go"}, [2, 0]),
    ({"type": "tool-demo"}, [1]),
    ({"from": "2026-12-01", "to": "2026-12-03"}, [0]),
])
def test_filter_logic(query, expected):
    script = ("const {filterNotes}=require(process.argv[1]);const n=JSON.parse(process.argv[2]);"
              "console.log(JSON.stringify(filterNotes(n,JSON.parse(process.argv[3])).map(x=>n.indexOf(x))))")
    out = subprocess.run(["node", "-e", script, str(WEB / "filter.js"), json.dumps(NOTES), json.dumps(query)],
                         capture_output=True, text=True, check=True).stdout
    assert json.loads(out) == expected


def test_shortcodes_containing_hyphens_get_their_own_page(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    with Store(load_config().db_path) as store:
        put_noted(store, "Cx-9_a", saved_date="2026-12-03")
    build_site(load_config())
    assert (kb / "site" / "Cx-9_a.html").exists()
    assert "../transcripts/Cx-9_a.txt" in (kb / "site" / "Cx-9_a.html").read_text()
