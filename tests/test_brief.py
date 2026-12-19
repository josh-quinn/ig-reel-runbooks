from stubs import put_reel

from reel_runbooks.brief import BATCH_SIZE, MAX_BRIEF_CHARS, write_batches, write_briefs
from reel_runbooks.cli import main
from reel_runbooks.config import load_config
from reel_runbooks.store import Status, Store


def make_cfg(isolated_config_root, tmp_path):
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    return load_config()


def put_bundle(cfg, shortcode, transcript="Install it with pip.", caption="Cool #python #cli tool", ocr="pip install x"):
    with Store(cfg.db_path) as store:
        put_reel(store, shortcode, Status.EXTRACTED, transcript, caption, ocr)


def briefs_for(cfg, codes):
    with Store(cfg.db_path) as store:
        return write_briefs(cfg, store, codes)


def test_reel_brief_holds_only_what_the_writer_needs(isolated_config_root, tmp_path):
    cfg = make_cfg(isolated_config_root, tmp_path)
    put_bundle(cfg, "abc")
    briefs = briefs_for(cfg, ["abc"])
    text = briefs.reels["abc"][0].read_text()
    for needed in ("Cool #python #cli tool", "pip install x", "Install it with pip.", "#python", "someowner"):
        assert needed in text
    assert "2026-12-01" not in text and "instagram.com" not in text


def test_rules_carry_vocabulary_format_and_the_no_marker_rule(isolated_config_root, tmp_path):
    cfg = make_cfg(isolated_config_root, tmp_path)
    put_bundle(cfg, "abc")
    rules = briefs_for(cfg, ["abc"]).rules.read_text()
    for needed in ("coding", "tool-demo", "### Tab:", "**First action:**", "tool:", "summary:", "never write", "bodies/"):
        assert needed.lower() in rules.lower(), needed
    assert "<!--" not in rules.replace("`<!-- tab -->`", "")


def test_every_brief_file_fits_the_read_limit_and_long_reels_split_into_parts(isolated_config_root, tmp_path):
    cfg = make_cfg(isolated_config_root, tmp_path)
    put_bundle(cfg, "long", transcript="word " * 1400)
    briefs = briefs_for(cfg, ["long"])
    parts = briefs.reels["long"]
    assert len(parts) > 1 and [p.name for p in parts] == [f"long-p{i}.md" for i in range(1, len(parts) + 1)]
    assert all(len(p.read_text()) <= MAX_BRIEF_CHARS for p in [*parts, briefs.rules])
    joined = "".join(p.read_text() for p in parts)
    assert joined.count("word") == 1400


def test_batch_lists_rules_and_at_most_five_reels(isolated_config_root, tmp_path):
    cfg = make_cfg(isolated_config_root, tmp_path)
    codes = [f"r{i}" for i in range(7)]
    for c in codes:
        put_bundle(cfg, c)
    batches = write_batches(cfg, briefs_for(cfg, codes))
    assert BATCH_SIZE == 5 and [b.name for b in batches] == ["batch-1.md", "batch-2.md"]
    first, second = (b.read_text() for b in batches)
    assert str(cfg.work_path / "briefs" / "rules.md") in first
    assert sum(f"/briefs/r{i}.md" in first for i in range(7)) == 5
    assert "/briefs/r5.md" in second and "/briefs/r6.md" in second
    assert str(cfg.work_path / "bodies" / "r5.md") in second


def test_brief_command_prints_batch_paths(isolated_config_root, tmp_path, capsys):
    cfg = make_cfg(isolated_config_root, tmp_path)
    put_bundle(cfg, "abc")
    assert main(["brief", "abc"]) == 0
    assert f"batch {cfg.work_path / 'briefs' / 'batch-1.md'}" in capsys.readouterr().out
    assert main(["brief", "missing"]) == 1
    with Store(cfg.db_path) as store:
        put_reel(store, "only-downloaded", Status.DOWNLOADED)
    assert main(["brief", "only-downloaded"]) == 1


def test_vocabulary_in_the_rules_comes_from_stored_notes(isolated_config_root, tmp_path):
    from reel_runbooks.store import NoteRecord
    cfg = make_cfg(isolated_config_root, tmp_path)
    put_bundle(cfg, "abc")
    with Store(cfg.db_path) as store:
        store.store_note(NoteRecord("abc", "T", "T", "s", "coding", "tool-demo", "o", "r", topics=("zeta-topic",), tags=("odd-tag",)))
    put_bundle(cfg, "def")
    rules = briefs_for(cfg, ["def"]).rules.read_text()
    assert "zeta-topic" in rules and "odd-tag" in rules


PINNED_BRIEF = ("# Reel s1\nOwner: someowner\nHashtags: #python #cli\n\n## Caption\nCool #python #cli tool\n\n"
                "## On-screen text\npip install x\n\n## Transcript\nInstall it with pip.")
PINNED_LONG_SHA256 = ["376a03876e358f668175676659b3ab5c438c5b18c697d552761509dd9ed16dbe",
                      "e8b6d1b7f58fd2d33511236a211e8d5a658719270988d74084767549301e35b4",
                      "6c41fef2df68851a25653a6a20b30587fc35b9d9b67987b89823297e5aba9b9e"]


def test_brief_text_is_pinned_byte_for_byte(isolated_config_root, tmp_path):
    import hashlib
    cfg = make_cfg(isolated_config_root, tmp_path)
    put_bundle(cfg, "s1")
    assert briefs_for(cfg, ["s1"]).reels["s1"][0].read_text() == PINNED_BRIEF
    put_bundle(cfg, "pin1", transcript="word " * 1500 + "end", caption="Cool #python #cli tool #python", ocr="pip install x\nthen run")
    parts = briefs_for(cfg, ["pin1"]).reels["pin1"]
    assert [hashlib.sha256(p.read_text().encode()).hexdigest() for p in parts] == PINNED_LONG_SHA256
