#!/usr/bin/env python3
"""Test the packages of Typst Universe with the Typst of Presswork.

Usage: test-packages.py RESULTS OFFICIAL PATCHED [NAME...]

RESULTS is the file with the results, OFFICIAL is the official Typst program, and PATCHED is
typst-pw. The script tests the newest version of each package that RESULTS does not have, and
writes the results into it. With names, it tests only these packages, also if they have a result.

A test compiles the template of a package. If a package does not have a template, the test imports
it. Then it compares the pages of the two programs. It also compiles the examples of the README. A
package fails if a compilation with the official program works and the same compilation with
typst-pw does not.
"""

import concurrent.futures
import io
import json
import os
import re
import resource
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
import urllib.request
from pathlib import Path

from PIL import Image, ImageChops

SERVER = "https://packages.typst.org/preview"
SECONDS = 60
PAGES = "1-60"
EXAMPLES = 6
MEMORY = 5 << 30
LARGEST_FILE = 300 << 20
# A dot of a page is different if its gray is different by this much, from 0 to 255.
GRAY = 48
DIFFERENT_DOTS = 0.0005
MISSING_FONT = b"no font could be found"


def read(url):
    request = urllib.request.Request(url, headers={"User-Agent": "Presswork-package-test"})
    for wait in (2, 5, 10, None):
        try:
            with urllib.request.urlopen(request, timeout=60) as answer:
                return answer.read()
        except OSError:
            if wait is None:
                raise
            time.sleep(wait)


def number(version):
    return tuple(int(part) for part in re.findall(r"\d+", version)[:3])


def newest(index):
    packages = {}
    for package in index:
        known = packages.get(package["name"])
        if known is None or number(package["version"]) > number(known["version"]):
            packages[package["name"]] = package
    return [packages[name] for name in sorted(packages)]


def limit():
    resource.setrlimit(resource.RLIMIT_AS, (MEMORY, MEMORY))
    resource.setrlimit(resource.RLIMIT_FSIZE, (LARGEST_FILE, LARGEST_FILE))


class MissingFonts(Exception):
    """The computer does not have the fonts of a package, so a test shows nothing."""


class Test:
    def __init__(self, programs, cache):
        self.programs = programs
        self.cache = cache

    def pages(self, program, root, main, out):
        """Draw the pages of a document. Return whether this worked."""
        out.mkdir()
        command = [program, "compile", "--root", root, "--package-cache-path", self.cache]
        command += ["--package-path", out, "--features", "html", "--ppi", "36"]
        command += ["--pages", PAGES, main, out / "{0p}.png"]
        environment = {"PATH": "/usr/bin:/bin", "SOURCE_DATE_EPOCH": "1798000000"}
        environment["TYPST_CORRECTIONS"] = "1"
        for name in ("HOME", "HTTPS_PROXY", "SSL_CERT_FILE"):
            if name in os.environ:
                environment[name] = os.environ[name]
        try:
            done = subprocess.run(
                command,
                capture_output=True,
                timeout=SECONDS,
                env=environment,
                preexec_fn=limit,
                check=False,
            )
        except subprocess.TimeoutExpired as error:
            raise TimeoutError(f"{main.name} needs more than {SECONDS} seconds") from error
        if MISSING_FONT in done.stderr:
            raise MissingFonts("the fonts of the package are not on this computer")
        return done.returncode == 0

    def compare(self, root, main, work):
        """Return whether each program works, and whether the pages are the same."""
        folders = [work / "official", work / "patched"]
        works = [
            self.pages(program, root, main, folder)
            for program, folder in zip(self.programs, folders, strict=True)
        ]
        same = all(works) and same_pages(*folders)
        for folder in folders:
            shutil.rmtree(folder)
        return *works, same

    def result(self, package):
        with tempfile.TemporaryDirectory() as folder:
            work = Path(folder)
            source = self.fetch(package)
            use = work / "use"
            use.mkdir()
            template = package.get("template")
            if template:
                root = work / "book"
                shutil.copytree(source / template["path"], root)
                main = self.compare(root, root / template["entrypoint"], work)
            else:
                file = use / "import.typ"
                file.write_text(f'#import "{spec(package)}": *\nInk\n')
                main = self.compare(use, file, work)
            tests = [main]
            for index, example in enumerate(examples(source, package)):
                file = use / f"{index}.typ"
                file.write_text(example)
                tests.append(self.compare(use, file, work))
        if not main[1] or any(official and not patched for official, patched, _ in tests):
            return "fails"
        if any(official and patched and not same for official, patched, same in tests):
            return "pages"
        return "works"

    def fetch(self, package):
        folder = self.cache / "preview" / package["name"] / package["version"]
        if not folder.is_dir():
            data = read(f"{SERVER}/{package['name']}-{package['version']}.tar.gz")
            folder.mkdir(parents=True)
            with tarfile.open(fileobj=io.BytesIO(data)) as archive:
                archive.extractall(folder, filter="data")
        return folder


