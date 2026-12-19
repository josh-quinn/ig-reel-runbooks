import multiprocessing
import sqlite3

import pytest

from reel_runbooks.store import (
    SCHEMA_VERSION,
    Extraction,
    IllegalMove,
    NoteRecord,
    ReelRecord,
    SchemaTooNew,
    Status,
    Store,
    advance,
)

TABLES = {"reels", "extractions", "notes", "note_topics", "note_tags", "status_events", "notes_fts"}


def reel(shortcode="ABC123", source="export-a.json", **kw):
    fields = dict(shortcode=shortcode, url=f"https://instagram.com/reel/{shortcode}/", author="someone",
                  caption="cap", saved_date="2026-01-02", source_export=source)
    return ReelRecord(**{**fields, **kw})


def note(shortcode="ABC123", **kw):
    fields = dict(shortcode=shortcode, tool="Ripgrep", title="Ripgrep fast search", summary="Fast grep.",
                  area="dev", type="cli", overview="Searches text.", runbook="1. brew install ripgrep",
                  repo_links=("https://github.com/BurntSushi/ripgrep",), topics=("search", "cli"), tags=("rust",))
    return NoteRecord(**{**fields, **kw})


def to_extracted(store, shortcode="ABC123"):
    store.add_reel(reel(shortcode))
    store.move(shortcode, Status.DOWNLOADED)
    store.store_extraction(Extraction(shortcode, "hello", "ocr", b"jpg"))


@pytest.fixture
def db(tmp_path):
    return tmp_path / "reel-runbooks.db"


# --- status moves (1.1) ---

def test_forward_moves_are_legal():
    assert advance(Status.SAVED, Status.DOWNLOADED) is Status.DOWNLOADED
    assert advance(Status.DOWNLOADED, Status.EXTRACTED) is Status.EXTRACTED
    assert advance(Status.EXTRACTED, Status.NOTED) is Status.NOTED


@pytest.mark.parametrize("current,target", [
    (Status.SAVED, Status.NOTED),
    (Status.SAVED, Status.EXTRACTED),
    (Status.DOWNLOADED, Status.NOTED),
    (Status.EXTRACTED, Status.DOWNLOADED),
    (Status.SAVED, Status.SAVED),
    (Status.NOTED, Status.SKIPPED),
    (Status.NOTED, Status.UNAVAILABLE),
    (Status.SKIPPED, Status.DOWNLOADED),
    (Status.UNAVAILABLE, Status.DOWNLOADED),
    (Status.SKIPPED, Status.SAVED),
])
def test_illegal_moves_raise(current, target):
    with pytest.raises(IllegalMove):
        advance(current, target)


@pytest.mark.parametrize("current", [Status.SAVED, Status.DOWNLOADED, Status.EXTRACTED])
@pytest.mark.parametrize("exit_", [Status.SKIPPED, Status.UNAVAILABLE])
def test_exits_reachable_before_noted(current, exit_):
    assert advance(current, exit_) is exit_


def test_records_are_frozen():
    with pytest.raises(AttributeError):
        reel().url = "x"
    with pytest.raises(AttributeError):
        note().title = "x"
    with pytest.raises(AttributeError):
        Extraction("a", "t", "o", None).transcript = "x"


def test_status_values():
    assert [s.value for s in Status] == ["saved", "downloaded", "extracted", "noted", "skipped", "unavailable"]


def test_store_refuses_illegal_move(db):
    with Store(db) as store:
        store.add_reel(reel())
        with pytest.raises(IllegalMove):
            store.move("ABC123", Status.NOTED)
        assert store.get_reel("ABC123").status is Status.SAVED
        store.move("ABC123", Status.UNAVAILABLE)
        assert store.get_reel("ABC123").status is Status.UNAVAILABLE


def test_each_move_is_recorded_with_a_time(db):
    with Store(db) as store:
        to_extracted(store)
        store.store_note(note())
    rows = sqlite3.connect(db).execute("SELECT status, at FROM status_events ORDER BY rowid").fetchall()
    assert [r[0] for r in rows] == ["saved", "downloaded", "extracted", "noted"]
    assert all(r[1] for r in rows)


