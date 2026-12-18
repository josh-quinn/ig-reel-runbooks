import json
import re
import subprocess
from pathlib import Path

PINNED_COMMIT = "22b2a7f48628c4f55b361418d906dc40b825af66"
MIN_MCP = (1, 30, 0)
HOURLY_LIMIT = 150
DAILY_LIMIT = 800


class ConnectorNotPinned(RuntimeError):
    pass


def _mcp_requirement(checkout: Path) -> tuple[tuple[int, ...], bool] | None:
    for name in ("requirements.txt", "pyproject.toml"):
        path = checkout / name
        if path.exists():
            match = re.search(r"""^\s*["']?mcp(?:\[[^\]]*\])?\s*(?:==|>=|~=)\s*([\d.]+)([^\n"']*)""", path.read_text(), re.M)
            if match:
                return tuple(int(part) for part in match.group(1).split(".")), "<2" in match.group(2).replace(" ", "")
    return None
def check_connector(checkout: Path, expected_commit: str = PINNED_COMMIT) -> None:
    try:
        head = subprocess.run(["git", "-C", str(checkout), "rev-parse", "HEAD"], check=True, capture_output=True,
                              text=True).stdout.strip()
    except (subprocess.CalledProcessError, FileNotFoundError, NotADirectoryError) as err:
        raise ConnectorNotPinned(f"{checkout} is not a git checkout; expected commit {expected_commit[:7]}") from err
    if head != expected_commit:
        raise ConnectorNotPinned(f"connector is at {head[:7]}, expected commit {expected_commit[:7]}")
    found = _mcp_requirement(checkout)
    if found is None or found[0] < MIN_MCP or not found[1]:
        wanted = ".".join(map(str, MIN_MCP))
        raise ConnectorNotPinned(f"connector must require mcp>={wanted},<2 (mcp 2.x breaks it), found {found}")


class Budget:
    """Rolling-window request counter. The limits are constants on purpose: no setting can raise them."""

    def __init__(self, path: Path, clock, stamps: list[float]):
        self.path, self.clock, self.stamps = path, clock, stamps

    @classmethod
    def load(cls, directory: Path, clock) -> "Budget":
        path = directory / "budget.json"
        return cls(path, clock, json.loads(path.read_text()) if path.exists() else [])

    def _within(self, seconds: int) -> int:
        return sum(1 for t in self.stamps if t > self.clock() - seconds)

    def remaining(self) -> tuple[int, int]:
        return HOURLY_LIMIT - self._within(3600), DAILY_LIMIT - self._within(86400)

    def try_spend(self) -> bool:
        if min(self.remaining()) <= 0:
            return False
        self.stamps = [t for t in self.stamps if t > self.clock() - 86400] + [self.clock()]
        self.path.parent.mkdir(parents=True, exist_ok=True)
        self.path.write_text(json.dumps(self.stamps))
        return True
