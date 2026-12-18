import json
import os
from dataclasses import dataclass, field
from enum import StrEnum
from pathlib import Path


class Status(StrEnum):
    NOTED = "noted"
    SKIPPED = "skipped"


@dataclass(frozen=True)
class LedgerEntry:
    shortcode: str
    status: Status
    note: str = ""


@dataclass
class Ledger:
    path: Path
    entries: dict[str, LedgerEntry] = field(default_factory=dict)

    @classmethod
    def load(cls, kb: Path) -> "Ledger":
        path = kb / "processed.json"
        raw = json.loads(path.read_text()) if path.exists() else {}
        return cls(path, {sc: LedgerEntry(sc, Status(v["status"]), v.get("note", "")) for sc, v in raw.items()})

    def done(self, shortcode: str) -> bool:
        return shortcode in self.entries

    def record(self, entry: LedgerEntry) -> None:
        self.entries[entry.shortcode] = entry
        raw = {sc: {"status": e.status.value, "note": e.note} for sc, e in self.entries.items()}
        self.path.parent.mkdir(parents=True, exist_ok=True)
        tmp = self.path.with_suffix(".tmp")
        tmp.write_text(json.dumps(raw, indent=2))
        os.replace(tmp, self.path)
