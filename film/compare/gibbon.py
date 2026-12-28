"""Makes a Typst book from the text of Edward Gibbon at Project Gutenberg."""

import html
import re

START = '<h2><a name="chap01.1">'
END = "*** END OF THE PROJECT GUTENBERG EBOOK"
SPECIAL = re.compile(r"([\\#$*_`<>@\[\]~])")
LINK = re.compile(r'<a\s+href="#linknote-([^"]+)"[^>]*>.*?</a>', re.S)
NOTE = re.compile(
    r'<a\s+name="linknote-([^"]+)"[^>]*>.*?</a>\s*</p>\s*((?:<p class="foot">.*?</p>\s*)+)', re.S
)
PARAGRAPH = re.compile(r"<p([^>]*)>(.*?)</p>", re.S)
CHAPTER = re.compile(r"<h2>(.*?)</h2>(.*?)(?=<h2>|$)", re.S)
LONG_TITLE = 110


def chapters_of(page):
    """Gives the title and the Typst text of each chapter."""
    page = page[page.index(START) : page.index(END)]
    notes = {name: note_of(paragraphs) for name, paragraphs in NOTE.findall(page)}
    page = re.sub(r'<p>\s*<a\s+name="linknote-[^"]+"[^>]*>.*?</a>\s*</p>', "", page, flags=re.S)
    page = re.sub(r'<p class="foot">.*?</p>', "", page, flags=re.S)
    chapters = {}
    for title, content in CHAPTER.findall(page):
        found = re.match(r"Chapter ([IVXL]+): (.*)", markup(title))
        if not found:
            continue
        name = re.sub(r"[\s.—-]*Part\s+[IVXL]+\.?\s*$", "", found[2]).strip(" .")
        chapter = chapters.setdefault(found[1], (name, []))
        for style, words in PARAGRAPH.findall(content):
            text = put_notes(markup(words), notes)
            short = len(text) < LONG_TITLE and "#footnote" not in text
            if text:
                chapter[1].append(f"== {text}" if "letter" in style and short else text)
    return list(chapters.values())


def note_of(paragraphs):
    """Gives the text of a footnote without its number and its brackets."""
    text = " ".join(re.findall(r'<p class="foot">(.*?)</p>', paragraphs, re.S))
    text = re.sub(r"^\s*\d+\w*\s*\(<a[^>]*>return</a>\)\s*(<br\s*/?>)?\s*", "", text)
    text = re.sub(r"\s*\\\]$", "", re.sub(r"^\\\[\s*", "", markup(text)))
    return re.sub(r"\x03[^\x04]*\x04", "", text)


def markup(text):
    """Changes HTML to Typst. The name of a footnote stays between two control characters."""
    text = re.sub(r"<br\s*/?>", " ", text)
    text = re.sub(r"<(i|em)[^>]*>", "\x01", text)
    text = re.sub(r"</(i|em)>", "\x02", text)
    names = LINK.findall(text)
    text = LINK.sub("\x03\x04", text)
    text = html.unescape(re.sub(r"<[^>]+>", "", text))
    text = SPECIAL.sub(r"\\\1", re.sub(r"\s+", " ", text).strip()).replace("//", "\\/\\/")
    text = text.replace("\x01", "#emph[").replace("\x02", "]")
    names = iter(names)
    return re.sub(r"\s*\x03\x04", lambda _: f"\x03{next(names)}\x04", text)


def put_notes(text, notes):
    """Puts each footnote at its first number. A second number of it goes away."""

    def note(found):
        words = notes.pop(found[1], None)
        return "" if words is None else f"#footnote[{words}]"

    return re.sub(r"\x03([^\x04]*)\x04", note, text)


def write_gibbon(source, design, folder):
    chapters = chapters_of(source.read_text(encoding="utf-8"))
    (folder / "chapters").mkdir(parents=True)
    main = design.read_text(encoding="utf-8") + "\n"
    for number, (title, paragraphs) in enumerate(chapters, 1):
        name = f"chapters/{number:02}.typ"
        text = "\n\n".join([f"= {title}", *paragraphs]) + "\n"
        (folder / name).write_text(text, encoding="utf-8")
        main += f'#include "{name}"\n'
    (folder / "main.typ").write_text(main, encoding="utf-8")
