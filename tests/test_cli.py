import json
from pathlib import Path

from reel_notes.bundle import Bundle
from reel_notes.cli import COMMANDS, main
from reel_notes.config import load_config
from stubs import sample_note, stub_note_writer

FIXTURE = Path(__file__).parent / "fixtures" / "reel.mp4"


def test_every_documented_command_runs_on_the_fixture(isolated_config_root, tmp_path, capsys):
    kb, work = tmp_path / "kb", tmp_path / "work"
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\nwork_path: {work}\nconnector_path: {tmp_path / 'no-connector'}\n")
    video = work / "downloads" / "fix1.mp4"
    video.parent.mkdir(parents=True)
    video.write_bytes(FIXTURE.read_bytes())
    manifest = tmp_path / "manifest.json"
    manifest.write_text(json.dumps([{"shortcode": "fix1", "url": "https://instagram.com/reel/fix1", "video": str(video)}]))

    assert main(["extract", str(manifest)]) == 0
    out = capsys.readouterr().out
    assert f"bundle {work / 'bundles' / 'fix1.json'}" in out

    assert main(["status"]) == 0
    assert "awaiting notes: 1" in capsys.readouterr().out

    stub_note_writer(load_config())(Bundle(**json.loads((work / "bundles" / "fix1.json").read_text())))
    assert main(["finish", "fix1"]) == 0
    assert main(["index"]) == 0
    assert main(["check"]) == 0
    assert main(["status"]) == 0
    assert "noted: 1" in capsys.readouterr().out
    assert main(["vocab"]) == 0
    assert main(["site"]) == 0
    assert (kb / "site" / "fix1.html").exists() and (kb / "thumbs" / "fix1.jpg").exists()
    assert main(["develop-prompt", "fix1"]) == 0
    assert main(["check"]) == 0
    capsys.readouterr()
    assert main(["regen"]) == 0
    assert f"bundle {work / 'bundles' / 'fix1.json'}" in capsys.readouterr().out
    assert not video.exists()

    assert main(["extract", str(manifest)]) == 0
    assert "extracted 0" in capsys.readouterr().out

    assert main(["budget"]) == 0
    assert main(["budget", "spend"]) == 0
    assert main(["guard"]) == 2
    assert main(["config"]) == 0
    assert set(COMMANDS) == {"config", "guard", "budget", "extract", "finish", "index", "check", "status", "regen", "vocab", "develop-prompt", "site", "brief", "assemble", "fetch-export", "doctor"}


def test_vocab_prints_allowed_and_existing_values(isolated_config_root, tmp_path, capsys):
    kb = tmp_path / "kb"
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\n")
    bundle = Bundle("v1", "https://instagram.com/reel/v1", "a", "", "2026-12-01", "", "")
    (kb / "notes").mkdir(parents=True)
    (kb / "notes" / "v1-stub.md").write_text(sample_note(bundle, topics=["agentic-sdlc"], tags=["golang"]))
    assert main(["vocab"]) == 0
    out = capsys.readouterr().out
    assert "areas: coding, design" in out and "types: guide, information" in out
    assert "topics: agentic-sdlc" in out and "tags: golang" in out
