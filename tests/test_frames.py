import subprocess

from PIL import Image

from reel_runbooks.frames import drop_near_duplicates, sample_frames


def swatch(path, shade):
    Image.new("L", (64, 64), shade).save(path)
    return path


def test_near_duplicates_are_dropped(tmp_path):
    a = swatch(tmp_path / "a.png", 20)
    a2 = swatch(tmp_path / "a2.png", 22)
    b = swatch(tmp_path / "b.png", 200)
    assert drop_near_duplicates([a, a2, b]) == [a, b]


def make_video_with_cuts(tmp_path, cuts):
    # ffmpeg scores a cut by how much the brightness jump differs from the previous jump,
    # so jumps alternate between 150 and 60 levels to make every cut register.
    level = 0
    for i in range(cuts):
        jump = (150, 60)[i % 2]
        level = level + jump if level + jump <= 255 else level - jump
        Image.new("RGB", (64, 64), (level,) * 3).save(tmp_path / f"cut{i:02d}.png")
    video = tmp_path / "cuts.mp4"
    subprocess.run(
        ["ffmpeg", "-y", "-loglevel", "error", "-framerate", "3", "-i", str(tmp_path / "cut%02d.png"),
         "-c:v", "libx264", "-pix_fmt", "yuv420p", str(video)],
        check=True,
    )
    return video


def test_twenty_scene_changes_yield_at_most_cap_frames(tmp_path):
    video = make_video_with_cuts(tmp_path, 20)
    frames = sample_frames(video, tmp_path / "frames", cap=12)
    assert len(frames) == 12


def test_static_video_yields_its_first_frame(tmp_path):
    video = make_video_with_cuts(tmp_path, 1)
    assert len(sample_frames(video, tmp_path / "frames", cap=12)) == 1
