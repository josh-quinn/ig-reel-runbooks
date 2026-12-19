import re
from pathlib import Path

import yaml

from reel_runbooks.cli import COMMANDS

SKILL = Path(__file__).parent.parent / "skills" / "reel-runbooks" / "SKILL.md"


def parts():
    head, body = SKILL.read_text()[4:].split("\n---\n", 1)
    return yaml.safe_load(head), body


def test_skill_front_matter_is_complete():
    meta, _ = parts()
    assert meta["name"] == "reel-runbooks"
    assert meta["description"].strip()
    assert meta["allowed-tools"].strip()


def test_every_documented_script_command_exists():
    _, body = parts()
    used = set(re.findall(r"^reel-runbooks ([\w-]+)", body, re.M))
    assert used and used <= set(COMMANDS)
    assert {"guard", "budget", "extract", "finish", "index", "check", "status"} <= used


def test_skill_documents_sync_and_status():
    _, body = parts()
    for heading in ("## sync", "## status"):
        assert heading in body


# Names from the audited connector's docs/TOOLS.md (commit 22b2a7f). Only these may be allowed.
READ_AND_DOWNLOAD = {
    "auth_status", "get_saved_collections", "get_saved_posts", "download_media",
    "start_bulk_download", "bulk_download_status", "cancel_bulk_download",
}
OTHER_CONNECTOR_TOOLS = {
    "list_accounts", "get_home_feed", "get_user_profile", "get_user_posts", "get_post",
    "get_user_reels", "get_post_comments", "search_users", "search_hashtag",
    "get_followers", "get_following",
}


def test_allowed_tools_cover_only_listing_and_download_on_the_connector():
    meta, _ = parts()
    tools = meta["allowed-tools"].split()
    connector = {t.removeprefix("mcp__instagram__") for t in tools if t.startswith("mcp__")}
    assert connector == READ_AND_DOWNLOAD
    assert not connector & OTHER_CONNECTOR_TOOLS
    assert all(t.startswith("mcp__instagram__") for t in tools if t.startswith("mcp__"))


def test_writer_rules_cover_the_runbook_format():
    from reel_runbooks.brief import RULES

    for phrase in ("### Tab:", "First action", "Check it worked", "not shown in the video", "at most 5",
                   "exactly one", "reuse"):
        assert phrase in RULES, phrase


def test_skill_has_writers_write_bodies_and_the_lead_assemble_them():
    _, body = parts()
    for phrase in ("reel-runbooks brief", "reel-runbooks assemble", "reel-runbooks fetch-export", "bodies/", "batch"):
        assert phrase in body, phrase
    assert "follow the template path" not in body and "scripts/fetch_from_export" not in body


def test_writer_rules_demand_estimates_specific_tab_names_and_an_example():
    from reel_runbooks.brief import RULES
    for phrase in ("YOUR estimate", "Never a bare generic verb", "Example tab:", "tab for each"):
        assert phrase in RULES, phrase
