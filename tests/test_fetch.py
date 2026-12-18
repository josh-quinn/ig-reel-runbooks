import json
from concurrent.futures import Future

from reel_notes.bundle import Bundle, Reel, write_bundle
from reel_notes.cli import main
from reel_notes.config import load_config
from reel_notes.fetch import Clock, Download, fetch_export, ytdlp_command
from reel_notes.ledger import Ledger, LedgerEntry, Status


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


def export_file(tmp_path, codes):
    items = [{"timestamp": 1765000000 + i, "label_values": [
        {"label": "URL", "value": f"https://www.instagram.com/reel/{c}/"},
        {"label": "Username", "value": "own"}, {"label": "Caption", "value": f"cap {c}"}]} for i, c in enumerate(codes)]
    path = tmp_path / "saved_posts.json"
    path.write_text(json.dumps(items))
    return path


def setup(isolated_config_root, tmp_path):
    config = isolated_config_root / "reel-notes" / "config.yaml"
    config.parent.mkdir(parents=True)
    config.write_text(f"kb_path: {tmp_path / 'kb'}\nwork_path: {tmp_path / 'work'}\n")
    return load_config()


def run(cfg, export, count, clock, downloader=None, extract=None, seconds=(2.0, 3.0), sleep=20, out=None, **kw):
    def default_download(url, dest):
        clock.t += seconds[0]
        dest.write_bytes(b"v")
        return Download(ok=True)

    def default_extract(reel, video):
        clock.t += seconds[1]
        bundle = Bundle(reel.shortcode, reel.url, reel.author, reel.caption, reel.saved_date, "talk", "")
        write_bundle(bundle, cfg.work_path / "bundles")
        return bundle

    lines = out if out is not None else []
    return fetch_export(cfg, export, count, sleep, downloader or default_download, extract or default_extract,
                        clock.clock(), SyncExecutor(), lambda line: lines.append(line), rand=lambda lo, hi: 1.0, **kw), lines


def test_selects_next_n_not_in_ledger_or_manifest(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    Ledger.load(cfg.kb_path).record(LedgerEntry("a", Status.NOTED))
    (cfg.work_path).mkdir(parents=True)
    (cfg.work_path / "manifest.json").write_text(json.dumps([{"shortcode": "b", "video": "x"}]))
    summary, lines = run(cfg, export_file(tmp_path, "abcde"), 2, FakeClock())
    assert [line for line in lines if line.startswith("fetched")] == ["fetched c", "fetched d"]
    assert summary.fetched == 2
    manifest = json.loads((cfg.work_path / "manifest.json").read_text())
    assert [e["shortcode"] for e in manifest] == ["b", "c", "d"]
    assert manifest[1]["video"] == str(cfg.work_path / "downloads" / "c.mp4")


def test_each_reel_costs_max_of_pause_and_download_plus_extract(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    clock = FakeClock()
    run(cfg, export_file(tmp_path, "ab"), 2, clock, seconds=(2.0, 3.0), sleep=20)
    # reel a: 2 download, 3 extract inside the pause, 15 sleep = 20; reel b: 5; no pause after the last
    assert clock.t == 25.0 and clock.sleeps == [15.0]
    slow = FakeClock()
    run(cfg, export_file(tmp_path, "cd"), 2, slow, seconds=(10.0, 30.0), sleep=20)
    assert slow.t == 80.0 and slow.sleeps == []  # 10 + 30 exceeds the 20s pause, so no sleep at all


def test_pause_is_randomized_between_seventh_and_thirteenth_of_s(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    seen = []
    clock = FakeClock()
    fetch_export(cfg, export_file(tmp_path, "ab"), 2, 20, lambda u, d: (d.write_bytes(b"v"), Download(ok=True))[1],
                 lambda r, v: None, clock.clock(), SyncExecutor(), lambda line: None,
                 rand=lambda lo, hi: seen.append((lo, hi)) or hi)
    assert seen == [(0.7, 1.3)] and clock.sleeps == [26.0]


def test_progress_lines_batches_of_five_and_summary(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    summary, lines = run(cfg, export_file(tmp_path, [f"r{i}" for i in range(7)]), 7, FakeClock())
    assert lines.count("extracted r0") == 1 and "fetched r6" in lines
    batches = [line for line in lines if line.startswith("batch ")]
    assert batches == [f"batch {cfg.work_path / 'briefs' / 'batch-1.md'}", f"batch {cfg.work_path / 'briefs' / 'batch-2.md'}"]
    assert lines.index(batches[0]) < lines.index("fetched r5")  # the first batch is written as soon as 5 are extracted
    assert (summary.avg_download, summary.avg_extract) == (2.0, 3.0)
    assert "avg download 2.0s" in lines[-1] and "avg extract 3.0s" in lines[-1]


def test_stops_on_rate_limit_and_resumes_without_repeating(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    export, clock = export_file(tmp_path, "abc"), FakeClock()

    def limited(url, dest):
        if "/b/" in url:
            return Download(ok=False, rate_limited=True, error="HTTP 429")
        dest.write_bytes(b"v")
        return Download(ok=True)

    summary, lines = run(cfg, export, 3, clock, downloader=limited)
    assert summary.rate_limited and summary.fetched == 1
    assert "fetched a" in lines and not any("fetched c" in line for line in lines)
    again, lines2 = run(cfg, export, 3, FakeClock())
    assert [line for line in lines2 if line.startswith("fetched")] == ["fetched b", "fetched c"]


def test_failed_download_is_reported_and_not_extracted(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    summary, lines = run(cfg, export_file(tmp_path, "a"), 1, FakeClock(),
                         downloader=lambda u, d: Download(ok=False, error="private"))
    assert any(line.startswith("failed a") for line in lines) and summary.fetched == 0


def test_reel_without_speech_or_text_is_skipped_in_the_ledger(isolated_config_root, tmp_path):
    cfg = setup(isolated_config_root, tmp_path)
    run(cfg, export_file(tmp_path, "a"), 1, FakeClock(), extract=lambda r, v: None)
    assert Ledger.load(cfg.kb_path).entries["a"].status is Status.SKIPPED


def test_ytdlp_command_uses_no_cookies_and_no_login():
    command = ytdlp_command("https://www.instagram.com/reel/a/", __import__("pathlib").Path("/w/a.mp4"))
    assert "--no-cookies-from-browser" in command and "--no-playlist" in command
    assert not {"--cookies", "--cookies-from-browser", "--username", "--password", "-u", "-p", "--netrc"} & set(command)


def test_command_wires_count_and_sleep(isolated_config_root, tmp_path, monkeypatch, capsys):
    setup(isolated_config_root, tmp_path)
    seen = {}

    def fake(cfg, export, count, sleep, *args, **kw):
        seen.update(export=export, count=count, sleep=sleep)
        from reel_notes.fetch import FetchSummary
        return FetchSummary()

    monkeypatch.setattr("reel_notes.cli.fetch_export", fake)
    assert main(["fetch-export", "x.json", "--count", "3"]) == 0
    assert seen == {"export": "x.json", "count": 3, "sleep": 20.0}
    assert main(["fetch-export", "x.json", "--count", "1", "--sleep", "5"]) == 0 and seen["sleep"] == 5.0


def test_url_goes_after_a_double_dash_so_it_can_never_be_read_as_an_option():
    command = ytdlp_command("-evil", __import__("pathlib").Path("/w/a.mp4"))
    assert command[-2:] == ["--", "-evil"]
