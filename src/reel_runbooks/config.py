import os
from dataclasses import dataclass, fields
from pathlib import Path

import yaml

TOOL = "reel-runbooks"

DEFAULT_YAML = """\
# reel-runbooks settings. Edit freely; this file is never rewritten once it exists.

# Where the notes, transcripts, database and index are written (user data, not config).
kb_path: ~/development/reel-kb
# Scratch folder for downloaded media, briefs and writer body files.
work_path: ~/.local/share/reel-runbooks/work
# mlx-whisper model used for transcription.
whisper_model: mlx-community/whisper-small-mlx
# Most frames OCR'd per reel.
frame_cap: 12
# Keep video, audio and frames after a reel is processed.
keep_media: false
# Checkout of the audited instagram-mcp connector.
connector_path: ~/development/instagram-mcp
# SQLite database holding all reel state. Empty means <kb_path>/reel-runbooks.db.
db_path: ""
"""


@dataclass(frozen=True)
class Config:
    kb_path: Path
    work_path: Path
    whisper_model: str
    frame_cap: int
    keep_media: bool
    connector_path: Path
    db_path: Path


def config_dir() -> Path:
    root = os.environ.get("TOOLS_CONFIG") or "~/.config/jq-tools"
    return Path(root).expanduser() / TOOL


def config_file() -> Path:
    return config_dir() / "config.yaml"


def load_config() -> Config:
    path = config_file()
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(DEFAULT_YAML)
    values = {**yaml.safe_load(DEFAULT_YAML), **(yaml.safe_load(path.read_text()) or {})}
    values["db_path"] = values["db_path"] or Path(values["kb_path"]).expanduser() / "reel-runbooks.db"
    kinds = {f.name: f.type for f in fields(Config)}
    return Config(**{k: Path(v).expanduser() if kinds[k] is Path else v for k, v in values.items() if k in kinds})