def same_pages(one, other):
    names = sorted(path.name for path in one.iterdir())
    if names != sorted(path.name for path in other.iterdir()):
        return False
    return all(same_page(one / name, other / name) for name in names)


def same_page(one, other):
    if one.read_bytes() == other.read_bytes():
        return True
    with Image.open(one) as first, Image.open(other) as second:
        if first.size != second.size:
            return False
        dots = ImageChops.difference(first.convert("L"), second.convert("L")).histogram()
    return sum(dots[GRAY + 1 :]) <= DIFFERENT_DOTS * sum(dots)


def spec(package):
    return f"@preview/{package['name']}:{package['version']}"


def examples(source, package):
    """Return the Typst code blocks of the README, with the version that is tested."""
    readme = next((path for path in source.iterdir() if path.name.lower() == "readme.md"), None)
    if readme is None:
        return []
    text = readme.read_text(errors="replace")
    own = re.compile(rf"@preview/{re.escape(package['name'])}:[0-9.]+")
    found = []
    for code in re.findall(r"(?ms)^[ \t]*```+[ \t]*typ(?:st)?\b[^\n]*\n(.*?)^[ \t]*```", text):
        if "#" not in code:
            continue
        example = own.sub(spec(package), code)
        if spec(package) not in example:
            example = f'#import "{spec(package)}": *\n{example}'
        found.append(example)
    return found[:EXAMPLES]


def write(file, version, results):
    lines = ",\n".join(
        f"{json.dumps(name)}: {json.dumps(results[name])}" for name in sorted(results)
    )
    file.write_text(f'{{\n"typst": {json.dumps(version)},\n"packages": {{\n{lines}\n}}\n}}\n')


def main():
    if len(sys.argv) < 4:
        sys.exit(__doc__)
    file, official, patched = (Path(argument).resolve() for argument in sys.argv[1:4])
    names = set(sys.argv[4:])
    answer = subprocess.run([official, "--version"], capture_output=True, text=True, check=True)
    version = answer.stdout.split()[1]
    known = json.loads(file.read_text()) if file.exists() else {}
    results = known["packages"] if known.get("typst") == version else {}
    packages = newest(json.loads(read(f"{SERVER}/index.json")))
    results = {package["name"]: results.get(package["name"]) for package in packages}
    if names:
        todo = [package for package in packages if package["name"] in names]
    else:
        tested = {(name, result[0]) for name, result in results.items() if result}
        todo = [
            package for package in packages if (package["name"], package["version"]) not in tested
        ]
    print(f"{len(todo)} packages to test", flush=True)
    faults = 0
    with tempfile.TemporaryDirectory() as cache:
        test = Test([official, patched], Path(cache))
        with concurrent.futures.ThreadPoolExecutor(os.cpu_count()) as pool:
            jobs = {pool.submit(test.result, package): package for package in todo}
            for job in concurrent.futures.as_completed(jobs):
                package = jobs[job]
                try:
                    results[package["name"]] = [package["version"], job.result()]
                except MissingFonts as error:
                    print(f"{spec(package)} was not tested: {error}", flush=True)
                    continue
                except (OSError, tarfile.TarError, ValueError) as error:
                    faults += 1
                    print(f"{spec(package)} was not tested: {error}", flush=True)
                    continue
                if results[package["name"]][1] != "works":
                    print(spec(package), results[package["name"]][1], flush=True)
    write(file, version, {name: result for name, result in results.items() if result})
    if faults > len(todo) / 2:
        sys.exit("Most packages were not tested.")


if __name__ == "__main__":
    main()
