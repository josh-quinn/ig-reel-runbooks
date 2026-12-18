import argparse
import json
import logging
import sys
import time
from pathlib import Path

from concurrent.futures import ThreadPoolExecutor

from .assemble import AssembleError, assemble_note
from .brief import write_batches, write_briefs
from .bundle import Reel
from .config import config_file, load_config
from .extract import Tools, extract_batch, extract_reel
from .fetch import Clock, fetch_export, ytdlp_download
from .guard import Budget, ConnectorNotPinned, check_connector
from .index import build_index, kb_vocab
from .kb import scan_kb
from .notes import TEMPLATE
from .ledger import Ledger, Status
from .taxonomy import load_taxonomy
from .prompt import develop_prompt
from .site import build_site
from .doctor import report, run_checks
from .pipeline import finish_reel, pending_items, skip_reel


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
    ledger = Ledger.load(cfg.kb_path)
    entries = json.loads(Path(args.manifest).read_text())
    items = [(Reel(**{k: v for k, v in e.items() if k != "video"}), Path(e["video"])) for e in entries]

    def on_reel(reel, bundle):
        if bundle is None:
            skip_reel(cfg, ledger, reel.shortcode)
        else:
            print(f"bundle {cfg.work_path / 'bundles' / f'{reel.shortcode}.json'}")

    result = extract_batch(pending_items(items, ledger), cfg, Tools(), on_reel=on_reel)
    print(f"extracted {len(result.bundles)}, skipped {len(result.skipped)}, avg {result.avg_seconds:.1f}s per reel")
    return 0


def cmd_brief(args) -> int:
    cfg = load_config()
    try:
        briefs = write_briefs(cfg, args.shortcode)
    except FileNotFoundError as err:
        print(f"no bundle: {err.filename}; run extract first", file=sys.stderr)
        return 1
    for path in write_batches(cfg, briefs):
        print(f"batch {path}")
    return 0


def cmd_assemble(args) -> int:
    try:
        print(f"note {assemble_note(load_config(), args.shortcode, Path(args.body_file))}")
    except AssembleError as err:
        problems = err.problems
    except FileNotFoundError as err:
        problems = [f"cannot read {err.filename}"]
    else:
        return 0
    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    return 1
    return 0


def cmd_fetch_export(args) -> int:
    cfg = load_config()
    tools = Tools()
    summary = fetch_export(cfg, args.export, args.count, args.sleep, ytdlp_download,
                           lambda reel, video: extract_reel(reel, video, cfg, tools), Clock(), ThreadPoolExecutor(max_workers=1))
    return 3 if summary.rate_limited else 0


def cmd_finish(args) -> int:
    cfg = load_config()
    finish_reel(cfg, Ledger.load(cfg.kb_path), args.shortcode)
    return 0


def cmd_index(args) -> int:
    build_index(load_config().kb_path)
    return 0


def cmd_check(args) -> int:
    problems = scan_kb(load_config().kb_path)
    print("\n".join(problems) or "KB is clean")
    return 1 if problems else 0


def cmd_vocab(args) -> int:
    taxonomy = load_taxonomy()
    topics, tags = kb_vocab(load_config().kb_path)
    print(f"areas: {', '.join(taxonomy.areas)}\ntypes: {', '.join(taxonomy.types)}")
    print(f"topics: {', '.join(topics)}\ntags: {', '.join(tags)}")
    return 0


def cmd_develop_prompt(args) -> int:
    try:
        print(develop_prompt(load_config(), args.shortcode))
    except FileNotFoundError as err:
        print(err, file=sys.stderr)
        return 1
    return 0


def cmd_doctor(args) -> int:
    lines, ok = report(run_checks())
    print("\n".join(lines))
    print("ready" if ok else "fix the MISSING items above, then run `reel-notes doctor` again")
    return 0 if ok else 1


def cmd_site(args) -> int:
    cfg = load_config()
    print(f"site {cfg.kb_path / 'site' / 'index.html'} ({build_site(cfg)} notes)")
    return 0


def _bundles(cfg) -> list[Path]:
    return sorted((cfg.work_path / "bundles").glob("*.json"))


def cmd_status(args) -> int:
    cfg = load_config()
    entries = Ledger.load(cfg.kb_path).entries
    noted = sum(e.status is Status.NOTED for e in entries.values())
    awaiting = sum(p.stem not in entries for p in _bundles(cfg))
    print(f"noted: {noted}\nskipped: {len(entries) - noted}\nawaiting notes: {awaiting}")
    return 0


def cmd_regen(args) -> int:
    cfg = load_config()
    entries = Ledger.load(cfg.kb_path).entries
    for path in _bundles(cfg):
        if path.stem in entries and entries[path.stem].status is Status.NOTED:
            print(f"bundle {path}")
    return 0


COMMANDS = {
    "config": (cmd_config, "show where config and data live", []),
    "guard": (cmd_guard, "exit 2 unless the connector is at the audited commit with mcp>=1.30.0,<2", []),
    "budget": (cmd_budget, "show remaining Instagram requests; 'spend' takes one or exits 3", ["action"]),
    "extract": (cmd_extract, "transcribe and OCR the unprocessed reels in a manifest", ["manifest"]),
    "brief": (cmd_brief, "write small writer brief files and batch files for reels with bundles", ["shortcode..."]),
    "assemble": (cmd_assemble, "build a note from a writer's body file plus fields derived from the bundle", ["shortcode", "body_file"]),
    "fetch-export": (cmd_fetch_export, "download the next N saved reels from an Instagram export (no login), extract, brief", ["export"]),
    "finish": (cmd_finish, "validate a written note, delete media, record the reel as noted", ["shortcode"]),
    "index": (cmd_index, "rebuild INDEX.md and by-tool/", []),
    "check": (cmd_check, "fail if the KB holds anything but notes, transcripts, index files and logs", []),
    "vocab": (cmd_vocab, "list allowed areas and types and the topics and tags already in the KB", []),
    "develop-prompt": (cmd_develop_prompt, "print the prompt that turns a note into a fuller runbook", ["shortcode"]),
    "doctor": (cmd_doctor, "check that the required tools are installed", []),
    "site": (cmd_site, "write the static browsable site to <kb>/site", []),
    "status": (cmd_status, "count noted, skipped and awaiting reels", []),
    "regen": (cmd_regen, "list bundles of noted reels so notes can be rewritten from cache", []),
}


OPTIONS = {"fetch-export": [("--count", {"type": int, "required": True}), ("--sleep", {"type": float, "default": 20.0})]}


def main(argv: list[str] | None = None) -> int:
    logging.basicConfig(level=logging.INFO, format="%(message)s", stream=sys.stderr)
    parser = argparse.ArgumentParser(prog="reel-notes")
    sub = parser.add_subparsers(dest="command", required=True)
    for name, (run, help_text, positionals) in COMMANDS.items():
        command = sub.add_parser(name, help=help_text)
        for arg in positionals:
            command.add_argument(arg.removesuffix("..."), nargs="?" if arg == "action" else "+" if arg.endswith("...") else None)
        for flag, kwargs in OPTIONS.get(name, []):
            command.add_argument(flag, **kwargs)
        command.set_defaults(run=run)
    args = parser.parse_args(argv)
    return args.run(args)
