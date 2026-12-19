import subprocess
from dataclasses import fields

import pytest

from reel_runbooks.config import DEFAULT_YAML, Config
from reel_runbooks.guard import Budget, ConnectorNotPinned, check_connector


def git_checkout(tmp_path, requirements):
    repo = tmp_path / "connector"
    repo.mkdir()
    (repo / "requirements.txt").write_text(requirements)
    env = {"GIT_AUTHOR_NAME": "t", "GIT_AUTHOR_EMAIL": "t@t", "GIT_COMMITTER_NAME": "t", "GIT_COMMITTER_EMAIL": "t@t",
           "GIT_CONFIG_GLOBAL": "/dev/null", "PATH": "/usr/bin:/bin:/opt/homebrew/bin"}
    for argv in (["init", "-q"], ["add", "."], ["commit", "-q", "-m", "x"]):
        subprocess.run(["git", "-C", str(repo), *argv], check=True, env=env)
    head = subprocess.run(["git", "-C", str(repo), "rev-parse", "HEAD"], check=True, capture_output=True, text=True).stdout.strip()
    return repo, head


def test_pinned_checkout_with_new_mcp_passes(tmp_path):
    repo, head = git_checkout(tmp_path, "httpx==0.28.1\nmcp[cli]>=1.30.0,<2\n")
    check_connector(repo, expected_commit=head)


def test_wrong_commit_is_refused_and_names_the_expected_one(tmp_path):
    repo, _ = git_checkout(tmp_path, "mcp[cli]>=1.30.0,<2\n")
    with pytest.raises(ConnectorNotPinned, match="22b2a7f"):
        check_connector(repo)


def test_old_mcp_pin_is_refused(tmp_path):
    repo, head = git_checkout(tmp_path, "mcp==1.27.1\n")
    with pytest.raises(ConnectorNotPinned, match="mcp"):
        check_connector(repo, expected_commit=head)


def test_mcp_without_a_major_version_cap_is_refused(tmp_path):
    repo, head = git_checkout(tmp_path, "mcp>=1.30.0\n")
    with pytest.raises(ConnectorNotPinned, match="<2"):
        check_connector(repo, expected_commit=head)
def test_missing_checkout_is_refused(tmp_path):
    with pytest.raises(ConnectorNotPinned):
        check_connector(tmp_path / "nowhere")


class Clock:
    def __init__(self):
        self.now = 0.0

    def __call__(self):
        return self.now


def download_all(reels, budget, downloaded):
    """What the skill does: ask the budget before each Instagram request, stop when refused."""
    for i, reel in enumerate(reels):
        if not budget.try_spend():
            return len(reels) - i
        downloaded.append(reel)
    return 0


def test_hourly_budget_stops_reports_remaining_and_resumes_next_run(tmp_path):
    clock = Clock()
    reels = list(range(200))
    downloaded = []
    remaining = download_all(reels, Budget.load(tmp_path, clock), downloaded)
    assert (len(downloaded), remaining) == (150, 50)

    clock.now = 3601
    remaining = download_all(reels[150:], Budget.load(tmp_path, clock), downloaded)
    assert (len(downloaded), remaining) == (200, 0)


def test_daily_budget_caps_at_800(tmp_path):
    clock = Clock()
    granted = 0
    for hour in range(24):
        clock.now = hour * 3601.0
        budget = Budget.load(tmp_path, clock)
        while budget.try_spend() and granted < 2000:
            granted += 1
    assert granted == 800


def test_no_config_key_can_raise_the_limits():
    names = [f.name for f in fields(Config)] + DEFAULT_YAML.split()
    assert not any(word in name for name in names for word in ("limit", "budget", "rate", "pacing"))
