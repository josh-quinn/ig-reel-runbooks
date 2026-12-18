import re
import hashlib
import json
import sqlite3

from reel_notes.bundle import Bundle
from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.migrate import read_legacy
from reel_notes.notes import validate_note
from reel_notes.store import Status, Store
from stubs import fixture_config, sample_note

NOTED = "Ab-9_x"  # shortcodes may hold - and _
URL = "https://www.instagram.com/reel/{}/"


def make_legacy(cfg, ledger=True):
    """A legacy library: noted, skipped, extracted-only, downloaded-only and saved-only reels."""
    kb, work = cfg.kb_path, cfg.work_path
    for folder in (kb / "notes", kb / "transcripts", kb / "thumbs", work / "bundles", work / "downloads"):
        folder.mkdir(parents=True)
    bundle = Bundle(NOTED, URL.format(NOTED), "dev", "Cool #cli tool", "2026-12-01", "spoken words", "pip install x")
    (kb / "notes" / f"{NOTED}-stub-tool.md").write_text(sample_note(bundle))
    (kb / "transcripts" / f"{NOTED}.txt").write_text("spoken words")
    (kb / "thumbs" / f"{NOTED}.jpg").write_bytes(b"jpg")
    (work / "bundles" / f"{NOTED}.json").write_text(json.dumps(bundle.__dict__))
    extracted = Bundle("ext1", URL.format("ext1"), "dev2", "cap", "2026-12-02", "words", "ocr")
    (work / "bundles" / "ext1.json").write_text(json.dumps(extracted.__dict__))
    (work / "downloads" / "dl1.mp4").write_bytes(b"video")
    manifest = [{"shortcode": c, "url": URL.format(c), "author": "dev", "caption": "", "saved_date": "2026-12-0" + str(i),
                 "video": str(work / "downloads" / f"{c}.mp4")} for i, c in enumerate(["skip1", "ext1", "dl1", "sv1"], 2)]
    (work / "manifest.json").write_text(json.dumps(manifest))
    if ledger:
        (kb / "processed.json").write_text(json.dumps({
            NOTED: {"status": "noted", "note": f"{NOTED}-stub-tool.md"}, "skip1": {"status": "skipped", "note": ""}}))


def tree_hash(cfg):
    digest = hashlib.sha256()
    for root in (cfg.kb_path, cfg.work_path):
        for p in sorted(p for p in root.rglob("*") if p.is_file() and not p.name.startswith("reel-notes.db")):
            digest.update(p.relative_to(root.parent).as_posix().encode() + p.read_bytes())
    return digest.hexdigest()


def statuses(cfg):
    with Store(cfg.db_path) as store:
        return {c: store.get_reel(c).status for c in (NOTED, "skip1", "ext1", "dl1", "sv1")}


def test_migrate_maps_ledger_and_manifest_statuses(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    assert main(["migrate"]) == 0
    assert statuses(cfg) == {NOTED: Status.NOTED, "skip1": Status.SKIPPED, "ext1": Status.EXTRACTED,
                             "dl1": Status.DOWNLOADED, "sv1": Status.SAVED}
    out = capsys.readouterr().out
    assert "added 5" in out and "noted: 1" in out and "skipped: 1" in out and "differences: 0" in out
    with Store(cfg.db_path) as store:
        view = store.get_view(NOTED)
        assert view.note.tool == "Stub Tool" and view.transcript == "spoken words" and view.thumbnail == b"jpg"
        assert (view.reel.url, view.reel.caption, view.reel.saved_date) == (URL.format(NOTED), "Cool #cli tool", "2026-12-01")
        assert store.get_extraction("ext1").ocr_text == "ocr"
        events = [r[0] for r in store.conn.execute("SELECT status FROM status_events WHERE shortcode = ?", (NOTED,))]
    assert events == ["saved", "downloaded", "extracted", "noted"]


def test_migrate_without_ledger_notes_become_noted(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg, ledger=False)
    assert main(["migrate"]) == 0
    assert statuses(cfg)[NOTED] is Status.NOTED
    assert statuses(cfg)["skip1"] is Status.SAVED


def test_second_run_adds_nothing_and_changes_nothing(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    main(["migrate"])
    with Store(cfg.db_path) as store:
        before = [tuple(r) for r in store.conn.execute("SELECT * FROM reels, status_events USING (shortcode)")]
    capsys.readouterr()
    assert main(["migrate"]) == 0
    assert "added 0" in capsys.readouterr().out
    with Store(cfg.db_path) as store:
        assert [tuple(r) for r in store.conn.execute("SELECT * FROM reels, status_events USING (shortcode)")] == before


def test_existing_database_is_backed_up_first_and_legacy_files_never_change(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    with Store(cfg.db_path):
        pass
    legacy = tree_hash(cfg)
    assert main(["migrate"]) == 0
    assert tree_hash(cfg) == legacy
    backups = list(cfg.db_path.parent.glob("reel-notes.db.bak-*"))
    assert len(backups) == 1 and str(backups[0]) in capsys.readouterr().out
    assert sqlite3.connect(backups[0]).execute("SELECT COUNT(*) FROM reels").fetchone() == (0,)


def test_no_backup_when_there_is_no_database_yet(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    main(["migrate"])
    assert not list(cfg.kb_path.glob("reel-notes.db.bak-*"))


def test_altered_note_is_reported_and_the_exit_code_stays_zero(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    note = cfg.kb_path / "notes" / f"{NOTED}-stub-tool.md"
    note.write_text(note.read_text() + "\n## Extra\nText outside Overview and Runbook that the database does not hold\n")
    assert main(["migrate"]) == 0
    out = capsys.readouterr().out
    assert "differences: 1" in out and NOTED in out.split("differences: 1")[1]


def test_formatting_only_differences_are_not_reported(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    note = cfg.kb_path / "notes" / f"{NOTED}-stub-tool.md"
    text = note.read_text().replace("## Overview", "\n## Overview\n").replace("## Runbook", "\n\n## Runbook")
    text = re.sub(r'^(area|type): "(\S+)"$', r"\1: \2", text, flags=re.M)
    text = re.sub(r'^saved_date: "(\S+)"$', r"saved_date: \1", text, flags=re.M)
    assert text != note.read_text()
    note.write_text(text)
    assert main(["migrate"]) == 0
    assert "differences: 0" in capsys.readouterr().out
def test_invalid_old_note_is_imported_with_a_warning(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    note = cfg.kb_path / "notes" / f"{NOTED}-stub-tool.md"
    note.write_text(note.read_text().replace('area: "coding"', 'area: "astrology"'))
    assert validate_note(note.read_text())
    assert main(["migrate"]) == 0
    assert statuses(cfg)[NOTED] is Status.NOTED
    out = capsys.readouterr().out
    assert "warnings: 1" in out and "astrology" in out


def test_reader_takes_the_shortcode_from_the_note_not_the_file_name(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    make_legacy(cfg)
    reels = {r.shortcode: r for r in read_legacy(cfg)}
    assert set(reels) == {NOTED, "skip1", "ext1", "dl1", "sv1"}
    assert reels[NOTED].status is Status.NOTED and reels[NOTED].note_text
