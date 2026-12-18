import json

from reel_notes.kb import note_path, slugify
from reel_notes.ledger import Ledger, LedgerEntry, Status


def test_slugify_makes_filesystem_safe_lowercase_words():
    assert slugify("  Ripgrep: Fast  grep!! ") == "ripgrep-fast-grep"
    assert slugify("???") == "untitled"
    assert len(slugify("x" * 200)) <= 40


def test_note_path_is_notes_shortcode_slug(tmp_path):
    assert note_path(tmp_path, "AbC123", "Ripgrep") == tmp_path / "notes" / "AbC123-ripgrep.md"


def test_ledger_is_written_after_every_record(tmp_path):
    ledger = Ledger.load(tmp_path)
    ledger.record(LedgerEntry("a", Status.NOTED, "notes/a-x.md"))
    on_disk = json.loads((tmp_path / "processed.json").read_text())
    assert on_disk == {"a": {"status": "noted", "note": "notes/a-x.md"}}
    ledger.record(LedgerEntry("b", Status.SKIPPED))
    reloaded = Ledger.load(tmp_path)
    assert reloaded.done("a") and reloaded.done("b") and not reloaded.done("c")
    assert reloaded.entries["b"].status is Status.SKIPPED
