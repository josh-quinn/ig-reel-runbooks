import re
from pathlib import Path

import yaml

from reel_runbooks.config import DEFAULT_YAML

README = Path(__file__).parent.parent / "README.md"


def test_documented_config_keys_match_default_file():
    documented = set(re.findall(r"^\| `(\w+)` \|", README.read_text(), re.M))
    assert documented == set(yaml.safe_load(DEFAULT_YAML))


def test_readme_and_skill_document_every_command():
    from reel_runbooks.cli import COMMANDS

    skill = (README.parent / "skills" / "reel-runbooks" / "SKILL.md").read_text()
    for command in COMMANDS:
        assert f"`{command}`" in README.read_text(), command
        assert f"reel-runbooks {command}" in skill, command
    assert "taxonomy.yaml" in README.read_text()
