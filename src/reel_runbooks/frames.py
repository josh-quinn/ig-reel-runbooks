import subprocess
from pathlib import Path

from PIL import Image, ImageChops, ImageStat

SCENE_THRESHOLD = 0.3
DUPLICATE_DIFF = 6.0


def _thumb(path: Path) -> Image.Image:
    return Image.open(path).convert("L").resize((16, 16))


def drop_near_duplicates(frames: list[Path]) -> list[Path]:
    kept: list[Path] = []
    for frame in frames:
        if kept:
            diff = ImageStat.Stat(ImageChops.difference(_thumb(kept[-1]), _thumb(frame))).mean[0]
            if diff < DUPLICATE_DIFF:
                continue
        kept.append(frame)
    return kept


def _spread(frames: list[Path], cap: int) -> list[Path]:
    if len(frames) <= cap:
        return frames
    return [frames[i * len(frames) // cap] for i in range(cap)]


def sample_frames(video: Path, out_dir: Path, cap: int, threshold: float = SCENE_THRESHOLD, run=subprocess.run) -> list[Path]:
    out_dir.mkdir(parents=True, exist_ok=True)
    run(
        ["ffmpeg", "-y", "-loglevel", "error", "-i", str(video),
         "-vf", f"select='eq(n,0)+gt(scene,{threshold})'", "-fps_mode", "vfr", str(out_dir / "frame%03d.png")],
        check=True,
    )
    return _spread(drop_near_duplicates(sorted(out_dir.glob("frame*.png"))), cap)
