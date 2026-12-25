import argparse
import logging
import os
import subprocess
import sys
import time
from concurrent.futures import ThreadPoolExecutor
from datetime import datetime
from importlib.metadata import version
from pathlib import Path

from . import app
from .assemble import AssembleError, assemble_note
from .brief import write_batches, write_briefs
from .bundle import Reel
from .config import config_file, load_config
from .doctor import report, run_checks
from .extract import Tools, extract_batch, extract_reel
from .fetch import Clock, fetch_reels, import_export, ytdlp_download
from .guard import Budget, ConnectorNotPinned, check_connector
from .kb import note_path, scan_kb
from .migrate import migrate
from .notes import TEMPLATE
from .prompt import develop_prompt
from .search import SearchFilters, search
from .store import Status, Store, check_database
from .taxonomy import load_taxonomy
from .views import Section, build


def cmd_config(args) -> int:
    cfg = load_config()
    print(f"config {config_file()}\nkb {cfg.kb_path}\nwork {cfg.work_path}\nconnector {cfg.connector_path}\ntemplate {TEMPLATE}")
    return 0


def cmd_guard(args) -> int:
    try:
        check_connector(load_config().connector_path)
    except ConnectorNotPinned as err:
        print(f"refusing to sync: {err}", file=sys.stderr)
        return 2
    return 0


def cmd_budget(args) -> int:
    budget = Budget.load(load_config().work_path, time.time)
    if args.action == "spend" and not budget.try_spend():
        print("budget exhausted, stop and resume on a later run", file=sys.stderr)
        return 3
    hourly, daily = budget.remaining()
    print(f"requests left: {hourly} this hour, {daily} today")
    return 0


def cmd_extract(args) -> int:
    cfg = load_config()
    with Store(cfg.db_path) as store:
        reels = store.next_reels(-1, (Status.DOWNLOADED,))  # -1: no limit
        items = [(Reel(r.shortcode, r.url, r.author, r.caption, r.saved_date), cfg.work_path / "downloads" / f"{r.shortcode}.mp4")
                 for r in reels]
        for reel, _video in (i for i in items if not i[1].exists()):
            print(f"no video for {reel.shortcode}; fetch it again", file=sys.stderr)
        result = extract_batch([i for i in items if i[1].exists()], cfg, Tools(), store)
    for shortcode in result.extracted:
        print(f"extracted {shortcode}")
    print(f"extracted {len(result.extracted)}, skipped {len(result.skipped)}, avg {result.avg_seconds:.1f}s per reel")
    return 0


def cmd_brief(args) -> int:
    cfg = load_config()
    with Store(cfg.db_path) as store:
        try:
            briefs = write_briefs(cfg, store, args.shortcode)
        except KeyError as err:
            print(f"no extraction for {err.args[0]}; run extract first", file=sys.stderr)
            return 1
    for path in write_batches(cfg, briefs):
        print(f"batch {path}")
    return 0


def cmd_assemble(args) -> int:
    cfg = load_config()
    try:
        with Store(cfg.db_path) as store:
            print(f"noted {assemble_note(cfg, store, args.shortcode, Path(args.body_file)).shortcode}")
    except AssembleError as err:
        problems = err.problems
    except FileNotFoundError as err:
        problems = [f"cannot read {err.filename}"]
    else:
        return 0
    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    return 1


def cmd_app(args) -> int:
    program = app.find()
    if program is None:
        print(f"the app is not installed; {app.INSTALL_HINT}", file=sys.stderr)
        return 1
    os.execv(program, [program, "serve"])  # Ctrl+C and the exit code are the app's own


def cmd_import(args) -> int:
    export = Path(args.export)
    saved = export / "saved_posts.json" if export.is_dir() else export
    with Store(load_config().db_path) as store:
        print(f"imported {import_export(store, saved)}", flush=True)
    if args.reels_only:
        return 0
    program = app.find()
    if program is None:
        print(f"the posts were not imported into the app: it is not installed; {app.INSTALL_HINT}")
    elif saved.name != "saved_posts.json":
        print("the posts were not imported into the app: it reads an export folder with saved_posts.json")
    else:
        return subprocess.run([program, "import", str(saved.parent)]).returncode
    return 0


