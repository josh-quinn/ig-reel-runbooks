import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).parent))


@pytest.fixture(autouse=True)
def isolated_config_root(tmp_path, monkeypatch):
    """Every test gets its own config root, so none can reach the real ~/.config."""
    root = tmp_path / "config-root"
    monkeypatch.setenv("TOOLS_CONFIG", str(root))
    return root
