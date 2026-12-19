from dataclasses import dataclass

import yaml

from .config import config_dir

DEFAULT_AREAS = ("coding", "design", "business", "health", "life", "learning", "other")
DEFAULT_TYPES = ("guide", "information", "tool-demo", "opinion")

DEFAULT_YAML = f"""\
# reel-runbooks vocabulary. Edit freely; this file is never rewritten once it exists.
# Topics and tags are open: the note writer reuses the ones already in the KB.

# One area per note: the broad field.
areas: [{", ".join(DEFAULT_AREAS)}]
# One type per note: what kind of reel it was.
types: [{", ".join(DEFAULT_TYPES)}]
"""


@dataclass(frozen=True)
class Taxonomy:
    areas: tuple[str, ...]
    types: tuple[str, ...]


def taxonomy_file():
    return config_dir() / "taxonomy.yaml"


def load_taxonomy() -> Taxonomy:
    path = taxonomy_file()
    if not path.exists():
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(DEFAULT_YAML)
    values = {**yaml.safe_load(DEFAULT_YAML), **(yaml.safe_load(path.read_text()) or {})}
    return Taxonomy(tuple(values["areas"]), tuple(values["types"]))
