from reel_runbooks.bundle import Bundle
from reel_runbooks.notes import Tab, parse_front_matter, parse_note, render_note, validate_note

BUNDLE = Bundle("abc", "https://instagram.com/reel/abc", "dev: the author", "cap", "2026-12-01", "talk", "ocr")


def tab(name="Install", **changes):
    args = dict(name=name, time="~5 min", first_action="Run `brew install rg`.",
                steps=["Install it", "Run `rg foo`"], check="`rg --version` prints a version.",
                gotchas=["Respects .gitignore.", "Version not shown in the video"])
    return Tab(**{**args, **changes})


def good_note(tabs=None, **changes):
    args = dict(tool="Ripgrep", summary="Fast grep: written in Rust.", area="coding", topics=["repos"], type="tool-demo",
                tags=["cli", "search"], repo_links=["https://github.com/BurntSushi/ripgrep"],
                overview=["A grep.", "Fast."], tabs=tabs or [tab()])
    return render_note(BUNDLE, **{**args, **changes})


def test_rendered_note_passes_validation_and_round_trips():
    text = good_note()
    assert validate_note(text) == []
    meta, _ = parse_front_matter(text)
    assert meta["tool"] == "Ripgrep" and meta["author"] == "dev: the author"
    assert meta["tags"] == ["cli", "search"] and meta["thumbnail"] == "thumbs/abc.jpg"
    assert "**First action:** Run `brew install rg`." in text
    assert "1. Install it" in text and "2. Run `rg foo`" in text
    assert "**Time:** ~5 min" in text and "**Check it worked:**" in text


def test_parse_note_splits_overview_and_tabs():
    note = parse_note(good_note(tabs=[tab("Install"), tab("Use")]))
    assert note.title == "Ripgrep"
    assert "A grep." in note.overview and "Runbook" not in note.overview
    assert [t.name for t in note.tabs] == ["Install", "Use"]
    assert "Run `rg foo`" in note.tabs[1].body


def test_note_with_no_tabs_fails():
    text = good_note().replace("### Tab: Install", "### Install")
    assert any("tab" in p for p in validate_note(text))


def test_tab_missing_runbook_parts_fails():
    for part in ("**First action:**", "**Check it worked:**", "**Time:**", "1. Install it"):
        text = good_note().replace(part, "x")
        assert any("Install" in p for p in validate_note(text)), part


def test_lists_over_five_items_fail():
    assert any("5" in p for p in validate_note(good_note(overview=[f"b{i}" for i in range(6)])))
    assert any("5" in p for p in validate_note(good_note(tabs=[tab(steps=[f"s{i}" for i in range(6)])])))
    assert validate_note(good_note(overview=[f"b{i}" for i in range(5)])) == []


def test_bullets_inside_code_fences_are_not_counted():
    steps = ["Run:\n\n```\n" + "\n".join(f"- line {i}" for i in range(8)) + "\n```"]
    assert validate_note(good_note(tabs=[tab(steps=steps)])) == []


def test_note_missing_a_front_matter_key_fails():
    text = good_note().replace("source_url:", "url:")
    assert any("source_url" in problem for problem in validate_note(text))


def test_note_missing_a_section_or_front_matter_fails():
    assert any("Overview" in p for p in validate_note(good_note().replace("## Overview", "## Stuff")))
    assert any("Runbook" in p for p in validate_note(good_note().replace("## Runbook", "## Stuff")))
    assert validate_note("# just text") != []


def test_tab_names_of_one_or_two_words_pass_and_longer_ones_name_the_tab():
    assert validate_note(good_note(tabs=[tab("Download"), tab("Install skill")])) == []
    problems = validate_note(good_note(tabs=[tab("Download"), tab("Install the whole skill")]))
    assert any("Install the whole skill" in p and "2 words" in p for p in problems)


def test_writer_template_has_no_comment_markers():
    from reel_runbooks.notes import TEMPLATE
    assert "<!--" not in TEMPLATE.read_text()
    assert "<!--" not in good_note()


MARKED = good_note().replace("### Tab:", "<!-- tab -->\n### Tab:").replace("\nTranscript:", "\n<!-- /tab -->\nTranscript:")


def test_note_with_copied_markers_is_rejected_and_parsed_without_them():
    assert any("comment" in p and "marker" in p for p in validate_note(MARKED))
    note = parse_note(MARKED)
    assert all("<!--" not in t.body for t in note.tabs) and [t.name for t in note.tabs] == ["Install"]


def test_comment_markers_inside_code_fences_are_allowed():
    fenced = good_note().replace("**Check it worked:**", "```\n<!-- ok -->\n```\n**Check it worked:**")
    assert validate_note(fenced) == []
