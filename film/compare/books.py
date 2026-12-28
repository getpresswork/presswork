"""Makes the books and the example pages of the film."""

import re
import shutil
from pathlib import Path

from gibbon import write_gibbon
from handbook import Handbook, read_sentences

HERE = Path(__file__).resolve().parent
CANDLE = HERE.parent / "book"
TYPST = HERE / "typst"
PAGES = '[project]\nname = "{}"\n\n[[export]]\nname = "Pages"\noutput = "out/pages.pdf"\n'
CANDLE_PROJECT = PAGES.format("A Candle")
PRINTER = """[project]
name = "The Chemical History of a Candle"
main = "main.typ"

[[export]]
name = "Printer"
standards = ["x-4"]
icc-profile = "print/coated.icc"
output = "out/candle-printer.pdf"
"""
SUBJECTS = "= On Platinum\n#subjects["
TITLE_NOTE = "Delivered before the Royal Institution, on Friday, February 22, 1861."
RACE_CHAPTER = "c005.typ"
RACE_HEAD = """
= A Candle: The Flame <ch5>

== The study of natural philosophy <sec-5-0>

"""
RACE_TEXT = slice(2, 9)
REPLACED = 9000
# The names, the sizes, and the engines of the books that the measurement uses.
HANDBOOKS = {
    "handbook": {"chapters": 3},
    "complex": {"chapters": 9, "works": 400, "citations": 0.05, "complex_figures": True},
    "large": {"chapters": 12},
    "largest": {"chapters": 60},
}


def new(folder):
    shutil.rmtree(folder, ignore_errors=True)
    folder.parent.mkdir(parents=True, exist_ok=True)
    return folder


def replace(file, *changes):
    """Changes a file. Each old text must be in it exactly one time."""
    text = file.read_text(encoding="utf-8")
    for old, words in changes:
        if text.count(old) != 1:
            raise ValueError(f"{file} has {old!r} {text.count(old)} times")
        text = text.replace(old, words)
    file.write_text(text, encoding="utf-8")


def make_gibbon(source, folder):
    write_gibbon(source, TYPST / "gibbon.typ", new(folder))
    (folder / "presswork.toml").write_text(PAGES.format("Gibbon"), encoding="utf-8")
    return folder


def candle(folder, project=CANDLE_PROJECT):
    shutil.copytree(CANDLE, new(folder))
    (folder / "presswork.toml").write_text(project, encoding="utf-8")
    return folder


def make_engravings(folder):
    """The book of the first film, with figures that float and a list of its engravings."""
    candle(folder)
    figure = "supplement: [Fig.], caption: words"
    replace(folder / "design.typ", (figure, f"{figure}, placement: auto"))
    contents = "#outline(depth: 1)\n"
    engravings = "#outline(title: [Engravings], target: figure.where(kind: image))\n"
    replace(folder / "main.typ", (contents, contents + engravings))
    return folder


def make_title_note(folder):
    """The book of the first film, with the note of one chapter at its title."""
    candle(folder)
    file = folder / "chapters" / "platinum.typ"
    text = file.read_text(encoding="utf-8")
    start = text.index(SUBJECTS)
    end = text.index("\n", start + len(SUBJECTS))
    title = f"= On Platinum#footnote[{TITLE_NOTE}]"
    file.write_text(text[:start] + title + text[end:], encoding="utf-8")
    return folder


def make_printer(profile, folder):
    """The book of the first film, with an export profile for a printer."""
    candle(folder, PRINTER)
    (folder / "print").mkdir()
    shutil.copyfile(profile, folder / "print" / "coated.icc")
    return folder


def make_example(name, folder):
    """A page with text from Gibbon, and then a table or a list of contents."""
    new(folder).mkdir()
    shutil.copyfile(TYPST / f"{name}.typ", folder / "main.typ")
    (folder / "presswork.toml").write_text(PAGES.format("The emperors"), encoding="utf-8")
    return folder


def make_handbook(name, archive, folder):
    Handbook(read_sentences(archive), **HANDBOOKS[name]).write(new(folder))
    return folder


def make_race(archive, folder):
    """The largest test book. One chapter starts with the words of Michael Faraday, and
    one word of them is missing."""
    make_handbook("largest", archive, folder)
    file = folder / "chapters" / RACE_CHAPTER
    speech = (CANDLE / "chapters" / "1-the-flame.typ").read_text(encoding="utf-8")
    text = file.read_text(encoding="utf-8")
    file.write_text(race_chapter(text, speech), encoding="utf-8")
    return folder


def race_chapter(text, speech):
    """Puts the speech at the start of a chapter. The part that goes away moves to the end
    of the chapter, because other chapters refer to its labels."""
    works = iter(re.findall(r"@ref\d+", text))
    paragraphs = [without_notes(one) for one in speech.split("\n\n")[RACE_TEXT]]
    paragraphs = [cite(one, works) for one in paragraphs if not one.startswith("#")]
    paragraphs[0] = paragraphs[0].replace("no more open door", "no more door")
    title = text.index("\n= ")
    first = text.index("\n\n", text.index("\n== ", title) + 2)
    last = text.index("\n\n", first + REPLACED)
    start = text[:title] + RACE_HEAD + "\n\n".join(paragraphs)
    return f"{start}{text[last:].rstrip()}\n\n{text[first + 2 : last]}\n"


def without_notes(paragraph):
    return re.sub(r"#footnote\[.*?\](?=[\s.,])", "", paragraph.replace("\n", " "))


def cite(paragraph, works):
    """Puts a citation at the end of each third sentence."""
    sentences = re.split(r"(?<=[a-z])\. (?=[A-Z])", paragraph)
    last = len(sentences) - 1
    return ". ".join(
        f"{sentence} {next(works)}" if number % 3 == 1 and number < last else sentence
        for number, sentence in enumerate(sentences)
    )
