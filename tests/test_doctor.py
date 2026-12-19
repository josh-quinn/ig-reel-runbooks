from reel_runbooks.cli import main
from reel_runbooks.doctor import Check, has_fts5, run_checks

MAC = ("Darwin", "arm64")


def names(checks: list[Check], ok: bool) -> list[str]:
    return [c.name for c in checks if c.ok is ok]


def test_everything_present_passes():
    checks = run_checks(which=lambda tool: f"/bin/{tool}", system=MAC)
    assert names(checks, False) == []
    assert {"ffmpeg", "mlx_whisper", "yt-dlp", "apple-silicon-mac"} <= set(names(checks, True))


def test_missing_tool_fails_with_an_install_hint():
    checks = run_checks(which=lambda tool: None if tool == "ffmpeg" else f"/bin/{tool}", system=MAC)
    failed = [c for c in checks if not c.ok]
    assert [c.name for c in failed] == ["ffmpeg"] and "brew install ffmpeg" in failed[0].hint


def test_optional_tools_do_not_fail_the_run(capsys):
    checks = run_checks(which=lambda tool: None if tool in ("claude", "node") else f"/bin/{tool}", system=MAC)
    assert all(c.ok or not c.required for c in checks)


def test_other_platforms_are_flagged():
    checks = run_checks(which=lambda tool: f"/bin/{tool}", system=("Linux", "x86_64"))
    assert names(checks, False) == ["apple-silicon-mac"]


def test_doctor_command_exits_nonzero_when_a_required_tool_is_missing(monkeypatch, capsys):
    monkeypatch.setattr("shutil.which", lambda tool: None)
    assert main(["doctor"]) == 1
    out = capsys.readouterr().out
    assert "MISSING ffmpeg" in out and "brew install ffmpeg" in out


def test_missing_fts5_fails_with_a_hint():
    checks = run_checks(which=lambda tool: f"/bin/{tool}", system=MAC, fts5=lambda: False)
    failed = [c for c in checks if not c.ok]
    assert [c.name for c in failed] == ["sqlite-fts5"] and failed[0].required and "FTS5" in failed[0].hint


def test_this_python_has_fts5():
    assert has_fts5()
