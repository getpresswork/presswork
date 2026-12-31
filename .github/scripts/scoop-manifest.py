"""Writes the Scoop manifest of Presswork.

    scoop-manifest.py VERSION LABEL ADDRESS DIGESTS

LABEL is the part of the file names after "presswork-". ADDRESS is the folder of the files on the
web, and DIGESTS is their SHA256SUMS file.
"""

import json
import sys
from pathlib import Path

WINDOWS = Path(__file__).resolve().parents[2] / "packaging" / "windows"
TARGETS = {"64bit": "x86_64-pc-windows-msvc", "arm64": "aarch64-pc-windows-msvc"}


def script(name: str) -> list[str]:
    return (WINDOWS / name).read_text(encoding="utf-8").splitlines()


def manifest(version: str, label: str, address: str, digests: dict[str, str]) -> dict[str, object]:
    architecture = {}
    for name, target in TARGETS.items():
        folder = f"presswork-{label}-{target}"
        if digest := digests.get(f"{folder}.zip"):
            architecture[name] = {
                "url": f"{address}/{folder}.zip",
                "hash": digest,
                "extract_dir": folder,
            }
    if not architecture:
        sys.exit(f"There is no ZIP file for Windows with the label {label}.")
    return {
        "version": version,
        "description": "Write, typeset, and publish with Typst",
        "homepage": "https://getpresswork.github.io/presswork/",
        "license": "Apache-2.0",
        "architecture": architecture,
        "bin": "presswork.exe",
        "shortcuts": [["presswork.exe", "Presswork"]],
        "post_install": script("scoop-install.ps1"),
        "uninstaller": {"script": script("scoop-uninstall.ps1")},
    }


def main() -> None:
    if len(sys.argv) != 5:
        sys.exit("Usage: scoop-manifest.py VERSION LABEL ADDRESS DIGESTS")
    version, label, address, digests = sys.argv[1:]
    lines = (line.split() for line in Path(digests).read_text(encoding="utf-8").splitlines())
    names = {name.lstrip("*"): digest for digest, name in lines}
    print(json.dumps(manifest(version, label, address, names), indent=4))


if __name__ == "__main__":
    main()