# --- schema (1.2) ---

def test_fresh_database_has_every_table_and_pragmas(db):
    with Store(db):
        pass
    conn = sqlite3.connect(db)
    names = {r[0] for r in conn.execute("SELECT name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%'")}
    assert TABLES <= names
    assert conn.execute("PRAGMA user_version").fetchone()[0] == SCHEMA_VERSION == 1
    assert conn.execute("PRAGMA journal_mode").fetchone()[0] == "wal"


def test_connection_has_busy_timeout(db):
    with Store(db) as store:
        assert store.conn.execute("PRAGMA busy_timeout").fetchone()[0] >= 5000


def test_reopen_keeps_data(db):
    with Store(db) as store:
        store.add_reel(reel())
    with Store(db) as store:
        assert store.get_reel("ABC123").url.endswith("ABC123/")


def test_newer_database_is_refused_and_unchanged(db):
    conn = sqlite3.connect(db)
    conn.execute("CREATE TABLE future (x)")
    conn.execute("PRAGMA user_version = 7")
    conn.commit()
    conn.close()
    before = db.read_bytes()
    files = sorted(p.name for p in db.parent.iterdir())
    with pytest.raises(SchemaTooNew) as err:
        Store(db)
    assert "7" in str(err.value) and str(SCHEMA_VERSION) in str(err.value)
    assert db.read_bytes() == before
    assert sorted(p.name for p in db.parent.iterdir()) == files


# --- one row per shortcode (1.3) ---

def test_same_shortcode_from_two_exports_keeps_one_row_and_status(db):
    with Store(db) as store:
        assert store.add_reel(reel(source="export-a.json")) is True
        store.move("ABC123", Status.DOWNLOADED)
        assert store.add_reel(reel(source="export-b.json", caption="other")) is False
        kept = store.get_reel("ABC123")
    assert kept.status is Status.DOWNLOADED
    assert kept.source_export == "export-a.json"
    assert kept.caption == "cap"
    conn = sqlite3.connect(db)
    assert conn.execute("SELECT count(*) FROM reels").fetchone()[0] == 1
    assert conn.execute("SELECT count(*) FROM status_events WHERE status='saved'").fetchone()[0] == 1


def test_overlapping_exports_import_only_new_reels(db):
    first, second = ["A1", "A2", "A3"], ["A2", "A3", "A4"]
    with Store(db) as store:
        added_first = [store.add_reel(reel(s, "one.json")) for s in first]
        added_second = [store.add_reel(reel(s, "two.json")) for s in second]
    assert added_first == [True] * 3 and added_second == [False, False, True]
    assert sqlite3.connect(db).execute("SELECT count(*) FROM reels").fetchone()[0] == 4


def test_noted_reel_is_untouched_by_reimport(db):
    with Store(db) as store:
        to_extracted(store)
        store.store_note(note())
        assert store.add_reel(reel(source="later.json")) is False
        assert store.get_reel("ABC123").status is Status.NOTED
        assert store.get_note("ABC123") == note(updated_at=store.get_note("ABC123").updated_at)


# --- transactions (1.4) ---

def _exploding():
    yield "first"
    raise RuntimeError("crash mid note store")


def test_crash_inside_note_store_rolls_back(db):
    with Store(db) as store:
        to_extracted(store)
        with pytest.raises(RuntimeError, match="crash"):
            store.store_note(note(topics=_exploding()))
        assert store.get_reel("ABC123").status is Status.EXTRACTED
        assert store.get_note("ABC123") is None
        # the connection is usable afterwards and the note can be stored for real
        store.store_note(note())
        assert store.get_reel("ABC123").status is Status.NOTED
    conn = sqlite3.connect(db)
    assert conn.execute("SELECT count(*) FROM notes").fetchone()[0] == 1
    assert conn.execute("SELECT count(*) FROM notes_fts").fetchone()[0] == 1
    assert conn.execute("SELECT count(*) FROM status_events WHERE status='noted'").fetchone()[0] == 1


