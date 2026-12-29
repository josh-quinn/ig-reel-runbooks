"""The demo site is the app's own pages with a stand-in server, so a change in the app can break it unnoticed."""
import importlib.util
import re
from pathlib import Path

ROOT = Path(__file__).parent.parent
spec = importlib.util.spec_from_file_location("demo_build", ROOT / "demo" / "build.py")
build = importlib.util.module_from_spec(spec)
spec.loader.exec_module(build)


def test_pages_load_the_demo_files_from_any_folder(tmp_path):
    build.pages(tmp_path)
    html = (tmp_path / "index.html").read_text()
    order = [html.index(name) for name in ("data.js", "mock.js", "app.js", "tour.js")]
    assert order == sorted(order)
    assert "tour.css" in html
    assert not re.search(r'(href|src)="/', html)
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
