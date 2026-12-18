import json

import pytest

from reel_notes.assemble import AssembleError, assemble_note, find_repo_links
from reel_notes.bundle import Bundle, write_bundle
from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.notes import parse_note

BODY = """---
tool: Stub Tool
summary: A stub tool.
area: coding
topics: [repos]
type: tool-demo
tags: [cli]
---
# Stub Tool
## Overview
- It is a stub.
## Runbook
### Tab: Run it
**Time:** ~5 min
**First action:** Run `stub`.
1. Run `stub --help`.
**Check it worked:** It prints help.
**Gotchas:**
- not shown in the video
"""


def setup(isolated_config_root, tmp_path, caption="see https://github.com/a/b.", ocr="pypi.org/project/zed"):
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    cfg = load_config()
    write_bundle(Bundle("abc", "https://www.instagram.com/reel/abc/", "owner", caption, "2026-12-01", "t", ocr),
                 cfg.work_path / "bundles")
    return cfg


def body_file(tmp_path, text=BODY):
    path = tmp_path / "body.md"
    path.write_text(text)
    return path


def test_derived_fields_come_from_the_bundle_not_the_writer(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    liar = BODY.replace("tool: Stub Tool", "tool: Stub Tool\nsource_url: https://evil.example\nauthor: nobody")
    path = assemble_note(cfg, "abc", body_file(tmp_path, liar))
    assert path == cfg.kb_path / "notes" / "abc-stub-tool.md"
    note = parse_note(path.read_text())
    assert note.meta["source_url"] == "https://www.instagram.com/reel/abc/"
    assert note.meta["author"] == "owner" and note.meta["saved_date"] == "2026-12-01"
    assert note.meta["thumbnail"] == "thumbs/abc.jpg"
    assert note.meta["repo_links"] == ["https://github.com/a/b", "https://pypi.org/project/zed"]
    assert note.shortcode == "abc" and note.title == "Stub Tool"


def test_html_comments_are_stripped(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    marked = BODY.replace("### Tab: Run it", "<!-- tab -->\n### Tab: Run it").replace("It is a stub.", "It is a stub. <!-- x -->")
    text = assemble_note(cfg, "abc", body_file(tmp_path, marked)).read_text()
    assert "<!--" not in text


def test_missing_writer_fields_are_named(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with pytest.raises(AssembleError) as err:
        assemble_note(cfg, "abc", body_file(tmp_path, BODY.replace("tool: Stub Tool\n", "").replace("summary: A stub tool.\n", "")))
    assert "missing front matter key: tool" in err.value.problems
    assert "missing front matter key: summary" in err.value.problems
    assert not (cfg.kb_path / "notes").exists()


def test_invalid_body_reports_validation_problems_and_writes_nothing(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with pytest.raises(AssembleError) as err:
        assemble_note(cfg, "abc", body_file(tmp_path, BODY.replace("area: coding", "area: nonsense")))
    assert any("area 'nonsense' is not allowed" in p for p in err.value.problems)
    assert not (cfg.kb_path / "notes").exists()


def test_reassembling_replaces_the_old_note(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    assemble_note(cfg, "abc", body_file(tmp_path))
    assemble_note(cfg, "abc", body_file(tmp_path, BODY.replace("Stub Tool", "Other Tool")))
    assert [p.name for p in (cfg.kb_path / "notes").glob("abc-*")] == ["abc-other-tool.md"]


def test_find_repo_links_dedupes_and_trims():
    text = "x https://github.com/a/b, again github.com/a/b and (https://www.npmjs.com/package/q). gitlab.com/g/h/ https://example.com/y"
    assert find_repo_links(text) == ["https://github.com/a/b", "https://www.npmjs.com/package/q", "https://gitlab.com/g/h/"]


def test_assemble_command_prints_errors_and_finish_still_works(isolated_config_root, tmp_path, capsys):
    cfg = setup(isolated_config_root, tmp_path)
    assert main(["assemble", "abc", str(body_file(tmp_path, BODY.replace("type: tool-demo\n", "")))]) == 1
    assert "missing front matter key: type" in capsys.readouterr().err
    assert main(["assemble", "abc", str(body_file(tmp_path))]) == 0
    assert main(["finish", "abc"]) == 0
    assert json.loads((cfg.kb_path / "processed.json").read_text())["abc"]["status"] == "noted"


def test_summary_with_a_colon_is_accepted(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    lines = BODY.splitlines()
    lines = [("summary: A repo with two tips: keep context small, review with another model" if l.startswith("summary:") else l) for l in lines]
    text = assemble_note(cfg, "abc", body_file(tmp_path, "\n".join(lines) + "\n")).read_text()
    assert "two tips: keep context small" in text


def test_overview_over_five_bullets_is_folded_into_the_fifth(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    bullets = "\n".join(f"- point {i}" for i in range(1, 8))
    body = BODY.replace("- It is a stub.", bullets)
    text = assemble_note(cfg, "abc", body_file(tmp_path, body)).read_text()
    overview = text.split("## Overview")[1].split("## Runbook")[0]
    assert overview.count("\n- ") == 5 and "point 5; point 6; point 7" in overview


def test_empty_tags_list_is_allowed(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    body = BODY.replace("tags: [cli]", "tags: []")
    assert assemble_note(cfg, "abc", body_file(tmp_path, body)).exists()
