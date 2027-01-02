"""The command that runs a cover script with fixed dates."""

import hashlib
import os
import subprocess
import sys
from pathlib import Path

SCRIPT = """
from PIL import Image, ImageCms

profile = ImageCms.ImageCmsProfile(ImageCms.createProfile("sRGB")).tobytes()
Image.new("RGB", (8, 8), "navy").save("a.pdf", icc_profile=profile)
"""


def run(folder: Path, epoch: str) -> str:
    folder.mkdir()
    script = folder / "cover.py"
    _ = script.write_text(SCRIPT)
    package = str(Path(__file__).parents[1])
    environment = {**os.environ, "SOURCE_DATE_EPOCH": epoch, "PYTHONPATH": package}
    command = [sys.executable, "-m", "presswork.cover", str(script)]
    _ = subprocess.run(command, cwd=folder, env=environment, check=True)
    return hashlib.sha256((folder / "a.pdf").read_bytes()).hexdigest()


def test_two_runs_of_a_script_write_the_same_bytes(tmp_path: Path) -> None:
    assert run(tmp_path / "one", "1798761600") == run(tmp_path / "two", "1798761600")


def test_the_date_of_the_file_comes_from_the_environment(tmp_path: Path) -> None:
    assert run(tmp_path / "one", "1798761600") != run(tmp_path / "two", "946684800")


def test_the_cover_library_does_not_need_pytest() -> None:
    code = "import sys; sys.modules['pytest'] = None; import presswork.cover"
    done = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True, check=False)
    assert done.returncode == 0, done.stderr
