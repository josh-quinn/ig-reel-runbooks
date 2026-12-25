import platform
import shutil
import sqlite3
from collections.abc import Callable
from dataclasses import dataclass

from . import app


@dataclass(frozen=True)
class Check:
    name: str
    ok: bool
    required: bool
    hint: str


@dataclass(frozen=True)
class Tool:
    name: str
    required: bool
    hint: str
    purpose: str


TOOLS = (
    Tool("ffmpeg", True, "brew install ffmpeg", "audio, frames and thumbnails"),
    Tool("mlx_whisper", True, "uv tool install mlx-whisper", "speech to text"),
    Tool("yt-dlp", True, "brew install yt-dlp", "download public reels without login"),
    Tool(app.PROGRAM, False, app.INSTALL_HINT, "the app"),
    Tool("claude", False, "https://claude.com/claude-code", "writes the notes (Haiku subagents)"),
    Tool("node", False, "brew install node", "only for the site's JavaScript tests"),
)


def has_fts5() -> bool:
    try:
        sqlite3.connect(":memory:").execute("CREATE VIRTUAL TABLE probe USING fts5(x)")
    except sqlite3.OperationalError:
        return False
    return True


def run_checks(which: Callable[[str], str | None] | None = None,
               system: tuple[str, str] | None = None,
               fts5: Callable[[], bool] = has_fts5) -> list[Check]:
    which = which or shutil.which
    os_name, arch = system or (platform.system(), platform.machine())
    checks = [Check("apple-silicon-mac", (os_name, arch) == ("Darwin", "arm64"), True,
                    "needs a Mac with Apple Silicon (mlx-whisper and Apple Vision OCR)")]
    checks.append(Check("sqlite-fts5", fts5(), True, "needs a Python whose SQLite has FTS5 (search uses it); reinstall Python, e.g. with uv"))
    checks += [Check(t.name, which(t.name) is not None, t.required, t.hint) for t in TOOLS]
    return checks


def report(checks: list[Check]) -> tuple[list[str], bool]:
    lines = []
    for c in checks:
        status = "ok" if c.ok else ("MISSING" if c.required else "optional, missing")
        lines.append(f"{status} {c.name}" + ("" if c.ok else f"  ->  {c.hint}"))
    return lines, all(c.ok or not c.required for c in checks)
