import pytest
from stubs import put_reel

from reel_runbooks.assemble import AssembleError, assemble_note, find_repo_links
from reel_runbooks.cli import main
from reel_runbooks.config import load_config
from reel_runbooks.store import Status, Store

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
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    cfg = load_config()
    with Store(cfg.db_path) as store:
        put_reel(store, "abc", caption=caption, ocr=ocr)
    return cfg


def assemble(cfg, body, shortcode="abc"):
    with Store(cfg.db_path) as store:
        return assemble_note(cfg, store, shortcode, body)


def stored(cfg, shortcode="abc"):
    with Store(cfg.db_path) as store:
        return store.get_reel(shortcode), store.get_note(shortcode)


def body_file(tmp_path, text=BODY):
    path = tmp_path / "body.md"
    path.write_text(text)
    return path


def test_derived_fields_come_from_the_reel_row_not_the_writer(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    liar = BODY.replace("tool: Stub Tool", "tool: Stub Tool\nsource_url: https://evil.example\nauthor: nobody")
    note = assemble(cfg, body_file(tmp_path, liar))
    reel, kept = stored(cfg)
    assert kept == note.__class__(**{**note.__dict__, "updated_at": kept.updated_at})
    assert (note.tool, note.title, note.summary, note.area, note.type) == ("Stub Tool", "Stub Tool", "A stub tool.", "coding", "tool-demo")
    assert note.repo_links == ("https://github.com/a/b", "https://pypi.org/project/zed")
    assert note.topics == ("repos",) and note.tags == ("cli",)
    assert note.overview == "- It is a stub." and note.runbook.startswith("### Tab: Run it") and "Transcript:" not in note.runbook
    assert reel.url == "https://www.instagram.com/reel/abc/" and reel.author == "someowner"


def test_assembling_marks_the_reel_noted_searchable_and_writes_no_note_file(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    scratch = cfg.work_path / "abc"
    scratch.mkdir(parents=True)
    (scratch / "audio.wav").write_bytes(b"w")
    video = cfg.work_path / "downloads" / "abc.mp4"
    video.parent.mkdir(parents=True)
    video.write_bytes(b"v")
    assemble(cfg, body_file(tmp_path))
    with Store(cfg.db_path) as store:
        assert store.get_reel("abc").status is Status.NOTED
        assert store.conn.execute("SELECT shortcode FROM notes_fts WHERE notes_fts MATCH 'stub'").fetchall() == [("abc",)]
    assert not scratch.exists() and not video.exists() and not (cfg.kb_path / "notes").exists()


def test_html_comments_are_stripped(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    marked = BODY.replace("### Tab: Run it", "<!-- tab -->\n### Tab: Run it").replace("It is a stub.", "It is a stub. <!-- x -->")
    note = assemble(cfg, body_file(tmp_path, marked))
    assert "<!--" not in note.runbook + note.overview


def test_missing_writer_fields_are_named_and_the_reel_stays_extracted(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with pytest.raises(AssembleError) as err:
        assemble(cfg, body_file(tmp_path, BODY.replace("tool: Stub Tool\n", "").replace("summary: A stub tool.\n", "")))
    assert "missing front matter key: tool" in err.value.problems
    assert "missing front matter key: summary" in err.value.problems
    reel, note = stored(cfg)
    assert reel.status is Status.EXTRACTED and note is None


def test_invalid_body_reports_validation_problems_and_leaves_the_reel_extracted(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    (cfg.work_path / "abc").mkdir(parents=True)
    with pytest.raises(AssembleError) as err:
        assemble(cfg, body_file(tmp_path, BODY.replace("area: coding", "area: nonsense")))
    assert any("area 'nonsense' is not allowed" in p for p in err.value.problems)
    reel, note = stored(cfg)
    assert reel.status is Status.EXTRACTED and note is None
    assert (cfg.work_path / "abc").exists()


def test_a_reel_that_is_not_extracted_cannot_be_assembled(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with Store(cfg.db_path) as store:
        put_reel(store, "dl", Status.DOWNLOADED)
    with pytest.raises(AssembleError) as err:
        assemble(cfg, body_file(tmp_path), "dl")
    assert "no extraction for dl" in err.value.problems[0]
    assemble(cfg, body_file(tmp_path))
    with pytest.raises(AssembleError) as again:
        assemble(cfg, body_file(tmp_path, BODY.replace("Stub Tool", "Other Tool")))
    assert "noted" in again.value.problems[0] and stored(cfg)[1].tool == "Stub Tool"


def test_find_repo_links_dedupes_and_trims():
    text = "x https://github.com/a/b, again github.com/a/b and (https://www.npmjs.com/package/q). gitlab.com/g/h/ https://example.com/y"
    assert find_repo_links(text) == ["https://github.com/a/b", "https://www.npmjs.com/package/q", "https://gitlab.com/g/h/"]


def test_assemble_command_prints_errors_and_finish_points_to_it(isolated_config_root, tmp_path, capsys):
    cfg = setup(isolated_config_root, tmp_path)
    assert main(["assemble", "abc", str(body_file(tmp_path, BODY.replace("type: tool-demo\n", "")))]) == 1
    assert "missing front matter key: type" in capsys.readouterr().err
    assert main(["assemble", "abc", str(body_file(tmp_path))]) == 0
    assert capsys.readouterr().out.strip() == "noted abc"
    assert stored(cfg)[0].status is Status.NOTED
    assert main(["assemble", "abc", str(tmp_path / "missing.md")]) == 1
    assert main(["finish", "abc"]) == 0
    assert "`assemble`" in capsys.readouterr().err


def test_summary_with_a_colon_is_accepted(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    lines = BODY.splitlines()
    lines = [("summary: A repo with two tips: keep context small, review with another model" if line.startswith("summary:") else line) for line in lines]
    assert "two tips: keep context small" in assemble(cfg, body_file(tmp_path, "\n".join(lines) + "\n")).summary


def test_overview_over_five_bullets_is_folded_into_the_fifth(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    bullets = "\n".join(f"- point {i}" for i in range(1, 8))
    body = BODY.replace("- It is a stub.", bullets)
    overview = assemble(cfg, body_file(tmp_path, body)).overview
    assert overview.count("- ") == 5 and "point 5; point 6; point 7" in overview


def test_empty_tags_list_is_allowed(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    body = BODY.replace("tags: [cli]", "tags: []")
    assert assemble(cfg, body_file(tmp_path, body)).tags == ()
