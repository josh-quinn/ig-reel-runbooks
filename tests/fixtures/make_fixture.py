"""Regenerate tests/fixtures/reel.mp4: spoken sentence over one frame of command text.

Needs macOS `say`, ffmpeg and Pillow. Run: uv run python tests/fixtures/make_fixture.py
"""
import subprocess
import tempfile
from pathlib import Path

from PIL import Image, ImageDraw, ImageFont

HERE = Path(__file__).parent
SPOKEN = "Install the tool with homebrew, then run the command shown on screen."
COMMAND = "brew install ffmpeg"


def main() -> None:
    with tempfile.TemporaryDirectory() as tmp:
        tmp = Path(tmp)
        image = Image.new("RGB", (720, 1280), "white")
        font = ImageFont.truetype("/System/Library/Fonts/Menlo.ttc", 52)
        ImageDraw.Draw(image).text((40, 600), COMMAND, fill="black", font=font)
        image.save(tmp / "frame.png")
        subprocess.run(["say", "-o", str(tmp / "speech.aiff"), SPOKEN], check=True)
        subprocess.run(
            ["ffmpeg", "-y", "-loglevel", "error", "-loop", "1", "-framerate", "5", "-i", str(tmp / "frame.png"),
             "-i", str(tmp / "speech.aiff"), "-shortest", "-c:v", "libx264", "-pix_fmt", "yuv420p",
             "-c:a", "aac", str(HERE / "reel.mp4")],
            check=True,
        )


if __name__ == "__main__":
    main()
