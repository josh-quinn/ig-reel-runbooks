import json
import subprocess
from concurrent.futures import Future
from pathlib import Path

from reel_runbooks.cli import main
from reel_runbooks.config import load_config
from reel_runbooks.fetch import Clock, Download, fetch_reels, import_export, ytdlp_command, ytdlp_download
from reel_runbooks.store import Extraction, Status, Store


class FakeClock:
    def __init__(self):
        self.t = 0.0
        self.sleeps = []

    def clock(self) -> Clock:
        return Clock(monotonic=lambda: self.t, sleep=self.sleep)

    def sleep(self, seconds):
        self.sleeps.append(seconds)
        self.t += seconds


class SyncExecutor:
    """Runs submitted work immediately, so the fake clock stays deterministic."""

    def submit(self, fn, *args):
        future = Future()
        future.set_result(fn(*args))
        return future

    def shutdown(self, wait=True):
        pass


def export_file(tmp_path, codes, name="saved_posts.json", newest=1765000000):
    """The first code is the newest save. A code starting with "post-" is not a reel."""
    items = [{"timestamp": newest - i, "label_values": [
        {"label": "URL", "value": f"https://www.instagram.com/{'p' if c.startswith('post-') else 'reel'}/{c}/"},
        {"label": "Username", "value": "own"}, {"label": "Caption", "value": f"cap {c}"}]} for i, c in enumerate(codes)]
    path = tmp_path / name
    path.write_text(json.dumps(items))
    return path


def setup(isolated_config_root, tmp_path):
    config = isolated_config_root / "reel-runbooks" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    return load_config()


def seeded(cfg, tmp_path, codes):
    store = Store(cfg.db_path)
    import_export(store, export_file(tmp_path, codes))
    return store


def run(cfg, store, count, clock, downloader=None, extract=None, seconds=(2.0, 3.0), sleep=20, out=None, **kw):
    def default_download(url, dest):
        clock.t += seconds[0]
        dest.write_bytes(b"v")
        return Download(ok=True)

    def default_extract(reel, video):
        clock.t += seconds[1]
        return Extraction(reel.shortcode, "talk", "", b"jpg")

    lines = out if out is not None else []
    return fetch_reels(cfg, store, count, sleep, downloader or default_download, extract or default_extract,
                       clock.clock(), SyncExecutor(), lambda line: lines.append(line), rand=lambda lo, hi: 1.0, **kw), lines


def statuses(store, codes):
    return {c: store.get_reel(c).status for c in codes}


