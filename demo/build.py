"""Build the demo site from 25 saved items. `uv run python demo/build.py`; the result is demo/site/ (not in git).

`--pages` renews only the pages and the tour, in place, and leaves the posts and pictures as they are.

It copies the library, keeps the chosen items in the copy, asks the real app for its answers and saves them beside the
app's own pages. The pictures are the owner's saved posts, so demo/site/ is never committed.
"""
import json
import os
import re
import shutil
import sqlite3
import subprocess
import sys
import tempfile
import time
import urllib.request
from pathlib import Path

import yaml

from reel_runbooks.config import config_dir

DEMO = Path(__file__).parent
WEB = DEMO.parent / "app" / "web"
SITE = DEMO / "site"
DB = Path(os.environ.get("DEMO_DB", "~/development/reel-kb/reel-runbooks.db")).expanduser()
PICTURES = Path(os.environ.get("DEMO_PICTURES", "~/development/saved-organiser-data/pictures")).expanduser()
PORT = 8796
DEFAULTS = """\
# Folders of the library: how many of the newest videos in each go into the demo.
# Code has to be among them, and its videos must have a runbook.
Code: 9
Art: 4
Music: 4
Outdoors: 4
Food: 4
"""


def folders() -> dict[str, int]:
    """The owner's folder names stay in the owner's config, out of git."""
    file = config_dir() / "demo.yaml"
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        file.write_text(DEFAULTS)
    return yaml.safe_load(file.read_text())


def choose(db: sqlite3.Connection) -> dict[str, list[tuple[int, str]]]:
    chosen: dict[str, list[tuple[int, str]]] = {}
    taken: set[int] = set()
    for folder, count in folders().items():
        noted = "AND p.shortcode IN (SELECT shortcode FROM reels WHERE status = 'noted')" if folder == "Code" else ""
        rows = db.execute(
            "SELECT p.id, p.shortcode FROM posts p JOIN membership m ON m.post_id = p.id JOIN groups g ON g.id = m.group_id "
            f"WHERE g.section = 'posts' AND g.name = ? AND p.kind = 'video' {noted} ORDER BY p.saved_at DESC",
            (folder,),
        )
        picked = [r for r in rows if r[0] not in taken and (PICTURES / f"{r[1]}.jpg").exists()][:count]
        if len(picked) < count:
            raise SystemExit(f"{folder}: only {len(picked)} of {count} posts have what the demo needs")
        chosen[folder] = picked
        taken.update(r[0] for r in picked)
    return chosen


def trim(db: sqlite3.Connection, chosen: dict[str, list[tuple[int, str]]]) -> None:
    ids = ",".join(str(i) for rows in chosen.values() for i, _ in rows)
    codes = ",".join(f"'{c}'" for rows in chosen.values() for _, c in rows)
    names = ",".join(f"'{n}'" for n in chosen)
    db.execute("PRAGMA foreign_keys = OFF")
    db.execute(f"DELETE FROM posts WHERE id NOT IN ({ids})")
    db.execute(f"DELETE FROM groups WHERE section = 'posts' AND name NOT IN ({names})")
    db.execute("UPDATE groups SET parent_id = NULL WHERE section = 'posts'") if has(db, "groups", "parent_id") else None
    db.execute("DELETE FROM membership WHERE post_id NOT IN (SELECT id FROM posts) OR group_id NOT IN (SELECT id FROM groups)")
    for name, rows in chosen.items():  # one folder each, the one it was picked from
        for post, _ in rows:
            db.execute(
                "DELETE FROM membership WHERE post_id = ? AND group_id IN "
                "(SELECT id FROM groups WHERE section = 'posts' AND name <> ?)",
                (post, name),
            )
    for table in ("extractions", "note_topics", "note_tags", "status_events", "notes", "reels"):
        if has(db, table, "shortcode"):
            db.execute(f"DELETE FROM {table} WHERE shortcode NOT IN ({codes})")
    for table in ("comments", "results", "proposals", "undo", "updates", "imported", "folders", "collection_counts"):
        db.execute(f"DELETE FROM {table}")
    db.commit()
    db.execute("VACUUM")


