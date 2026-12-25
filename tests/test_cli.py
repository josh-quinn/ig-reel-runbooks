from pathlib import Path

from stubs import fake_thumbnail, put_reel
from test_assemble import BODY

from reel_runbooks.cli import COMMANDS, main
from reel_runbooks.config import load_config
from reel_runbooks.extract import Tools
from reel_runbooks.store import Status, Store

FIXTURE = Path(__file__).parent / "fixtures" / "reel.mp4"


def fake_tools():
    return Tools(extract_audio=lambda video, wav: None, transcribe=lambda audio, model: "brew install ffmpeg",
                 sample_frames=lambda video, out_dir, cap: [], ocr=lambda image: "", thumbnail=fake_thumbnail)


def test_every_documented_command_runs_on_the_fixture(isolated_config_root, tmp_path, capsys, monkeypatch):
    monkeypatch.setattr("reel_runbooks.cli.Tools", fake_tools)
    kb, work = tmp_path / "kb", tmp_path / "work"
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {kb}\nwork_path: {work}\nconnector_path: {tmp_path / 'no-connector'}\n")
    video = work / "downloads" / "fix1.mp4"
    video.parent.mkdir(parents=True)
    video.write_bytes(FIXTURE.read_bytes())
    with Store(load_config().db_path) as store:
        put_reel(store, "fix1", Status.DOWNLOADED, caption="")

    assert main(["extract"]) == 0
    assert "extracted fix1" in capsys.readouterr().out
    assert main(["brief", "fix1"]) == 0
    body = tmp_path / "fix1-body.md"
    body.write_text(BODY)
    assert main(["assemble", "fix1", str(body)]) == 0
    assert main(["finish", "fix1"]) == 0
    assert main(["status"]) == 0
    assert "noted: 1" in capsys.readouterr().out
    assert not video.exists() and not (work / "fix1").exists()

    assert main(["build"]) == 0
    assert (kb / "notes" / "fix1-stub-tool.md").exists() and (kb / "thumbs" / "fix1.jpg").read_bytes() == b"jpg"
    assert main(["index"]) == 0
    assert main(["check"]) == 0
    assert main(["vocab"]) == 0
    assert "topics: repos" in capsys.readouterr().out
    assert main(["site"]) == 0
    assert (kb / "site" / "fix1.html").exists()
    assert main(["develop-prompt", "fix1"]) == 0
    assert main(["search", "stub"]) == 0
    assert "fix1" in capsys.readouterr().out
    assert main(["check"]) == 0
    capsys.readouterr()

    assert main(["extract"]) == 0
    assert "extracted 0" in capsys.readouterr().out

    assert main(["budget"]) == 0
    assert main(["budget", "spend"]) == 0
    assert main(["guard"]) == 2
    assert main(["config"]) == 0
    assert set(COMMANDS) == {"config", "guard", "budget", "extract", "finish", "build", "index", "search", "check", "status", "vocab", "develop-prompt", "site", "brief", "assemble", "fetch-export", "doctor", "app", "import", "fetch", "migrate"}


def test_extract_skips_a_downloaded_reel_with_no_video_and_one_with_nothing_to_read(isolated_config_root, tmp_path, capsys, monkeypatch):
    blank = Tools(extract_audio=lambda video, wav: False, transcribe=lambda audio, model: "", sample_frames=lambda video, out_dir, cap: [],
                  ocr=lambda image: "", thumbnail=fake_thumbnail)
    monkeypatch.setattr("reel_runbooks.cli.Tools", lambda: blank)
    work = tmp_path / "work"
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {work}\n")
    (work / "downloads").mkdir(parents=True)
    (work / "downloads" / "mute.mp4").write_bytes(b"v")
    with Store(load_config().db_path) as store:
        put_reel(store, "mute", Status.DOWNLOADED)
        put_reel(store, "gone", Status.DOWNLOADED)
    assert main(["extract"]) == 0
    captured = capsys.readouterr()
    assert "extracted 0, skipped 1" in captured.out and "no video for gone" in captured.err
    with Store(load_config().db_path) as store:
        assert (store.get_reel("mute").status, store.get_reel("gone").status) == (Status.SKIPPED, Status.DOWNLOADED)


def test_vocab_prints_allowed_and_existing_values(isolated_config_root, tmp_path, capsys):
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\n")
    from reel_runbooks.store import NoteRecord
    with Store(load_config().db_path) as store:
        put_reel(store, "v1")
        store.store_note(NoteRecord("v1", "T", "T", "s", "coding", "guide", "o", "r", topics=("agentic-sdlc",), tags=("golang",)))
    assert main(["vocab"]) == 0
    out = capsys.readouterr().out
    assert "areas: coding, design" in out and "types: guide, information" in out
    assert "topics: agentic-sdlc" in out and "tags: golang" in out