def test_import_records_reels_as_saved_and_ignores_other_posts(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with Store(cfg.db_path) as store:
        export = export_file(tmp_path, ["a", "post-x", "b"])
        assert import_export(store, export) == 2
        a = store.get_reel("a")
        assert (a.status, a.url, a.author, a.caption, a.source_export) == (
            Status.SAVED, "https://www.instagram.com/reel/a/", "own", "cap a", "saved_posts.json")
        assert a.saved_date and store.get_reel("post-x") is None
        assert store.status_counts()[Status.SAVED] == 2


def test_import_is_repeatable_and_a_newer_export_adds_only_new_reels(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with Store(cfg.db_path) as store:
        first = export_file(tmp_path, ["a", "b"], "one.json")
        assert import_export(store, first) == 2
        store.move("a", Status.DOWNLOADED)
        assert import_export(store, first) == 0
        assert store.get_reel("a").status is Status.DOWNLOADED
        newer = export_file(tmp_path, ["n1", "n2", "a", "b"], "two.json", newest=1766000000)
        assert import_export(store, newer) == 2
        assert store.get_reel("n1").source_export == "two.json" and store.get_reel("a").source_export == "one.json"


def test_fetch_takes_the_newest_saved_reels_from_the_database_alone(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "abcde") as store:
        store.move("a", Status.DOWNLOADED)
        (tmp_path / "saved_posts.json").unlink()  # fetch must not need the export
        summary, lines = run(cfg, store, 2, FakeClock())
        assert [line for line in lines if line.startswith("fetched")] == ["fetched b", "fetched c"]
        assert summary.fetched == 2
        assert statuses(store, "abcde") == {"a": Status.DOWNLOADED, "b": Status.EXTRACTED, "c": Status.EXTRACTED,
                                            "d": Status.SAVED, "e": Status.SAVED}
        assert store.get_extraction("b").transcript == "talk" and not (cfg.work_path / "bundles").exists()


def test_each_reel_costs_max_of_pause_and_download_plus_extract(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    clock, slow = FakeClock(), FakeClock()
    with seeded(cfg, tmp_path, "abcd") as store:
        run(cfg, store, 2, clock, seconds=(2.0, 3.0), sleep=20)
        # reel a: 2 download, 3 extract inside the pause, 15 sleep = 20; reel b: 5; no pause after the last
        assert clock.t == 25.0 and clock.sleeps == [15.0]
        run(cfg, store, 2, slow, seconds=(10.0, 30.0), sleep=20)
        assert slow.t == 80.0 and slow.sleeps == []  # 10 + 30 exceeds the 20s pause, so no sleep at all


def test_pause_is_randomized_between_seventh_and_thirteenth_of_s(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    seen = []
    clock = FakeClock()
    with seeded(cfg, tmp_path, "ab") as store:
        fetch_reels(cfg, store, 2, 20, lambda u, d: (d.write_bytes(b"v"), Download(ok=True))[1],
                    lambda r, v: None, clock.clock(), SyncExecutor(), lambda line: None,
                    rand=lambda lo, hi: seen.append((lo, hi)) or hi)
    assert seen == [(0.7, 1.3)] and clock.sleeps == [26.0]


def test_progress_lines_batches_of_five_and_summary(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, [f"r{i}" for i in range(7)]) as store:
        summary, lines = run(cfg, store, 7, FakeClock())
    assert lines.count("extracted r0") == 1 and "fetched r6" in lines
    batches = [line for line in lines if line.startswith("batch ")]
    assert batches == [f"batch {cfg.work_path / 'briefs' / 'batch-1.md'}", f"batch {cfg.work_path / 'briefs' / 'batch-2.md'}"]
    assert lines.index(batches[0]) < lines.index("fetched r5")  # the first batch is written as soon as 5 are extracted
    assert (summary.avg_download, summary.avg_extract) == (2.0, 3.0)
    assert "avg download 2.0s" in lines[-1] and "avg extract 3.0s" in lines[-1]


def test_stops_on_rate_limit_and_resumes_without_repeating(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)

    def limited(url, dest):
        if "/b/" in url:
            return Download(ok=False, rate_limited=True, error="HTTP 429")
        dest.write_bytes(b"v")
        return Download(ok=True)

    with seeded(cfg, tmp_path, "abc") as store:
        summary, lines = run(cfg, store, 3, FakeClock(), downloader=limited)
        assert summary.rate_limited and summary.fetched == 1
        assert "fetched a" in lines and not any("fetched c" in line for line in lines)
        assert statuses(store, "abc") == {"a": Status.EXTRACTED, "b": Status.SAVED, "c": Status.SAVED}
        again, lines2 = run(cfg, store, 3, FakeClock())
        assert [line for line in lines2 if line.startswith("fetched")] == ["fetched b", "fetched c"]


def test_failed_download_is_reported_and_not_extracted(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "a") as store:
        summary, lines = run(cfg, store, 1, FakeClock(), downloader=lambda u, d: Download(ok=False, error="network down"))
        assert any(line.startswith("failed a") for line in lines) and summary.fetched == 0
        assert store.get_reel("a").status is Status.SAVED  # a network error changes nothing


def test_restricted_reel_becomes_unavailable_and_later_runs_skip_it(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    restricted = lambda u, d: Download(ok=False, unavailable=True, error="not available to everyone")  # noqa: E731
    with seeded(cfg, tmp_path, "ab") as store:
        summary, _ = run(cfg, store, 1, FakeClock(), downloader=restricted)
        assert summary.failed == 1 and store.get_reel("a").status is Status.UNAVAILABLE
        _, lines = run(cfg, store, 1, FakeClock())
        assert lines[0] == "fetched b" and store.get_reel("a").status is Status.UNAVAILABLE


def test_rate_limit_does_not_mark_a_reel_unavailable(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "a") as store:
        run(cfg, store, 1, FakeClock(), downloader=lambda u, d: Download(ok=False, rate_limited=True, error="429"))
        assert store.get_reel("a").status is Status.SAVED


def test_retry_unavailable_includes_those_reels_and_downloads_them(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "ab") as store:
        store.move("a", Status.UNAVAILABLE)
        _, lines = run(cfg, store, 2, FakeClock(), retry_unavailable=True)
        assert [line for line in lines if line.startswith("fetched")] == ["fetched a", "fetched b"]
        assert statuses(store, "ab") == {"a": Status.EXTRACTED, "b": Status.EXTRACTED}


def test_retry_that_fails_again_leaves_the_reel_unavailable(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "a") as store:
        store.move("a", Status.UNAVAILABLE)
        run(cfg, store, 1, FakeClock(), retry_unavailable=True, downloader=lambda u, d: Download(ok=False, rate_limited=True))
        assert store.get_reel("a").status is Status.UNAVAILABLE


def test_ytdlp_failure_text_is_classified(monkeypatch, tmp_path):
    def fake(stderr):
        return lambda *a, **k: subprocess.CompletedProcess(a, 1, "", stderr)

    cases = {
        "ERROR: [Instagram] x: This content isn't available to everyone. Log in": (True, False),
        "ERROR: HTTP Error 429: Too Many Requests": (False, True),
        "ERROR: Unable to download webpage: network is unreachable": (False, False),
    }
    for stderr, (unavailable, limited) in cases.items():
        monkeypatch.setattr(subprocess, "run", fake(stderr))
        result = ytdlp_download("https://www.instagram.com/reel/a/", tmp_path / "a.mp4")
        assert (result.ok, result.unavailable, result.rate_limited) == (False, unavailable, limited), stderr


def test_reel_without_speech_or_text_is_skipped(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "a") as store:
        run(cfg, store, 1, FakeClock(), extract=lambda r, v: None)
        assert store.get_reel("a").status is Status.SKIPPED


def test_ytdlp_command_uses_no_cookies_and_no_login():
    command = ytdlp_command("https://www.instagram.com/reel/a/", Path("/w/a.mp4"))
    assert "--no-cookies-from-browser" in command and "--no-playlist" in command
    assert not {"--cookies", "--cookies-from-browser", "--username", "--password", "-u", "-p", "--netrc"} & set(command)


def test_url_goes_after_a_double_dash_so_it_can_never_be_read_as_an_option():
    command = ytdlp_command("-evil", Path("/w/a.mp4"))
    assert command[-2:] == ["--", "-evil"]


def test_import_command_records_reels_without_downloading(isolated_config_root, tmp_path, monkeypatch, capsys):
    cfg = setup(isolated_config_root, tmp_path)
    monkeypatch.setattr("reel_runbooks.cli.ytdlp_download", lambda *a: (_ for _ in ()).throw(AssertionError("network")))
    export = export_file(tmp_path, ["a", "b", "post-x"])
    assert main(["import", str(export)]) == 0
    assert "imported 2" in capsys.readouterr().out
    assert main(["import", str(export)]) == 0
    assert "imported 0" in capsys.readouterr().out
    with Store(cfg.db_path) as store:
        assert store.status_counts()[Status.SAVED] == 2


def test_fetch_command_wires_count_sleep_and_retry(isolated_config_root, tmp_path, monkeypatch):
    setup(isolated_config_root, tmp_path)
    seen = {}

    def fake(cfg, store, count, sleep, *args, **kw):
        seen.update(count=count, sleep=sleep, retry=kw.get("retry_unavailable"))
        from reel_runbooks.fetch import FetchSummary
        return FetchSummary()

    monkeypatch.setattr("reel_runbooks.cli.fetch_reels", fake)
    assert main(["fetch", "--count", "3"]) == 0
    assert seen == {"count": 3, "sleep": 20.0, "retry": False}
    assert main(["fetch", "--count", "1", "--sleep", "5", "--retry-unavailable"]) == 0
    assert seen == {"count": 1, "sleep": 5.0, "retry": True}


def test_fetch_export_command_imports_then_fetches(isolated_config_root, tmp_path, monkeypatch):
    setup(isolated_config_root, tmp_path)
    seen = {}

    def fake(cfg, store, count, sleep, *args, **kw):
        seen.update(count=count, sleep=sleep, saved=[r.shortcode for r in store.next_reels(10)])
        from reel_runbooks.fetch import FetchSummary
        return FetchSummary()

    monkeypatch.setattr("reel_runbooks.cli.fetch_reels", fake)
    export = export_file(tmp_path, ["a", "b"])
    assert main(["fetch-export", str(export), "--count", "3"]) == 0
    assert seen == {"count": 3, "sleep": 20.0, "saved": ["a", "b"]}
    assert main(["fetch-export", str(export), "--count", "1", "--sleep", "5"]) == 0 and seen["sleep"] == 5.0


def test_status_prints_a_count_for_every_status_from_the_database(isolated_config_root, tmp_path, capsys):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, "abc") as store:
        store.move("a", Status.DOWNLOADED)
        store.move("b", Status.UNAVAILABLE)
    assert main(["status"]) == 0
    assert capsys.readouterr().out.splitlines() == [
        "saved: 1", "downloaded: 1", "extracted: 0", "noted: 0", "skipped: 0", "unavailable: 1"]


def test_import_repairs_the_broken_accents_of_a_real_export(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    export = export_file(tmp_path, ["a", "b"])
    items = json.loads(export.read_text())
    # Instagram writes each byte of the UTF-8 text as a character of its own.
    items[0]["label_values"][2]["value"] = "café 🍜 it’s".encode().decode("latin-1")
    items[1]["label_values"][2]["value"] = "café, already right"
    export.write_text(json.dumps(items))
    with Store(cfg.db_path) as store:
        import_export(store, export)
        assert store.get_reel("a").caption == "café 🍜 it’s"
        assert store.get_reel("b").caption == "café, already right"


def test_fetch_takes_only_the_named_reels(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, ["a", "b", "c"]) as store:
        _, lines = run(cfg, store, 0, FakeClock(), shortcodes=["c", "a"])
        assert [line for line in lines if line.startswith("fetched")] == ["fetched c", "fetched a"]
        assert statuses(store, "abc") == {"a": Status.EXTRACTED, "b": Status.SAVED, "c": Status.EXTRACTED}


def test_a_named_reel_goes_on_from_where_it_stopped(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    with seeded(cfg, tmp_path, ["have-video", "lost-video", "have-text", "hidden", "nothing"]) as store:
        for code in ("have-video", "lost-video", "have-text"):
            store.move(code, Status.DOWNLOADED)
        store.store_extraction(Extraction("have-text", "talk", "", b"jpg"))
        store.move("hidden", Status.UNAVAILABLE)
        store.move("nothing", Status.SKIPPED)
        video = cfg.work_path / "downloads" / "have-video.mp4"
        video.parent.mkdir(parents=True)
        video.write_bytes(b"v")
        asked = []

        def download(url, dest):
            asked.append(dest.stem)
            dest.write_bytes(b"v")
            return Download(ok=True)

        codes = ["have-video", "lost-video", "have-text", "hidden", "nothing"]
        _, lines = run(cfg, store, 0, FakeClock(), download, shortcodes=codes)
        assert asked == ["lost-video", "hidden"]
        assert set(statuses(store, codes[:4]).values()) == {Status.EXTRACTED}
        assert "left nothing: skipped" in lines
        batch = Path(next(line for line in lines if line.startswith("batch ")).removeprefix("batch ")).read_text()
        assert all(f"- {code}: read" in batch for code in codes[:4])


def test_fetch_command_refuses_an_unknown_reel_and_needs_a_choice(isolated_config_root, tmp_path, capsys, monkeypatch):
    cfg = setup(isolated_config_root, tmp_path)
    monkeypatch.setattr("reel_runbooks.cli.ytdlp_download", lambda url, dest: Download(ok=False, error="asked for " + url))
    with seeded(cfg, tmp_path, ["-dash"]):
        pass
    assert main(["fetch", "--", "nope"]) == 1
    assert "nope" in capsys.readouterr().err
    assert main(["fetch"]) == 2
    assert main(["fetch", "--count", "1", "--", "-dash"]) == 2
    capsys.readouterr()
    assert main(["fetch", "--", "-dash"]) == 0
    assert "failed -dash asked for https://www.instagram.com/reel/-dash/" in capsys.readouterr().out