def has(db: sqlite3.Connection, table: str, column: str) -> bool:
    return column in {r[1] for r in db.execute(f"PRAGMA table_info({table})")}


def get(path: str):
    with urllib.request.urlopen(f"http://127.0.0.1:{PORT}{path}", timeout=10) as response:
        return json.load(response)


def capture(work: Path) -> dict:
    config = work / "config" / "reel-runbooks"
    config.mkdir(parents=True)
    (config / "app.yaml").write_text(f"data_dir: {work}/data\ndatabase: {work}/demo.db\nport: {PORT}\n")
    app = shutil.which("reel-runbooks-app") or str(DEMO.parent / "app/target/debug/reel-runbooks-app")
    server = subprocess.Popen([app, "serve"], env={**os.environ, "TOOLS_CONFIG": str(work / "config")}, stdout=subprocess.DEVNULL)
    try:
        for _ in range(50):
            try:
                get("/api/ai")
                break
            except OSError:
                time.sleep(0.2)
        runbooks = get("/api/runbooks")
        posts = get("/api/posts")
        return {
            "posts": posts,
            "runbooks": runbooks,
            "postGroups": get("/api/groups?section=posts"),
            "runbookGroups": get("/api/groups?section=runbooks"),
            "post": {p["id"]: get(f"/api/post/{p['id']}") for p in posts},
            "runbook": {r["id"]: get(f"/api/runbook/{r['id']}") for r in runbooks},
            "related": {p["id"]: get(f"/api/related/{p['id']}") for p in posts},
            "ai": get("/api/ai"),
        }
    finally:
        server.terminate()
        server.wait()


def main() -> None:
    shutil.rmtree(SITE, ignore_errors=True)
    (SITE / "pictures").mkdir(parents=True)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        source = sqlite3.connect(f"file:{DB}?mode=ro", uri=True)
        copy = sqlite3.connect(work / "demo.db")
        source.backup(copy)
        chosen = choose(copy)
        trim(copy, chosen)
        copy.close()
        data = capture(work)
    for rows in chosen.values():
        for _, code in rows:
            shutil.copy(PICTURES / f"{code}.jpg", SITE / "pictures" / f"{code}.jpg")
    data["folders"] = {name: [post for post, _ in rows] for name, rows in chosen.items()}
    (SITE / "data.js").write_text("window.DEMO = " + json.dumps(data) + ";\n")
    pages(SITE)
    print(f"{len(data['posts'])} posts and {len(data['runbooks'])} runbooks in {SITE}")


def pages(site: Path) -> None:
    """The app's own pages, with relative addresses so they work in a folder of GitHub Pages."""
    for source in WEB.glob("*.js"):
        text = source.read_text().replace("`/picture/${post.shortcode}`", "`pictures/${post.shortcode}.jpg`")
        (site / source.name).write_text(text)
    (site / "app.css").write_text((WEB / "app.css").read_text().replace('url("/fonts/', 'url("fonts/'))
    shutil.copytree(WEB / "fonts", site / "fonts", dirs_exist_ok=True)
    for picture in WEB.glob("*.png"):
        shutil.copy(picture, site / picture.name)
    html = re.sub(r'(href|src)="/(?=\w)', r'\1="', (WEB / "index.html").read_text())
    scripts = "".join(f'<script src="{name}"></script>\n' for name in ("data.js", "folders.js", "mock.js"))
    style, icons = '<link rel="stylesheet" href="app.css">', '<script src="icons.js">'
    if style not in html or icons not in html:
        raise SystemExit("app/web/index.html changed: the demo no longer finds where its own files go")
    html = html.replace(style, style + '\n<link rel="stylesheet" href="tour.css">').replace(icons, scripts + icons)
    (site / "index.html").write_text(html.rstrip() + '\n<script src="tour.js"></script>\n')
    for name in ("folders.js", "mock.js", "tour.js", "tour.css"):
        if (DEMO / name).exists():
            shutil.copy(DEMO / name, site / name)


if __name__ == "__main__":
    pages(SITE) if "--pages" in sys.argv else main()
