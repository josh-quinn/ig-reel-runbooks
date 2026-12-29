import sqlite3

import pytest
from stubs import fixture_config, put_noted

from reel_runbooks.library import PAGE, Library, NotInLibrary
from reel_runbooks.store import Store

APP_TABLES = """
CREATE TABLE posts (id INTEGER PRIMARY KEY, shortcode TEXT, url TEXT, kind TEXT, creator TEXT, caption TEXT, hashtags TEXT, saved_at INTEGER);
CREATE VIRTUAL TABLE posts_fts USING fts5(caption, creator, hashtags);
CREATE TABLE groups (id INTEGER PRIMARY KEY, name TEXT, parent_id INTEGER, section TEXT);
CREATE TABLE membership (post_id INTEGER, group_id INTEGER, placed_by TEXT);
CREATE TABLE comments (post_id INTEGER, username TEXT, text TEXT, likes INTEGER, created_at INTEGER);
INSERT INTO groups VALUES (1, 'Food', NULL, 'posts'), (2, 'Bread', 1, 'posts'), (3, 'Coding', NULL, 'runbooks');
INSERT INTO posts VALUES (1, 'a1', 'https://x/a1', 'video', 'ana', 'Docker in a minute', 'devops', 1764633600),
  (2, 'p2', 'https://x/p2', 'photo', 'Bo', 'Sourdough bread at home', 'bread', 1764720000),
  (3, 'p3', 'https://x/p3', 'photo', 'bo', 'Flat bread', '', 1764806400);
INSERT INTO posts_fts (rowid, caption, creator, hashtags) SELECT id, caption, creator, hashtags FROM posts;
INSERT INTO membership VALUES (2, 2, 'owner'), (3, 1, 'owner'), (1, 3, 'owner');
INSERT INTO comments VALUES (2, 'cat', 'Less water', 1, 1), (2, 'dan', 'Great', 9, 2);
"""


@pytest.fixture
def path(tmp_path, isolated_config_root):
    """Three posts of the app, one of them with a runbook, and a runbook whose post the app does not have."""
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "a1", tool="Docker", summary="Containers made small.", author="ana", transcript="t" * (PAGE + 5), topics=["devops"], tags=["containers"])
        put_noted(store, "z9", tool="Zoxide", summary="Smarter cd.", author="zed", topics=["devops"], tags=["shell"])
        store.conn.executescript(APP_TABLES)
    return cfg.db_path


def codes(answer):
    return [item["id"] for item in answer["items"]]


def test_search_finds_posts_and_runbooks_and_the_most_words_first(path):
    with Library(path) as library:
        assert codes(library.search("sourdough bread")) == ["p2", "p3"]
        assert codes(library.search("contain")) == ["a1"], "the start of a word, in the runbook"
        assert set(codes(library.search("devops"))) == {"a1", "z9"}, "a topic"
        assert codes(library.search('" OR * & NEAR(')) == []
        assert codes(library.search("")) == ["z9", "p3", "p2", "a1"], "the newest first"
        item = library.search("sourdough")["items"][0]
    assert item == {"id": "p2", "title": "Sourdough bread at home", "about": "Sourdough bread at home", "creator": "Bo", "kind": "photo",
                    "saved": "2025-12-03", "has_runbook": False, "folders": ["Food / Bread"], "url": "https://x/p2"}


def test_search_narrows_and_goes_on(path):
    with Library(path) as library:
        assert set(codes(library.search("", folder="food"))) == {"p2", "p3"}, "with the folders inside it"
        assert codes(library.search("", folder="Food / Bread")) == ["p2"]
        assert set(codes(library.search("", creator="@BO"))) == {"p2", "p3"}
        assert codes(library.search("", tag="containers")) == ["a1"]
        assert set(codes(library.search("", only_runbooks=True))) == {"a1", "z9"}
        first = library.search("", limit=3)
        assert (first["found"], first["next_offset"]) == (4, 3)
        rest = library.search("", limit=3, offset=3)
        assert rest["next_offset"] is None and len({*codes(first), *codes(rest)}) == 4
        with pytest.raises(NotInLibrary, match="list_folders"):
            library.search("", folder="Bread")


def test_reads_an_item_in_pages(path):
    with Library(path) as library:
        runbook = library.read("a1")
        assert runbook["part"] == "runbook" and "### Tab:" in runbook["text"]
        first = library.read("a1", "transcript")
        assert (len(first["text"]), first["next_offset"]) == (PAGE, PAGE)
        rest = library.read("a1", "transcript", PAGE)
        assert (rest["text"], rest["next_offset"]) == ("ttttt", None)
        assert library.read("p2")["part"] == "caption"
        assert library.read("p2", "comments")["text"] == "dan: Great\ncat: Less water"
        with pytest.raises(NotInLibrary, match="It has: caption, comments"):
            library.read("p2", "transcript")
        with pytest.raises(NotInLibrary, match="search_library"):
            library.read("nope")


def test_lists_folders_and_tags(path):
    with Library(path) as library:
        assert library.folders() == [{"path": "Food", "section": "posts", "items": 1}, {"path": "Food / Bread", "section": "posts", "items": 1},
                                     {"path": "Coding", "section": "runbooks", "items": 1}]
        assert library.tags()[0] == {"tag": "devops", "runbooks": 2}
        assert library.tags("SH") == [{"tag": "shell", "runbooks": 1}]


def test_cannot_write(path):
    with Library(path) as library, pytest.raises(sqlite3.OperationalError, match="readonly"):
        library.conn.execute("DELETE FROM posts")


def test_works_without_the_app_and_without_runbooks(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with pytest.raises(NotInLibrary, match="reel-runbooks import"):
        Library(cfg.db_path)
    assert not cfg.db_path.exists(), "looking makes no database"
    with Store(cfg.db_path) as store:
        put_noted(store, "z9", tool="Zoxide", summary="Smarter cd.")
    with Library(cfg.db_path) as library:
        assert codes(library.search("zoxide")) == ["z9"]
        assert library.folders() == []
    only_app = tmp_path / "app #1.db"
    sqlite3.connect(only_app).executescript(APP_TABLES)
    with Library(only_app) as library:
        assert set(codes(library.search("bread"))) == {"p2", "p3"}
        assert library.tags() == [] and library.read("p2")["parts"] == ["caption", "comments"]
