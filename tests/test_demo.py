"""The demo site is the app's own pages with a stand-in server, so a change in the app can break it unnoticed."""
import importlib.util
import json
import re
import shutil
import subprocess
from pathlib import Path

import pytest

ROOT = Path(__file__).parent.parent
spec = importlib.util.spec_from_file_location("demo_build", ROOT / "demo" / "build.py")
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)


def test_pages_load_the_demo_files_from_any_folder(tmp_path):
    build.pages(tmp_path)
    html = (tmp_path / "index.html").read_text()
    order = [html.index(name) for name in ("data.js", "folders.js", "mock.js", "app.js", "tour.js")]
    assert order == sorted(order)
    assert "tour.css" in html
    assert not re.search(r'(href|src)="/', html)
    assert all((tmp_path / name).exists() for name in re.findall(r'(?:href|src)="([\w.-]+)"', html) if name != "data.js")
    assert "/picture/" not in (tmp_path / "app.js").read_text()
    assert 'url("/' not in (tmp_path / "app.css").read_text()


def test_the_tour_points_only_at_things_the_app_has():
    app = "".join(path.read_text() for path in (ROOT / "app" / "web").glob("*.[jch]*"))
    tour = (ROOT / "demo" / "tour.js").read_text()
    pointed = {name for selector in re.findall(r"""(?:\$|querySelector(?:All)?)\(["`]([^"`]+)""", tour) for name in re.findall(r"[#.]([a-z][a-z-]+)", selector)}
    assert {"organise", "has-runbook", "presets", "suggestions"} <= pointed
    ours = {"tour", "demo-file", "primary"}
    assert {name for name in pointed - ours if name not in app} == set()


def test_new_pages_leave_the_posts_and_pictures_alone(tmp_path):
    (tmp_path / "data.js").write_text("posts")
    build.pages(tmp_path)
    build.pages(tmp_path)
    assert (tmp_path / "data.js").read_text() == "posts"


def test_the_folder_names_come_from_the_owners_config(tmp_path, monkeypatch):
    monkeypatch.setenv("TOOLS_CONFIG", str(tmp_path))
    assert build.folders()["Code"] == 9
    file = tmp_path / "reel-runbooks" / "demo.yaml"
    file.write_text("Code: 5\nMade up: 2\n")
    assert build.folders() == {"Code": 5, "Made up": 2}


def test_the_demo_forgets_the_last_visit_and_nothing_else():
    app = (ROOT / "app" / "web" / "app.js").read_text()
    mock = (ROOT / "demo" / "mock.js").read_text()
    kept = set(re.findall(r'localStorage\.setItem\("([a-z-]+)"', app)) | {"theme", "look"}
    cleared = set(re.findall(r'"([a-z-]+)"', re.search(r"for \(const key of \[(.*?)\]\)", mock).group(1)))
    assert kept <= cleared
    assert "localStorage.clear" not in mock


def test_the_stand_in_answers_every_fixed_route_of_the_pages():
    pages = "".join(path.read_text() for path in (ROOT / "app" / "web").glob("*.js"))
    mock = (ROOT / "demo" / "mock.js").read_text()
    # The program behind Update never runs in the demo: the dialog with the export takes its place.
    asked = set(re.findall(r'"(/api/[a-z/]+)', pages)) - {"/api/update", "/api/update/stop"}
    assert {route for route in asked if f'"{route}"' not in mock} == set()


def test_the_tour_names_the_buttons_as_the_app_does():
    pages = "".join(path.read_text() for path in (ROOT / "app" / "web").glob("*.js"))
    tour = (ROOT / "demo" / "tour.js").read_text()
    for name in ("Tidy folders", "File unsorted posts", "Ask Claude"):
        assert f'"{name}"' in pages
        assert f'"{name}"' in tour
    assert "Organise with AI" not in tour


def test_the_page_scripts_do_not_overwrite_each_other():
    # They share one global scope, where a second function of the same name silently replaces the first.
    names = [
        name
        for script in sorted((ROOT / "app" / "web").glob("*.js"))
        for name in re.findall(r"^(?:async )?(?:function|const|let) (\w+)", script.read_text(), re.M)
    ]
    assert sorted({name for name in names if names.count(name) > 1}) == []


def test_dropping_posts_on_a_folder_moves_them():
    # Posts were only added to the folder, so they stayed in the old one too.
    app = (ROOT / "app" / "web" / "app.js").read_text()
    drop = re.search(r"dropZone\(row, .*?\n  } }\)\);", app, re.S).group()
    assert "Move to this folder" in drop and "Add to this folder" not in drop
    assert "place(JSON.parse(posts), group.id, true)" in drop


