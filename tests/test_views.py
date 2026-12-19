import os

from stubs import fixture_config, put_noted, put_reel

from reel_runbooks.cli import main
from reel_runbooks.kb import scan_kb
from reel_runbooks.notes import Tab
from reel_runbooks.store import Status, Store
from reel_runbooks.views import Section, build

TABS = [Tab("Install", "~5 min", "Run `brew install x`.", ["Run `x --version`"], "It prints a version.", ["Needs brew"]),
        Tab("Use it", "~10 min", "Open a terminal.", ["Run `x go`", "Read the output"], "Output appears.", ["not shown in the video"])]
OLD = 1_000_000_000


def snapshot(kb):
    return {p.relative_to(kb).as_posix(): p.read_bytes() for p in kb.rglob("*") if p.is_file() and not p.name.startswith("reel-runbooks.db")}


def age_all(kb):
    for p in kb.rglob("*"):
        if p.is_file():
            os.utime(p, (OLD, OLD))


def two_notes(store):
    return {"a1": put_noted(store, "a1", tool="Ripgrep", tabs=TABS, topics=["repos", "performance"], tags=["cli", "search"],
                            summary="Fast grep: written in Rust.", repo_links=["https://github.com/BurntSushi/ripgrep"],
                            overview=["A grep.", "Fast."], transcript="install it", saved_date="2026-12-01"),
            "b2": put_noted(store, "b2", tool='Zoxide "cd"', area="learning", type="opinion", topics=["repos"], tags=[])}