def test_note_store_writes_note_fts_and_status_together(db):
    with Store(db) as store:
        to_extracted(store)
        store.store_note(note())
    conn = sqlite3.connect(db)
    assert conn.execute("SELECT shortcode FROM notes_fts WHERE notes_fts MATCH 'ripgrep'").fetchall() == [("ABC123",)]
    assert conn.execute("SELECT shortcode FROM notes_fts WHERE notes_fts MATCH 'someone'").fetchall() == [("ABC123",)]
    assert {r[0] for r in conn.execute("SELECT value FROM note_topics")} == {"search", "cli"}
    assert {r[0] for r in conn.execute("SELECT value FROM note_tags")} == {"rust"}


def test_note_needs_an_extracted_reel(db):
    with Store(db) as store:
        store.add_reel(reel())
        with pytest.raises(IllegalMove):
            store.store_note(note())
        assert store.get_note("ABC123") is None


def test_extraction_round_trips_thumbnail_blob(db):
    with Store(db) as store:
        to_extracted(store)
        got = store.get_extraction("ABC123")
    assert got == Extraction("ABC123", "hello", "ocr", b"jpg")


def _worker(db_path, shortcode, barrier):
    barrier.wait()
    with Store(db_path) as store:
        store.add_reel(reel(shortcode))
        store.move(shortcode, Status.DOWNLOADED)
        store.store_extraction(Extraction(shortcode, "t", "o", b"x"))
        store.store_note(note(shortcode))


def test_six_processes_store_different_reels_into_one_file(db):
    ctx = multiprocessing.get_context("spawn")
    barrier = ctx.Barrier(6)
    codes = [f"R{i}" for i in range(6)]
    procs = [ctx.Process(target=_worker, args=(db, c, barrier)) for c in codes]
    for p in procs:
        p.start()
    for p in procs:
        p.join(120)
    assert [p.exitcode for p in procs] == [0] * 6
    conn = sqlite3.connect(db)
    assert sorted(r[0] for r in conn.execute("SELECT shortcode FROM reels WHERE status='noted'")) == codes
    assert conn.execute("SELECT count(*) FROM notes").fetchone()[0] == 6
    assert conn.execute("SELECT count(*) FROM notes_fts").fetchone()[0] == 6
    assert conn.execute("SELECT count(*) FROM status_events").fetchone()[0] == 24


def test_unavailable_reel_can_go_back_to_saved_for_a_retry():
    assert advance(Status.UNAVAILABLE, Status.SAVED) is Status.SAVED


def test_next_reels_are_saved_newest_first_and_limited(db):
    with Store(db) as store:
        for code, day in [("old", "2026-01-01"), ("new", "2026-03-01"), ("mid", "2026-02-01"), ("gone", "2026-04-01"), ("done", "2026-05-01")]:
            store.add_reel(reel(code, saved_date=day))
        store.move("gone", Status.UNAVAILABLE)
        store.move("done", Status.DOWNLOADED)
        assert [r.shortcode for r in store.next_reels(2)] == ["new", "mid"]
        assert [r.shortcode for r in store.next_reels(10)] == ["new", "mid", "old"]
        both = store.next_reels(10, (Status.SAVED, Status.UNAVAILABLE))
        assert [r.shortcode for r in both] == ["gone", "new", "mid", "old"]


def test_status_counts_cover_every_status(db):
    with Store(db) as store:
        assert store.status_counts() == {s: 0 for s in Status}
        store.add_reel(reel("a"))
        store.add_reel(reel("b"))
        store.move("b", Status.DOWNLOADED)
        assert store.status_counts()[Status.SAVED] == 1 and store.status_counts()[Status.DOWNLOADED] == 1


def test_vocab_lists_topics_and_tags_of_stored_notes_sorted_and_deduplicated(db):
    with Store(db) as store:
        assert store.vocab() == ([], [])
        for code, topics, tags in (("A1", ("repos", "performance"), ("cli", "search")), ("B2", ("repos",), ("cli",))):
            to_extracted(store, code)
            store.store_note(note(code, topics=topics, tags=tags))
        assert store.vocab() == (["performance", "repos"], ["cli", "search"])
