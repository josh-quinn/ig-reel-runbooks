from reel_runbooks.bundle import Bundle
from reel_runbooks.config import load_config
from reel_runbooks.notes import Tab, parse_note, render_note
from reel_runbooks.store import Extraction, NoteRecord, ReelRecord, Status

STUB_TAB = Tab("Try it", "~5 min", "Run `stub`.", ["Run `stub --help`."], "It prints help.", ["not shown in the video"])


def sample_note(bundle: Bundle, **changes) -> str:
    args = dict(tool="Stub Tool", summary="A stub tool.", area="coding", topics=["repos"], type="tool-demo",
                tags=["cli"], repo_links=[], overview=["It is a stub."], tabs=[STUB_TAB])
    return render_note(bundle, **{**args, **changes})


def fake_thumbnail(video, dest) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(b"jpg")


def put_reel(store, shortcode, status=Status.EXTRACTED, transcript="Install it with pip.", caption="Cool #python #cli tool",
             ocr="pip install x", author="someowner", saved_date="2026-12-01"):
    """A reel row in the given status; extracted ones carry an extraction row too."""
    store.add_reel(ReelRecord(shortcode, f"https://www.instagram.com/reel/{shortcode}/", author, caption, saved_date))
    if status is Status.SAVED:
        return
    store.move(shortcode, Status.DOWNLOADED)
    if status is Status.EXTRACTED:
        store.store_extraction(Extraction(shortcode, transcript, ocr, b"jpg"))


def put_noted(store, shortcode, author="dev", saved_date="2026-12-01", caption="", transcript="spoken words", **changes) -> str:
    """A noted reel, stored from the note render_note writes. Returns the note text the file-based path produced."""
    put_reel(store, shortcode, transcript=transcript, caption=caption, author=author, saved_date=saved_date)
    bundle = Bundle(shortcode, f"https://www.instagram.com/reel/{shortcode}/", author, caption, saved_date, "", "")
    text = sample_note(bundle, **changes)
    note, meta = parse_note(text), parse_note(text).meta
    store.store_note(NoteRecord(shortcode, meta["tool"], note.title, meta["summary"], meta["area"], meta["type"], note.overview,
                                note.runbook, tuple(meta["repo_links"]), tuple(meta["topics"]), tuple(meta["tags"])))
    return text


def fixture_config(tmp_path, isolated_config_root):
    """Config for a kb and work dir under tmp_path; the database lives in the kb."""
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    return load_config()