def test_stored_reel_renders_to_the_note_text_the_file_path_produced(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        texts = two_notes(store)
        result = build(cfg, store)
    assert result.notes == 2
    assert (cfg.kb_path / "notes" / "a1-ripgrep.md").read_text() == texts["a1"]
    assert (cfg.kb_path / "notes" / "b2-zoxide-cd.md").read_text() == texts["b2"]
    assert (cfg.kb_path / "transcripts" / "a1.txt").read_text() == "install it"
    assert (cfg.kb_path / "thumbs" / "a1.jpg").read_bytes() == b"jpg"
    assert scan_kb(cfg.kb_path) == []


def test_only_noted_reels_get_files(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "n1")
        put_reel(store, "e1", Status.EXTRACTED)
        put_reel(store, "s1", Status.SAVED)
        build(cfg, store)
    assert sorted(snapshot(cfg.kb_path)) == [
        "INDEX.md", "by-tool/stub-tool.md", "by-topic/repos.md", "notes/n1-stub-tool.md", "site/index.html", "site/n1.html",
        "thumbs/n1.jpg", "transcripts/n1.txt"]


def test_second_build_writes_nothing_and_a_new_note_leaves_other_notes_untouched(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        two_notes(store)
        first = build(cfg, store)
        age_all(cfg.kb_path)
        again = build(cfg, store)
        assert (again.written, again.unchanged, again.removed) == (0, first.written, 0)
        put_noted(store, "c3", tool="Fzf")
        build(cfg, store)
    mtime = lambda rel: (cfg.kb_path / rel).stat().st_mtime_ns  # noqa: E731
    assert mtime("notes/a1-ripgrep.md") == mtime("notes/b2-zoxide-cd.md") == mtime("transcripts/a1.txt") == mtime("site/a1.html") == OLD * 10**9
    assert mtime("notes/c3-fzf.md") != OLD * 10**9 and mtime("INDEX.md") != OLD * 10**9


def test_deleting_every_view_and_rebuilding_gives_identical_content(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        two_notes(store)
        build(cfg, store)
        before = snapshot(cfg.kb_path)
        for folder in ("notes", "transcripts", "thumbs", "by-tool", "by-topic", "site"):
            for p in (cfg.kb_path / folder).iterdir():
                p.unlink()
        (cfg.kb_path / "INDEX.md").unlink()
        build(cfg, store)
    assert snapshot(cfg.kb_path) == before


def test_a_hand_edited_note_is_overwritten_and_files_the_database_does_not_explain_are_removed(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        texts = two_notes(store)
        build(cfg, store)
        note = cfg.kb_path / "notes" / "a1-ripgrep.md"
        note.write_text("my edit")
        leftovers = [cfg.kb_path / rel for rel in ("notes/gone-x.md", "by-tool/gone.md", "by-topic/gone.md", "site/gone.html", "thumbs/gone.jpg", "transcripts/gone.txt")]
        for path in leftovers:
            path.write_text("old")
        log = cfg.kb_path / "logs" / "run.log"
        log.parent.mkdir()
        log.write_text("keep")
        result = build(cfg, store)
    assert note.read_text() == texts["a1"] and result.removed == len(leftovers)
    assert not any(p.exists() for p in leftovers) and log.read_text() == "keep"


def test_index_pages_carry_category_fields(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    kb = cfg.kb_path
    with Store(cfg.db_path) as store:
        put_noted(store, "a1", tool="Ripgrep", tags=["cli", "search"], summary="Fast grep.", topics=["repos", "performance"])
        put_noted(store, "b2", tool="Ripgrep", tags=["cli"], summary="Another take on rg.", area="learning", type="opinion", topics=["repos"])
        put_noted(store, "c3", tool="Zoxide", tags=["cli", "nav"], summary="Smarter cd.")
        build(cfg, store)
    index = (kb / "INDEX.md").read_text()
    assert ("- [Ripgrep](notes/a1-ripgrep.md) - Fast grep. "
            "(area: coding; type: tool-demo; topics: repos, performance; tags: cli, search)") in index
    assert "(area: learning; type: opinion; topics: repos; tags: cli)" in index
    by_tool = (kb / "by-tool" / "ripgrep.md").read_text()
    assert "../notes/a1-ripgrep.md" in by_tool and "../notes/b2-ripgrep.md" in by_tool
    assert "area: learning; type: opinion" in by_tool and "tags: cli, search" in by_tool
    assert (kb / "by-tool" / "zoxide.md").exists()
    repos = (kb / "by-topic" / "repos.md").read_text()
    assert repos.startswith("# repos") and all(f"../notes/{n}" in repos for n in ("a1-ripgrep.md", "b2-ripgrep.md", "c3-zoxide.md"))
    assert "../notes/b2-ripgrep.md" not in (kb / "by-topic" / "performance.md").read_text()


def test_index_and_site_commands_build_only_their_own_section(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "a1")
    assert main(["index"]) == 0
    assert sorted(snapshot(cfg.kb_path)) == ["INDEX.md", "by-tool/stub-tool.md", "by-topic/repos.md"]
    assert main(["site"]) == 0 and "1 notes" in capsys.readouterr().out
    assert (cfg.kb_path / "site" / "a1.html").exists() and not (cfg.kb_path / "notes").exists()
    assert main(["build"]) == 0 and "built 1 notes" in capsys.readouterr().out
    assert (cfg.kb_path / "notes" / "a1-stub-tool.md").exists()


def test_build_can_be_limited_to_sections(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "a1")
        build(cfg, store, (Section.NOTES,))
    assert sorted(snapshot(cfg.kb_path)) == ["notes/a1-stub-tool.md", "thumbs/a1.jpg", "transcripts/a1.txt"]


def test_check_passes_on_a_healthy_database_and_fails_on_a_damaged_one(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        for i in range(40):
            put_noted(store, f"r{i}", transcript="word " * 400)
    assert main(["check"]) == 0 and "KB is clean" in capsys.readouterr().out
    data = bytearray(cfg.db_path.read_bytes())
    data[4096 * 3: 4096 * 6] = b"\xff" * 4096 * 3
    cfg.db_path.write_bytes(bytes(data))
    assert main(["check"]) == 1
    assert "database" in capsys.readouterr().out


def test_check_fails_when_the_file_is_not_a_database_and_on_stray_files(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    cfg.db_path.parent.mkdir(parents=True)
    cfg.db_path.write_bytes(b"this is not a sqlite database" * 200)
    assert main(["check"]) == 1 and "damaged" in capsys.readouterr().out
    cfg.db_path.unlink()
    (cfg.kb_path / "cookies.json").write_text("{}")
    assert main(["check"]) == 1 and "cookies.json" in capsys.readouterr().out
