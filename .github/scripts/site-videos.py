"""Puts the training videos into the pages of the user guide on the website.

Each video has a data file that names a page and a heading. The video goes below that heading,
with its steps as text. A video without its heading is a fault."""

import html
import json
import re
import sys
from pathlib import Path


def figure(data, folder):
    """Gives the video for a page. The browser loads only its picture until a person starts it."""
    name, title = data["name"], html.escape(data["title"])
    steps = "".join(f"<li>{html.escape(words)}</li>" for _, words in data["steps"])
    return (
        f'\n<video controls preload="none" width="1920" height="1080" aria-label="{title}"'
        f' poster="{folder}/{name}.jpg" src="{folder}/{name}.mp4"></video>\n'
        f"<details><summary>The steps of the video “{title}”</summary><ol>{steps}</ol></details>\n"
    )


def with_video(page, heading, words):
    """Gives the page with the video below its heading."""
    found = re.search(rf'<h([1-6]) id="{re.escape(heading)}">.*?</h\1>', page, re.DOTALL)
    if not found:
        raise SystemExit(f"The page has no heading {heading}.")
    return page[: found.end()] + words + page[found.end() :]


def main(site, videos):
    for file in sorted(videos.glob("*.json")):
        data = json.loads(file.read_text(encoding="utf-8"))
        page, heading = data["guide"].split("#")
        place = site / "guide" / Path(page).with_suffix(".html")
        folder = "../" * (len(Path(page).parts)) + videos.relative_to(site).as_posix()
        text = with_video(place.read_text(encoding="utf-8"), heading, figure(data, folder))
        place.write_text(text, encoding="utf-8")
        print(f"The video {data['name']} is in {place}.")


if __name__ == "__main__":
    main(Path(sys.argv[1]), Path(sys.argv[2]))
