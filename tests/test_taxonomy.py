import yaml

from reel_runbooks.bundle import Bundle
from reel_runbooks.notes import Tab, render_note, validate_note
from reel_runbooks.taxonomy import DEFAULT_AREAS, DEFAULT_TYPES, load_taxonomy, taxonomy_file

BUNDLE = Bundle("abc", "https://instagram.com/reel/abc", "dev", "cap", "2026-12-01", "talk", "ocr")
TAB = Tab("Install", "~5 min", "Run `brew install x`.", ["Run `x --version`"], "It prints a version.", ["not shown in the video"])


def note(**changes):
    args = dict(tool="X", summary="s", area="coding", topics=["repos"], type="guide", tags=["cli"], repo_links=[],
                overview=["Does x."], tabs=[TAB])
    return render_note(BUNDLE, **{**args, **changes})


def test_default_taxonomy_is_created_once_and_never_rewritten():
    path = taxonomy_file()
    assert not path.exists()
    tax = load_taxonomy()
    assert tax.areas == DEFAULT_AREAS == ("coding", "design", "business", "health", "life", "learning", "other")
    assert tax.types == DEFAULT_TYPES == ("guide", "information", "tool-demo", "opinion")
    path.write_text(yaml.safe_dump({"areas": ["gardening"], "types": ["rant"]}))
    again = load_taxonomy()
    assert again.areas == ("gardening",) and again.types == ("rant",)
    assert yaml.safe_load(path.read_text())["areas"] == ["gardening"]


def test_allowed_values_pass():
    assert validate_note(note()) == []


def test_disallowed_area_and_type_fail_and_list_allowed_values():
    problems = validate_note(note(area="cooking", type="meme"))
    assert any("area" in p and "cooking" in p and "coding" in p for p in problems)
    assert any("type" in p and "meme" in p and "guide" in p for p in problems)


def test_missing_values_fail():
    for key in ("area", "topics", "type", "tags", "thumbnail"):
        text = note().replace(f"\n{key}:", f"\nx{key}:")
        assert any(key in p for p in validate_note(text)), key
    assert any("topics" in p for p in validate_note(note(topics=[])))
    assert any("area" in p for p in validate_note(note(area="")))


def test_edited_vocabulary_changes_validation():
    taxonomy_file().parent.mkdir(parents=True)
    taxonomy_file().write_text(yaml.safe_dump({"areas": ["cooking"], "types": ["guide"]}))
    assert validate_note(note(area="cooking")) == []
    assert any("area" in p for p in validate_note(note(area="coding")))
