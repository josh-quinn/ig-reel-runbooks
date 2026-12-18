from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.prompt import develop_prompt
from reel_notes.store import Store
from stubs import fixture_config, put_noted


def fixture_note(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "p1", caption="Try this tool #cli")
    return cfg


def test_prompt_has_goal_note_url_caption_and_absolute_paths(tmp_path, isolated_config_root):
    cfg = fixture_note(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        text = develop_prompt(cfg, store.get_view("p1"))
    assert "fuller runbook" in text and "verify" in text.lower() and "not shown in the video" in text
    assert "### Tab: Try it" in text
    assert "https://www.instagram.com/reel/p1/" in text
    assert "Try this tool #cli" in text
    assert str(cfg.kb_path / "transcripts" / "p1.txt") in text
    assert str(cfg.kb_path / "transcripts" / "p1.txt").startswith("/")


def test_prompt_with_no_caption_says_so(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "p2")
        assert "Caption: not available" in develop_prompt(cfg, store.get_view("p2"))


def test_develop_prompt_command_prints_it_and_fails_for_unknown_reel(tmp_path, isolated_config_root, capsys):
    fixture_note(tmp_path, isolated_config_root)
    assert main(["develop-prompt", "p1"]) == 0
    assert "https://www.instagram.com/reel/p1/" in capsys.readouterr().out
    assert main(["develop-prompt", "nope"]) == 1
