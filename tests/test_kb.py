from dataclasses import replace

from reel_notes.config import load_config
from reel_notes.index import build_index, kb_vocab
from reel_notes.kb import cleanup_media, scan_kb
from reel_notes.bundle import Bundle
from stubs import sample_note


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


def write_note(kb, shortcode, tool, tags, summary, **extra):
    bundle = Bundle(shortcode, f"https://instagram.com/reel/{shortcode}", "a", "", "2026-12-01", "", "")
    path = kb / "notes" / f"{shortcode}-{tool.lower()}.md"
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(sample_note(bundle, tool=tool, tags=tags, summary=summary, **extra))


def test_index_by_tool_and_by_topic_carry_category_fields(tmp_path):
    kb = tmp_path / "kb"
    write_note(kb, "a1", "Ripgrep", ["cli", "search"], "Fast grep.", topics=["repos", "performance"])
    write_note(kb, "b2", "Ripgrep", ["cli"], "Another take on rg.", area="learning", type="opinion", topics=["repos"])
    write_note(kb, "c3", "Zoxide", ["cli", "nav"], "Smarter cd.")
    build_index(kb)
    index = (kb / "INDEX.md").read_text()
    assert ("- [Ripgrep](notes/a1-ripgrep.md) - Fast grep. "
            "(area: coding; type: tool-demo; topics: repos, performance; tags: cli, search)") in index
    assert "(area: learning; type: opinion; topics: repos; tags: cli)" in index
    by_tool = (kb / "by-tool" / "ripgrep.md").read_text()
    assert "../notes/a1-ripgrep.md" in by_tool and "../notes/b2-ripgrep.md" in by_tool
    assert "area: learning; type: opinion" in by_tool and "tags: cli, search" in by_tool
    assert (kb / "by-tool" / "zoxide.md").exists()
    repos = (kb / "by-topic" / "repos.md").read_text()
    assert repos.startswith("# repos") and all(f"../notes/{n}" in repos for n in ("a1-ripgrep.md", "b2-ripgrep.md", "c3-zoxide.md"))
    assert "../notes/b2-ripgrep.md" not in (kb / "by-topic" / "performance.md").read_text()


def test_index_rebuild_drops_stale_by_tool_files(tmp_path):
    kb = tmp_path / "kb"
    write_note(kb, "a1", "Ripgrep", ["cli"], "Fast grep.")
    stale = kb / "by-tool" / "gone.md"
    stale.parent.mkdir(parents=True)
    stale.write_text("old")
    build_index(kb)
    assert not stale.exists()
    stale_topic = kb / "by-topic" / "gone.md"
    stale_topic.parent.mkdir(exist_ok=True)
    stale_topic.write_text("old")
    build_index(kb)
    assert not stale_topic.exists()


def test_scan_passes_a_clean_kb_and_fails_on_session_files(tmp_path):
    kb = tmp_path / "kb"
    write_note(kb, "a1", "Ripgrep", ["cli"], "Fast grep.")
    (kb / "transcripts").mkdir()
    (kb / "transcripts" / "a1.txt").write_text("x")
    build_index(kb)
    (kb / "processed.json").write_text("{}")
    (kb / "thumbs").mkdir()
    (kb / "thumbs" / "a1.jpg").write_bytes(b"jpg")
    assert scan_kb(kb) == []
    (kb / "thumbs" / "clip.mp4").write_bytes(b"v")
    (kb / "cookies.json").write_text("{}")
    (kb / "notes" / "clip.mp4").write_bytes(b"v")
    problems = scan_kb(kb)
    assert any("cookies.json" in p for p in problems) and any("notes/clip.mp4" in p for p in problems) and any("thumbs/clip.mp4" in p for p in problems)


def test_vocab_lists_existing_topics_and_tags_sorted_and_deduplicated(tmp_path):
    kb = tmp_path / "kb"
    write_note(kb, "a1", "Ripgrep", ["cli", "search"], "s", topics=["repos", "performance"])
    write_note(kb, "b2", "Zoxide", ["cli"], "s", topics=["repos"])
    assert kb_vocab(kb) == (["performance", "repos"], ["cli", "search"])
    assert kb_vocab(tmp_path / "empty") == ([], [])
