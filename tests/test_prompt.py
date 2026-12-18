from dataclasses import replace

from reel_notes.bundle import Bundle, write_bundle
from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.prompt import develop_prompt
from stubs import sample_note


def fixture_kb(tmp_path, isolated_config_root):
    kb, work = tmp_path / "kb", tmp_path / "work"
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\nwork_path: {work}\n")
    bundle = Bundle("p1", "https://instagram.com/reel/p1", "dev", "Try this tool #cli", "2026-12-01", "spoken", "ocr")
    (kb / "notes").mkdir(parents=True)
    (kb / "notes" / "p1-stub.md").write_text(sample_note(bundle))
    write_bundle(bundle, work / "bundles")
    return kb, work


def test_prompt_has_goal_note_url_caption_and_absolute_paths(tmp_path, isolated_config_root):
    fixture_kb(tmp_path, isolated_config_root)
    cfg = load_config()
    text = develop_prompt(cfg, "p1")
    assert "fuller runbook" in text and "verify" in text.lower() and "not shown in the video" in text
    assert "### Tab: Try it" in text
    assert "https://instagram.com/reel/p1" in text
    assert "Try this tool #cli" in text
    assert str(cfg.kb_path / "transcripts" / "p1.txt") in text
    assert str(cfg.work_path / "bundles" / "p1.json") in text
    assert str(cfg.kb_path / "transcripts" / "p1.txt").startswith("/")


def test_prompt_without_a_bundle_says_so(tmp_path, isolated_config_root):
    kb, work = fixture_kb(tmp_path, isolated_config_root)
    (work / "bundles" / "p1.json").unlink()
    assert "Caption: not available" in develop_prompt(load_config(), "p1")


def test_develop_prompt_command_prints_it_and_fails_for_unknown_reel(tmp_path, isolated_config_root, capsys):
    fixture_kb(tmp_path, isolated_config_root)
    assert main(["develop-prompt", "p1"]) == 0
    assert "https://instagram.com/reel/p1" in capsys.readouterr().out
    assert main(["develop-prompt", "nope"]) == 1
