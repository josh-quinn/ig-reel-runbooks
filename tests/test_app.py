"""The tool's side of the app: opening it, the one import and the check."""
import json
import os
import tomllib
from pathlib import Path

import pytest

from reel_runbooks import app
from reel_runbooks.cli import main
from reel_runbooks.doctor import report, run_checks

SAVED = [{"timestamp": 1700000000, "label_values": [{"label": "URL", "value": "https://www.instagram.com/reel/AAA/"}]}]


@pytest.fixture
def export(tmp_path, isolated_config_root):
    folder = tmp_path / "export"
    folder.mkdir()
    (folder / "saved_posts.json").write_text(json.dumps(SAVED))
    settings = isolated_config_root / "reel-runbooks"
    settings.mkdir(parents=True)
    (settings / "config.yaml").write_text(f"kb_path: {tmp_path / 'kb'}\n")
    return folder


@pytest.fixture
def installed(tmp_path, monkeypatch):
    """A stand-in for the app that records what it was asked, and ends with the code in `status`."""
    program, asked, status = tmp_path / "reel-runbooks-app", tmp_path / "asked", tmp_path / "status"
    program.write_text(f'#!/bin/sh\necho "$@" >> {asked}\nexit $(cat {status} 2>/dev/null || echo 0)\n')
    program.chmod(0o755)
    monkeypatch.setattr(app, "find", lambda: str(program))
    return lambda: asked.read_text().splitlines() if asked.exists() else []


def test_app_replaces_the_command_with_the_app(installed, monkeypatch):
    started = []
    monkeypatch.setattr(os, "execv", lambda path, args: started.append(args[1:]))
    main(["app"])
    assert started == [["serve"]]


def test_app_that_is_not_installed_says_how_to_install_it(capsys):
    assert main(["app"]) == 1
    assert "scripts/install.sh" in capsys.readouterr().err


def test_import_fills_the_reels_and_the_app_and_can_run_again(export, installed, capsys):
    assert main(["import", str(export)]) == 0
    assert main(["import", str(export / "saved_posts.json")]) == 0
    assert installed() == [f"import {export}"] * 2
    assert capsys.readouterr().out.split("\n")[:2] == ["imported 1", "imported 0"]


def test_reels_only_leaves_the_app_alone(export, installed):
    assert main(["import", "--reels-only", str(export / "saved_posts.json")]) == 0
    assert installed() == []


def test_import_without_the_app_says_the_posts_were_not_imported(export, capsys):
    assert main(["import", str(export)]) == 0
    out = capsys.readouterr().out
    assert "imported 1" in out and "posts were not imported" in out


def test_import_fails_when_the_app_import_fails(export, installed, tmp_path):
    (tmp_path / "status").write_text("1")
    assert main(["import", str(export)]) == 1


def test_the_check_names_a_missing_app_and_stays_ready():
    lines, ok = report(run_checks(which=lambda name: None if name == "reel-runbooks-app" else name,
                                  system=("Darwin", "arm64")))
    assert ok
    assert any("reel-runbooks-app" in line and "scripts/install.sh" in line for line in lines)


def test_both_programs_are_version_1_0_0(capsys):
    with pytest.raises(SystemExit):
        main(["--version"])
    assert capsys.readouterr().out == "reel-runbooks 1.0.0\n"
    crate = tomllib.loads((Path(__file__).parents[1] / "app" / "Cargo.toml").read_text())
    assert crate["package"]["version"] == "1.0.0"
