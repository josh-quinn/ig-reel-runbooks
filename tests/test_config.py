from pathlib import Path

from reel_runbooks.config import Config, config_file, load_config


def test_first_run_creates_defaults(isolated_config_root):
    cfg = load_config()
    path = isolated_config_root / "reel-runbooks" / "config.yaml"
    assert path.exists()
    assert isinstance(cfg, Config)
    assert cfg.frame_cap == 12
    assert cfg.keep_media is False
    assert cfg.kb_path == Path("~/development/reel-kb").expanduser()
    for key in ("kb_path", "whisper_model", "frame_cap", "keep_media", "connector_path"):
        assert f"{key}:" in path.read_text()


def test_edited_file_is_preserved(isolated_config_root):
    path = config_file()
    path.parent.mkdir(parents=True)
    edited = "# mine\nframe_cap: 5\nkeep_media: true\n"
    path.write_text(edited)
    cfg = load_config()
    assert path.read_text() == edited
    assert cfg.frame_cap == 5
    assert cfg.keep_media is True
    assert cfg.whisper_model


def test_tools_config_override(isolated_config_root):
    assert config_file() == isolated_config_root / "reel-runbooks" / "config.yaml"
    load_config()
    assert config_file().exists()


def test_db_path_defaults_under_kb_path(isolated_config_root, tmp_path):
    path = config_file()
    path.parent.mkdir(parents=True)
    path.write_text(f"kb_path: {tmp_path / 'kb'}\n")
    assert load_config().db_path == tmp_path / "kb" / "reel-runbooks.db"
    assert load_config().db_path == tmp_path / "kb" / "reel-runbooks.db"
    assert path.read_text() == f"kb_path: {tmp_path / 'kb'}\n"


def test_db_path_default_follows_default_kb_and_is_in_generated_file(isolated_config_root):
    assert load_config().db_path == Path("~/development/reel-kb").expanduser() / "reel-runbooks.db"
    assert "db_path:" in config_file().read_text()


def test_explicit_db_path(isolated_config_root, tmp_path):
    path = config_file()
    path.parent.mkdir(parents=True)
    path.write_text(f"db_path: {tmp_path / 'x.db'}\n")
    assert load_config().db_path == tmp_path / "x.db"


def test_custom_kb_path(isolated_config_root, tmp_path):
    path = config_file()
    path.parent.mkdir(parents=True)
    path.write_text(f"kb_path: {tmp_path / 'kb'}\n")
    assert load_config().kb_path == tmp_path / "kb"