def _fetch(cfg, store, args) -> int:
    tools = Tools()
    summary = fetch_reels(cfg, store, args.count, args.sleep, ytdlp_download,
                          lambda reel, video: extract_reel(reel, video, cfg, tools), Clock(), ThreadPoolExecutor(max_workers=1),
                          retry_unavailable=getattr(args, "retry_unavailable", False), shortcodes=getattr(args, "shortcode", ()))
    return 3 if summary.rate_limited else 0


def cmd_fetch(args) -> int:
    if bool(args.shortcode) == (args.count is not None):
        print("give either --count N or the shortcodes to fetch", file=sys.stderr)
        return 2
    cfg = load_config()
    with Store(cfg.db_path) as store:
        unknown = [code for code in args.shortcode if store.get_reel(code) is None]
        if unknown:
            print(f"not in the database: {', '.join(unknown)}; import them first", file=sys.stderr)
            return 1
        return _fetch(cfg, store, args)


def cmd_fetch_export(args) -> int:
    cfg = load_config()
    with Store(cfg.db_path) as store:
        print(f"imported {import_export(store, args.export)}")
        return _fetch(cfg, store, args)


def cmd_finish(args) -> int:
    print("finish is deprecated: `assemble` now validates the note and records the reel as noted", file=sys.stderr)
    return 0


def _build(sections: tuple[Section, ...]):
    cfg = load_config()
    with Store(cfg.db_path) as store:
        return cfg, build(cfg, store, sections)


def cmd_build(args) -> int:
    _, result = _build(tuple(Section))
    print(f"built {result.notes} notes: {result.written} files written, {result.unchanged} unchanged, {result.removed} removed")
    return 0


def cmd_index(args) -> int:
    _build((Section.INDEX,))
    return 0


def cmd_search(args) -> int:
    cfg = load_config()
    filters = SearchFilters(args.area, args.topic, args.type, args.tag, args.creator, args.date_from, args.date_to)
    with Store(cfg.db_path) as store:
        hits = search(store, args.words, filters)
    for hit in hits:
        print(f"{hit.shortcode}  {hit.title}\n  {hit.snippet}\n  {note_path(cfg.kb_path, hit.shortcode, hit.tool)}")
    if not hits:
        print("no matches")
    return 0


def cmd_check(args) -> int:
    cfg = load_config()
    problems = scan_kb(cfg.kb_path) + check_database(cfg.db_path)
    print("\n".join(problems) or "KB is clean")
    return 1 if problems else 0


def cmd_vocab(args) -> int:
    taxonomy = load_taxonomy()
    with Store(load_config().db_path) as store:
        topics, tags = store.vocab()
    print(f"areas: {', '.join(taxonomy.areas)}\ntypes: {', '.join(taxonomy.types)}")
    print(f"topics: {', '.join(topics)}\ntags: {', '.join(tags)}")
    return 0


def cmd_develop_prompt(args) -> int:
    cfg = load_config()
    with Store(cfg.db_path) as store:
        view = store.get_view(args.shortcode)
    if view is None:
        print(f"no note for {args.shortcode}", file=sys.stderr)
        return 1
    print(develop_prompt(cfg, view))
    return 0


def cmd_doctor(args) -> int:
    lines, ok = report(run_checks())
    print("\n".join(lines))
    print("ready" if ok else "fix the MISSING items above, then run `reel-runbooks doctor` again")
    return 0 if ok else 1


def cmd_site(args) -> int:
    cfg, result = _build((Section.SITE,))
    print(f"site {cfg.kb_path / 'site' / 'index.html'} ({result.notes} notes)")
    return 0


def cmd_migrate(args) -> int:
    report = migrate(load_config(), datetime.now())
    if report.backup:
        print(f"backup {report.backup}")
    print(f"added {sum(report.added.values())}")
    print(*(f"added {n} {status}" for status, n in report.added.items() if n), sep="\n")
    print(*(f"{status}: {n}" for status, n in report.counts.items()), sep="\n")
    print(f"warnings: {len(report.warnings)}")
    print(*(f"  {w}" for w in report.warnings), sep="\n")
    print(f"differences: {len(report.differences)}")
    print(*(f"  {d}" for d in report.differences), sep="\n")
    return 0
