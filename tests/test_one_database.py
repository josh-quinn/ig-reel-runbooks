"""The app and the tool share one database, whichever of them starts first. Needs the built app: `make app`."""
import os
import sqlite3
import subprocess
from pathlib import Path

import pytest

from reel_runbooks import cli
from reel_runbooks.library import Library

APP = Path(__file__).parents[1] / "app" / "target" / "debug" / "reel-runbooks-app"
pytestmark = pytest.mark.skipif(not APP.exists(), reason="the app is not built")


def test_the_app_starts_first_then_the_tool_on_one_database(tmp_path, monkeypatch, capsys):
    monkeypatch.setenv("HOME", str(tmp_path))
    monkeypatch.setenv("TOOLS_CONFIG", str(tmp_path / "config"))
    for args in (["sample", str(tmp_path / "export")], ["import", str(tmp_path / "export")]):
        subprocess.run([APP, *args], check=True, capture_output=True, env=os.environ)

    assert cli.main(["status"]) == 0

    databases = list(tmp_path.rglob("*.db"))
    assert databases == [tmp_path / "development" / "reel-kb" / "reel-runbooks.db"]
    tables = {name for (name,) in sqlite3.connect(databases[0]).execute("SELECT name FROM sqlite_master")}
    assert {"posts", "reels"} <= tables
    with Library(databases[0]) as library:
        assert library.search("noodles")["items"] and library.folders()
    settings = sorted(p.name for p in (tmp_path / "config" / "reel-runbooks").iterdir())
    assert settings == ["app.yaml", "config.yaml"]
