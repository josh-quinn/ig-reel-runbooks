from dataclasses import replace

from reel_runbooks.config import load_config
from reel_runbooks.kb import cleanup_media, scan_kb


def cfg_in(tmp_path, **changes):
    return replace(load_config(), kb_path=tmp_path / "kb", work_path=tmp_path / "work", **changes)


def media_for(cfg, shortcode="s1"):
    scratch = cfg.work_path / shortcode
    (scratch / "frames").mkdir(parents=True)
    (scratch / "audio.wav").write_bytes(b"a")
    (scratch / "frames" / "frame001.png").write_bytes(b"f")
    video = cfg.work_path / "downloads" / f"{shortcode}.mp4"
    video.parent.mkdir(parents=True)
    video.write_bytes(b"v")
    transcript = cfg.kb_path / "transcripts" / f"{shortcode}.txt"
    transcript.parent.mkdir(parents=True)
    transcript.write_text("words")
    return video, transcript


def test_cleanup_deletes_media_and_keeps_transcript(tmp_path):
    cfg = cfg_in(tmp_path)
    video, transcript = media_for(cfg)
    cleanup_media(cfg, "s1")
    assert not video.exists() and not (cfg.work_path / "s1").exists()
    assert transcript.read_text() == "words"


def test_cleanup_keeps_the_thumbnail(tmp_path):
    cfg = cfg_in(tmp_path)
    media_for(cfg)
    thumb = cfg.kb_path / "thumbs" / "s1.jpg"
    thumb.parent.mkdir(parents=True)
    thumb.write_bytes(b"jpg")
    cleanup_media(cfg, "s1")
    assert thumb.read_bytes() == b"jpg"


def test_cleanup_honours_keep_media(tmp_path):
    cfg = cfg_in(tmp_path, keep_media=True)
    video, _ = media_for(cfg)
    cleanup_media(cfg, "s1")
    assert video.exists() and (cfg.work_path / "s1" / "audio.wav").exists()


def test_scan_passes_a_clean_kb_and_fails_on_session_files(tmp_path):
    kb = tmp_path / "kb"
    for rel in ("notes/a1-ripgrep.md", "transcripts/a1.txt", "INDEX.md", "by-tool/ripgrep.md", "by-topic/repos.md"):
        (kb / rel).parent.mkdir(parents=True, exist_ok=True)
        (kb / rel).write_text("x")
    for name in ("reel-runbooks.db", "reel-runbooks.db-wal", "reel-runbooks.db-shm"):
        (kb / name).write_bytes(b"")
    (kb / "thumbs").mkdir()
    (kb / "thumbs" / "a1.jpg").write_bytes(b"jpg")
    assert scan_kb(kb) == []
    (kb / "thumbs" / "clip.mp4").write_bytes(b"v")
    (kb / "cookies.json").write_text("{}")
    (kb / "notes" / "clip.mp4").write_bytes(b"v")
    problems = scan_kb(kb)
    assert any("cookies.json" in p for p in problems) and any("notes/clip.mp4" in p for p in problems) and any("thumbs/clip.mp4" in p for p in problems)


def test_scan_reports_a_site_left_by_an_older_version_once(tmp_path):
    for rel in ("site/index.html", "site/a1.html", "site/site.css", "site/note.js", "site/clip.mp4"):
        (tmp_path / rel).parent.mkdir(exist_ok=True)
        (tmp_path / rel).write_text("x")
    assert scan_kb(tmp_path) == ["unexpected file in KB: site/clip.mp4",
                                 "site/ was made by an older version and can be deleted"]