def cmd_status(args) -> int:
    with Store(load_config().db_path) as store:
        print("\n".join(f"{status}: {n}" for status, n in store.status_counts().items()))
    return 0


COMMANDS = {
    "config": (cmd_config, "show where config and data live", []),
    "guard": (cmd_guard, "exit 2 unless the connector is at the audited commit with mcp>=1.30.0,<2", []),
    "budget": (cmd_budget, "show remaining Instagram requests; 'spend' takes one or exits 3", ["action"]),
    "extract": (cmd_extract, "transcribe and OCR the downloaded reels, store the text in the database", []),
    "brief": (cmd_brief, "write small writer brief files and batch files for extracted reels", ["shortcode..."]),
    "assemble": (cmd_assemble, "validate a writer's body file, store the note and mark the reel noted", ["shortcode", "body_file"]),
    "app": (cmd_app, "start the app and print its address", []),
    "import": (cmd_import, "import an Instagram export: its reels, and its posts and collections into the app (no network)", ["export"]),
    "fetch": (cmd_fetch, "download the N newest saved reels, or the named ones, from the database (no login), extract, brief",
              ["shortcode*"]),
    "fetch-export": (cmd_fetch_export, "import an Instagram export, then fetch the next N saved reels", ["export"]),
    "finish": (cmd_finish, "deprecated: assemble now records the reel as noted", ["shortcode"]),
    "build": (cmd_build, "write notes, transcripts, thumbnails, index pages and the site from the database; only changed files", []),
    "index": (cmd_index, "rebuild INDEX.md, by-tool/ and by-topic/ from the database", []),
    "search": (cmd_search, "ranked full-text search of the notes, with optional filters", ["words..."]),
    "check": (cmd_check, "fail if the database is damaged or the KB holds anything but notes, transcripts, index files and logs", []),
    "vocab": (cmd_vocab, "list allowed areas and types and the topics and tags already in the KB", []),
    "develop-prompt": (cmd_develop_prompt, "print the prompt that turns a note into a fuller runbook", ["shortcode"]),
    "doctor": (cmd_doctor, "check that the required tools are installed", []),
    "site": (cmd_site, "write the static browsable site to <kb>/site", []),
    "migrate": (cmd_migrate, "one-time import of the old files (ledger, manifest, bundles, notes) into the database", []),
    "status": (cmd_status, "count reels in each status, from the database", []),
}


FETCH_OPTIONS = [("--count", {"type": int, "required": True}), ("--sleep", {"type": float, "default": 20.0})]
SEARCH_OPTIONS = [(f"--{name}", {}) for name in ("area", "topic", "type", "tag", "creator")] + [
    ("--from", {"dest": "date_from"}), ("--to", {"dest": "date_to"})]
OPTIONS = {"search": SEARCH_OPTIONS, "import": [("--reels-only", {"action": "store_true"})], "fetch-export": FETCH_OPTIONS,
           "fetch": [("--count", {"type": int}), FETCH_OPTIONS[1], ("--retry-unavailable", {"action": "store_true"})]}


def main(argv: list[str] | None = None) -> int:
    logging.basicConfig(level=logging.INFO, format="%(message)s", stream=sys.stderr)
    parser = argparse.ArgumentParser(prog="reel-runbooks")
    parser.add_argument("--version", action="version", version=f"%(prog)s {version('ig-reel-runbooks')}")
    sub = parser.add_subparsers(dest="command", required=True)
    for name, (run, help_text, positionals) in COMMANDS.items():
        command = sub.add_parser(name, help=help_text)
        for arg in positionals:
            many = "+" if arg.endswith("...") else "*" if arg.endswith("*") else None
            command.add_argument(arg.rstrip(".*"), nargs="?" if arg == "action" else many)
        for flag, kwargs in OPTIONS.get(name, []):
            command.add_argument(flag, **kwargs)
        command.set_defaults(run=run)
    args = parser.parse_args(argv)
    return args.run(args)
