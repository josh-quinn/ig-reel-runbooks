from reel_notes.bundle import Bundle
from reel_notes.config import Config
from reel_notes.kb import note_path
from reel_notes.notes import Tab, render_note


STUB_TAB = Tab("Try it", "~5 min", "Run `stub`.", ["Run `stub --help`."], "It prints help.", ["not shown in the video"])


def sample_note(bundle: Bundle, **changes) -> str:
    args = dict(tool="Stub Tool", summary="A stub tool.", area="coding", topics=["repos"], type="tool-demo",
                tags=["cli"], repo_links=[], overview=["It is a stub."], tabs=[STUB_TAB])
    return render_note(bundle, **{**args, **changes})


def stub_note_writer(cfg: Config):
    """Stands in for the note-writing subagent: writes a valid note from a bundle."""

    def write(bundle: Bundle) -> None:
        path = note_path(cfg.kb_path, bundle.shortcode, "Stub Tool")
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(sample_note(bundle))

    return write


def fake_thumbnail(video, dest) -> None:
    dest.parent.mkdir(parents=True, exist_ok=True)
    dest.write_bytes(b"jpg")
