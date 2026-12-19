from stubs import fixture_config, put_noted

from reel_runbooks.cli import main
from reel_runbooks.search import SearchFilters, search
from reel_runbooks.store import Store


def seeded(store):
    put_noted(store, "a1", tool="Docker", summary="Containers made small.", author="ana", saved_date="2026-12-02",
              overview=["Docker packs an app.", "Docker docker docker."], topics=["devops"], tags=["containers"])
    put_noted(store, "b2", tool="Agents", summary="Agent loops.", author="bo", saved_date="2026-11-20", area="learning",
              type="guide", overview=["Runs an agent in a docker sandbox."], topics=["ai"], tags=["agents", "containers"])
    put_noted(store, "c3", tool="Zoxide", summary="Smarter cd.", author="ana", saved_date="2026-12-09", overview=["Jump around."])


def codes(hits):
    return [h.shortcode for h in hits]


def test_results_are_ranked_and_carry_shortcode_title_snippet(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        seeded(store)
        hits = search(store, ["docker"])
    assert codes(hits) == ["a1", "b2"]
    assert hits[0].title == "Docker" and hits[0].tool == "Docker" and "[Docker]" in hits[0].snippet


def test_every_word_must_match(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        seeded(store)
        assert codes(search(store, ["docker", "sandbox"])) == ["b2"]
        assert search(store, ["docker", "zoxide"]) == []


def test_filters_combine(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        seeded(store)
        found = lambda **f: codes(search(store, ["docker"], SearchFilters(**f)))  # noqa: E731
        assert found(area="coding") == ["a1"] and found(type="guide") == ["b2"]
        assert found(topic="ai") == ["b2"] and found(tag="containers") == ["a1", "b2"]
        assert found(creator="bo") == ["b2"] and found(creator="ana", area="learning") == []
        assert found(date_from="2026-12-01") == ["a1"] and found(date_to="2026-11-30") == ["b2"]
        assert found(date_from="2026-11-01", date_to="2026-12-31", tag="agents", area="learning") == ["b2"]


def test_fts_syntax_in_user_input_is_plain_text(tmp_path, isolated_config_root):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        put_noted(store, "a1", tool="Docker", overview=["Run c++ and docker-compose: it works"])
        for words in (['"'], ["docker-compose"], ["c++"], ["AND"], ["NOT", "docker"], ["(docker"], ["title:docker"], ["doc*"], ["'"], ["-"], ['say "hi"'], ["^docker"]):
            search(store, words)  # must not raise
        assert codes(search(store, ["docker-compose:"])) == ["a1"]
        assert codes(search(store, ["docker", "NOT", "zoxide"])) == []


def test_a_note_stored_just_before_is_found_by_the_next_search(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        seeded(store)
    assert main(["search", "kubernetes"]) == 0 and "no matches" in capsys.readouterr().out
    with Store(cfg.db_path) as store:
        put_noted(store, "d4", tool="Kube", overview=["Kubernetes basics."])
    assert main(["search", "kubernetes"]) == 0
    out = capsys.readouterr().out
    assert "d4" in out and "[Kubernetes]" in out and str(cfg.kb_path / "notes" / "d4-kube.md") in out


def test_search_command_filters(tmp_path, isolated_config_root, capsys):
    cfg = fixture_config(tmp_path, isolated_config_root)
    with Store(cfg.db_path) as store:
        seeded(store)
    assert main(["search", "docker", "--area", "coding", "--creator", "ana", "--from", "2026-12-01", "--to", "2026-12-31",
                 "--topic", "devops", "--tag", "containers", "--type", "tool-demo"]) == 0
    out = capsys.readouterr().out
    assert "a1" in out and "b2" not in out
