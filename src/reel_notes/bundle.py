import json
import logging
from dataclasses import asdict, dataclass
from pathlib import Path

log = logging.getLogger(__name__)

MAX_INPUT_CHARS = 8000  # about 2k tokens of note-writer input
MAX_OCR_CHARS = 2000


@dataclass(frozen=True)
class Reel:
    shortcode: str
    url: str = ""
    author: str = ""
    caption: str = ""
    saved_date: str = ""


@dataclass(frozen=True)
class Bundle:
    shortcode: str
    url: str
    author: str
    caption: str
    saved_date: str
    transcript: str
    ocr_text: str


def build_bundle(reel: Reel, transcript: str, ocr_lines: list[str]) -> Bundle | None:
    transcript = transcript.strip()
    ocr_text = "\n".join(dict.fromkeys(line.strip() for line in ocr_lines if line.strip()))
    if not transcript and not ocr_text:
        log.info("skipped %s: no speech and no on-screen text", reel.shortcode)
        return None
    caption = reel.caption[:MAX_OCR_CHARS]
    ocr_text = ocr_text[:MAX_OCR_CHARS]
    transcript = transcript[: MAX_INPUT_CHARS - len(caption) - len(ocr_text)]
    return Bundle(reel.shortcode, reel.url, reel.author, caption, reel.saved_date, transcript, ocr_text)


def write_bundle(bundle: Bundle, directory: Path) -> Path:
    directory.mkdir(parents=True, exist_ok=True)
    path = directory / f"{bundle.shortcode}.json"
    path.write_text(json.dumps(asdict(bundle), indent=2))
    return path
