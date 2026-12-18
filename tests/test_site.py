import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

from reel_notes.bundle import Bundle, write_bundle
from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.kb import scan_kb
from reel_notes.notes import Tab
from reel_notes.prompt import develop_prompt
from reel_notes.site import WEB, build_site
from stubs import sample_note

TABS = [Tab("Install", "~5 min", "Run `brew install x`.", ["Run `x --version`"], "It prints a version.", ["Needs brew"]),
        Tab("Use <it>", "~10 min", "Open a terminal.", ["Run `x go`"], "Output appears.", ["not shown in the video"])]


def fixture_kb(tmp_path, isolated_config_root):
    kb, work = tmp_path / "kb", tmp_path / "work"
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\nwork_path: {work}\n")
    (kb / "notes").mkdir(parents=True)
    for code, tool, kwargs in (("a1", "Ripgrep", dict(tabs=TABS, topics=["repos"], tags=["cli"])),
                               ("b2", "<script>alert(1)</script>", dict(area="life", type="guide", topics=["habits"], tags=[]))):
        bundle = Bundle(code, f"https://instagram.com/reel/{code}", "dev", f"cap {code}", "2026-12-0" + code[1], "t", "o")
        (kb / "notes" / f"{code}-x.md").write_text(sample_note(bundle, tool=tool, **kwargs))
        write_bundle(bundle, work / "bundles")
    return kb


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
    assert embedded(page, "prompt") == develop_prompt(load_config(), "a1")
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


def test_rebuild_removes_pages_of_deleted_notes(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    (kb / "notes" / "b2-x.md").unlink()
    build_site(load_config())
    assert not (kb / "site" / "b2.html").exists()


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
    bundle = Bundle("Cx-9_a", "https://instagram.com/reel/Cx-9_a", "dev", "c", "2026-12-03", "t", "o")
    (kb / "notes" / "Cx-9_a-tool.md").write_text(sample_note(bundle))
    build_site(load_config())
    assert (kb / "site" / "Cx-9_a.html").exists()
    assert "../transcripts/Cx-9_a.txt" in (kb / "site" / "Cx-9_a.html").read_text()


def test_note_page_links_urls_and_has_copy_buttons_without_marker_leakage(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    bundle = Bundle("c3", "https://instagram.com/reel/c3", "dev", "c", "2026-12-03", "t", "o")
    tab = Tab("Download", "~1 min", "Clone https://github.com/a/b now.", ["Run `git clone https://github.com/a/b`"], "ok", ["see https://a.dev"])
    text = sample_note(bundle, tabs=[tab], repo_links=["https://github.com/a/b"], overview=["Docs at https://a.dev/x"])
    text = text.replace("\nTranscript:", "\n<!-- /tab -->\nTranscript:")
    (kb / "notes" / "c3-x.md").write_text(text)
    build_site(load_config())
    page = (kb / "site" / "c3.html").read_text()
    assert "<!--" not in page.split("<script")[0] and "/tab" not in page.split("<script")[0].replace("</tab", "")
    assert page.count('href="https://a.dev/x"') == 1 and 'rel="noopener noreferrer"' in page
    assert page.count('href="https://github.com/a/b"') >= 2
    assert '<span class="ic"><code>git clone https://github.com/a/b</code><button' in page
    steps = (kb / "site" / "a1.html").read_text()
    assert 'class="ic"' in steps and 'class="copy"' in steps  # inline code gets a copy button too


def test_fenced_blocks_get_copy_buttons_on_the_page(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    bundle = Bundle("d4", "https://instagram.com/reel/d4", "dev", "c", "2026-12-04", "t", "o")
    tab = Tab("Run", "~1 min", "Open a shell.", ["Run:\n```sh\nx go\n```"], "ok", [])
    (kb / "notes" / "d4-x.md").write_text(sample_note(bundle, tabs=[tab]))
    build_site(load_config())
    page = (kb / "site" / "d4.html").read_text()
    assert page.count('<div class="code">') == 1 and '<div class="code"><pre><code>x go\n</code></pre>' in page
    assert re.search(r"\.code\s*\{[^}]*position:\s*relative", page) and re.search(r"\.copy\s*\{[^}]*position:\s*absolute", page)
    assert "ui-monospace" in page


def run_node(script: str, *args) -> str:
    return subprocess.run(["node", "-e", script, *args], capture_output=True, text=True, check=True).stdout


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
def test_scripts_are_valid_javascript():
    for name in ("filter.js", "index.js", "note.js", "copy.js"):
        subprocess.run(["node", "--check", str(WEB / name)], check=True)


@pytest.mark.skipif(not shutil.which("node"), reason="needs node")
def test_copy_handler_copies_exactly_that_block_and_falls_back():
    script = """
const {copyText, copyBlock} = require(process.argv[1]);
const log = [];
const setNav = (v) => Object.defineProperty(globalThis, 'navigator', {value: v, configurable: true, writable: true});
(async () => {
  setNav({clipboard: {writeText: async (t) => { log.push(['api', t]); }}});
  const btn = (text) => ({parentElement: {querySelector: () => ({textContent: text})}, querySelector: () => tip, };
  const tip = {textContent: ''};
  const b1 = {parentElement: {querySelector: () => ({textContent: 'one\\n'})}, querySelector: () => tip};
  await copyBlock(b1, 50);
  log.push(['tip', tip.textContent]);
  setNav({});
  global.document = {createElement: () => ({select() {}, remove() {}, set value(v) { log.push(['box', v]); }}),
                     body: {append() {}}, execCommand: (c) => { log.push(['exec', c]); }};
  await copyText('two');
  console.log(JSON.stringify(log));
})();
""".replace("  const btn = (text) => ({parentElement: {querySelector: () => ({textContent: text})}, querySelector: () => tip, };\n", "")
    log = json.loads(run_node(script, str(WEB / "copy.js")))
    assert log == [["api", "one\n"], ["tip", "Copied"], ["box", "two"], ["exec", "copy"]]


def test_code_boxes_are_narrow_and_github_styled():
    css = (Path(__file__).parent.parent / "src" / "reel_notes" / "web" / "site.css").read_text()
    assert "width: fit-content" in css and "#f6f8fa" in css


def test_note_page_has_a_play_button_and_a_dock_for_the_embedded_reel(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    page = (kb / "site" / "a1.html").read_text()
    assert 'data-embed="https://www.instagram.com/reel/a1/embed/"' in page
    assert 'id="dock"' in page and "<iframe" not in page
    assert re.search(r"#dock\s*\{[^}]*position:\s*sticky", page)
    assert re.search(r"body\.playing\s*\{[^}]*max-width", page)
    assert re.search(r"\.thumb-play\[hidden\][^{]*\{[^}]*display:\s*none", page)


def test_index_cards_have_an_enlarge_button_and_the_lightbox_styles(tmp_path, isolated_config_root):
    kb = fixture_kb(tmp_path, isolated_config_root)
    build_site(load_config())
    page = (kb / "site" / "index.html").read_text()
    assert ".lightbox" in page and ".lightbox-close" in page
    assert '"zoom"' in (WEB / "index.js").read_text() and "lightbox" in (WEB / "index.js").read_text()
