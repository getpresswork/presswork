"""Print the news of the newest version as a part of the front page of the site.

Usage: python3 site-news.py NEWS_FILE
"""

import sys
import tomllib
from datetime import date
from html import escape
from pathlib import Path

CHANGES = "https://github.com/getpresswork/presswork/blob/main/CHANGELOG.md"


def number(version: str) -> str:
    """Return a version in the form of the app, for example "1.0 alpha 5"."""
    numbers, _, stage = version.partition("-")
    return " ".join([numbers.removesuffix(".0"), *stage.split(".")]).strip()


def section(release: dict) -> str:
    """Return the section with the news of a version."""
    day = date.fromisoformat(release["date"])
    items = "\n".join(
        f"                    <div><dt>{escape(news['title'])}</dt><dd>{escape(news['text'])}</dd></div>"
        for news in release["news"]
    )
    return f"""    <section id="news">
        <div class="wrap">
            <img class="plate" src="images/news.png" width="1480" height="370" alt="An engraving of a typesetter at the type cases, from the Encyclopédie of Diderot.">
            <div class="news">
                <div>
                    <h2>New in {escape(number(release["version"]))}</h2>
                    <p><time datetime="{day}">{day:%B} {day.day}, {day.year}</time></p>
                    <p><a href="{CHANGES}">All changes</a></p>
                </div>
                <dl>
{items}
                </dl>
            </div>
        </div>
    </section>"""


if __name__ == "__main__":
    print(section(tomllib.loads(Path(sys.argv[1]).read_text(encoding="utf-8"))["release"][0]))