# A library of made-up posts: two about agents and one other in Code, one in each other folder.
FOLDERS = """
const posts = [[1, "An agent"], [2, "Agents again"], [3, "A model"], [4, "Paint"], [5, "Jazz"], [6, "Soup"]];
const state = { groups: [[10, "Code"], [20, "Paintings"], [30, "Songs"], [40, "Hikes"], [50, "Cooking"]].map(([id, name]) => ({ id, name, parent: null, position: null, icon: null })),
  here: new Map([[1, [10]], [2, [10]], [3, [10]], [4, [20]], [5, [30]], [6, [50]]]), nextId: 100, status: {}, tidy: null };
globalThis.window = {};
(0, eval)(require("fs").readFileSync(process.argv[1], "utf8"));
const waiting = [];
const folders = window.demoFolders({ state, all: new Map(posts.map(([id, caption]) => [id, { creator: "someone", caption }])), code: 10, others: [20, 30, 40, 50],
  remember: () => {}, later: (seconds, work) => waiting.push(work) });
const tree = () => folders.list().map((g) => [g.path, [...state.here].filter(([, mine]) => mine.includes(g.id)).map(([post]) => post)]);
const shown = ({ after }) => after.map((f, i) => {
  const path = (at) => (after[at].parent === null ? "" : `${path(after[at].parent)} / `) + after[at].name;
  return [path(i), Object.keys(f.posts).map(Number)];
});
const plan = (within) => { folders.tidy({ action: "start", within }); waiting.splice(0).forEach((work) => work()); };
"""


def folders_of_the_demo(script: str):
    node = shutil.which("node")
    if not node:
        pytest.skip("needs node")
    file = str(ROOT / "demo" / "folders.js")
    done = subprocess.run([node, "-e", FOLDERS + script, file], capture_output=True, text=True, timeout=30)
    assert done.returncode == 0, done.stderr
    return json.loads(done.stdout)


def test_the_demo_applies_the_plan_that_its_review_shows():
    before, review, after = folders_of_the_demo("""
        const before = tree(); plan(); const review = shown(folders.view()); folders.tidy({ action: "apply" });
        console.log(JSON.stringify([before, review, tree()]));""")
    assert len(before) == 5
    assert review == after
    assert after == [
        ["Code", []], ["Code / AI agents", [1, 2]], ["Code / Models and tools", [3]],
        ["Culture", []], ["Culture / Art", [4]], ["Culture / Music", [5]], ["Food", [6]], ["Outdoors", []],
    ]


def test_the_demo_keeps_what_the_visitor_unticks_and_renames():
    review, after = folders_of_the_demo("""
        plan(); const review = shown(folders.tidy({ action: "choose", choices: { folders: [20], posts: [[10, 3]], names: { culture: "Arts" } } }));
        folders.tidy({ action: "apply" }); console.log(JSON.stringify([review, tree()]));""")
    assert review == after
    assert ["Code", [3]] in after and ["Paintings", [4]] in after and ["Arts / Music", [5]] in after
    review, after = folders_of_the_demo("""
        plan(); const review = shown(folders.tidy({ action: "choose", choices: { folders: [10], posts: [], names: {} } }));
        folders.tidy({ action: "apply" }); console.log(JSON.stringify([review, tree()]));""")
    assert review == after
    assert ["Code", [1, 2, 3]] in after and not [path for path, _ in after if path.startswith("Code /")]


def test_the_demo_organizes_one_folder_wherever_it_is():
    review, homes, after, again = folders_of_the_demo("""
        folders.change({ action: "move", id: 10, into: 40 }); plan(10); const view = folders.view();
        folders.tidy({ action: "apply" }); const after = tree(); plan();
        console.log(JSON.stringify([shown(view), view.homes, after, shown(folders.view())]));""")
    assert review == [["Code", []], ["Code / AI agents", [1, 2]], ["Code / Models and tools", [3]]]
    assert homes == {"10": 0}
    assert ["Hikes / Code / AI agents", [1, 2]] in after and ["Paintings", [4]] in after
    assert sorted(post for _, posts in again for post in posts) == [1, 2, 3, 4, 5, 6]
    assert len({path for path, _ in again}) == len(again)


def test_the_folders_of_the_demo_can_be_arranged():
    states = folders_of_the_demo("""
        const states = []; const names = () => states.push(tree().map(([path]) => path));
        folders.change({ action: "order", id: 30, into: null, before: 10 }); names();
        folders.change({ action: "combine", id: 20, onto: 30 }); names();
        folders.change({ action: "delete", id: 100 }); names();
        folders.change({ action: "merge", id: 30, into: 50 }); names();
        let refused = ""; folders.change({ action: "move", id: 40, into: 10 });
        try { folders.change({ action: "move", id: 10, into: 40 }); } catch (error) { refused = error.message; }
        states.push(refused, state.here.get(5)); console.log(JSON.stringify(states));""")
    assert states == [
        ["Songs", "Code", "Cooking", "Hikes", "Paintings"],
        ["Songs and Paintings", "Songs and Paintings / Paintings", "Songs and Paintings / Songs", "Code", "Cooking", "Hikes"],
        ["Code", "Cooking", "Hikes", "Paintings", "Songs"],
        ["Code", "Cooking", "Hikes", "Paintings"],
        "A folder cannot go inside itself.",
        [50],
    ]
