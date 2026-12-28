"""Makes the test books: large and complicated, and the same in each run."""

import ast
import re
import tarfile
from pathlib import Path
from random import Random

import numpy as np
from PIL import Image

TYPST = Path(__file__).resolve().parent / "typst"
SEED = 1455
SECTIONS = 10
PARAGRAPHS = 22
PHOTOS = 20
CHARTS = 60
TABLES = 40
CODE = """```rust
/// Finds the first item of a sorted list that is not less than `key`.
fn lower_bound_{number}<T: Ord>(items: &[T], key: &T) -> usize {
    let (mut low, mut high) = (0, items.len());
    while low < high {
        let middle = low + (high - low) / 2;
        match items[middle].cmp(key) {
            std::cmp::Ordering::Less => low = middle + 1,
            _ => high = middle, // {words}
        }
    }
    low
}
```"""
EQUATIONS = (
    "integral_0^oo e^(-x^{k}) dif x = sum_(n=0)^oo (-1)^n / (n! ({k} n + 1))",
    "bold(A)_{k} = mat(a_11, a_12, dots.c, a_(1 n); a_21, a_22, dots.c, a_(2 n); "
    "dots.v, dots.v, dots.down, dots.v; a_(m 1), a_(m 2), dots.c, a_(m n))",
    'f_{k}(x) = cases(x^2 sin(1/x) &"if" x != 0, 0 &"if" x = 0)',
    "nabla times bold(E) &= - (partial bold(B)) / (partial t) \\ "
    "nabla dot bold(B) &= 0 \\ c^{k} &= 1 / sqrt(mu_0 epsilon_0)",
    'zeta({k}) = product_(p "prime") 1 / (1 - p^(-{k})) '
    "= 1 / Gamma({k}) integral_0^oo x^({k} - 1) / (e^x - 1) dif x",
    "lim_(n -> oo) (1 + {k}/n)^n = e^{k}",
)
SHORT_EQUATIONS = (
    "$x_{k} in RR^n$",
    "$alpha + beta <= {k}$",
    "$sqrt(n^2 + {k})$",
    "$hat(theta)_{k} -> theta$",
    "$sum_i p_i = 1$",
    "$O(n log n)$",
)
MAIN = """#import "template.typ": *
#show: book.with(title: "{title}", author: "Presswork")

{chapters}
#back-matter()
#bibliography("refs.bib", style: "ieee", title: "Bibliography")
#make-index()
"""


def read_sentences(archive):
    """Takes the documentation of the Python library from the archive of its source."""
    with tarfile.open(archive) as opened:
        members = {
            Path(member.name).name: member
            for member in opened.getmembers()
            if re.fullmatch(r"[^/]+/Lib/[^/]+\.py", member.name)
        }
        texts = [opened.extractfile(members[name]).read().decode() for name in sorted(members)]
    return [sentence for text in texts for sentence in sentences_of(text)]


def sentences_of(code):
    """Gives the sentences with six words or more from the documentation in a program."""
    documented = (ast.Module, ast.FunctionDef, ast.ClassDef)
    found = []
    for node in ast.walk(ast.parse(code)):
        if not isinstance(node, documented):
            continue
        for sentence in re.split(r"(?<=[.])\s+", ast.get_docstring(node) or ""):
            words = [word.lower() for word in re.findall(r"[A-Za-z]{1,14}", sentence)]
            if len(words) >= 6:
                found.append(words)
    return found


class Words:
    """Makes new sentences: each word has followed the word before it in a real sentence."""

    def __init__(self, sentences, random):
        self.random = random
        self.first = [words[0] for words in sentences]
        self.next = {}
        for words in sentences:
            for word, following in zip(words, words[1:]):
                self.next.setdefault(word, []).append(following)
        self.nouns = sorted(
            word for word, following in self.next.items() if len(word) > 6 and len(following) > 2
        )

    def sentence(self, length=None):
        length = length or self.random.randint(9, 24)
        words = [self.random.choice(self.first)]
        while len(words) < length:
            words.append(self.random.choice(self.next.get(words[-1]) or self.first))
        if length > 14:
            words[length // 2] += ","
        return words

    def line(self, length=None):
        return " ".join(self.sentence(length)).capitalize()

    def noun(self):
        return self.random.choice(self.nouns)

    def title(self):
        return " ".join(self.random.sample(self.nouns, self.random.randint(2, 4))).capitalize()

    def titles(self, count):
        return "(" + ", ".join(f'"{self.title()}"' for _ in range(count)) + ")"


class Handbook:
    """Writes one test book. A complex book has parts, four levels of headings, and
    figures with many elements."""

    def __init__(self, sentences, chapters, works=1500, citations=0.16, complex_figures=False):
        self.random = Random(SEED)
        self.words = Words(sentences, self.random)
        self.chapters = chapters
        self.works = works
        self.citations = citations
        self.complex = complex_figures
        self.number = 0
        self.labels = {"eq": [], "fig": [], "tbl": [], "thm": [], "sec": []}

    def write(self, folder, title="Test book"):
        for name in ("chapters", "figures", "data"):
            (folder / name).mkdir(parents=True)
        works = [self.work(number) for number in range(self.works)]
        write(folder / "refs.bib", "".join(works))
        for number in range(PHOTOS):
            self.photo().save(folder / "figures" / f"photo{number}.png")
        for number in range(CHARTS):
            write(folder / "figures" / f"chart{number}.svg", self.chart(number))
        for number in range(TABLES):
            write(folder / "data" / f"table{number}.csv", self.table())
        for number in range(self.chapters):
            write(folder / "chapters" / f"c{number:03}.typ", self.chapter(number))
        template = (TYPST / "handbook.typ").read_text(encoding="utf-8")
        if self.complex:
            template = template.replace("outline(depth: 2)", "outline(depth: 3)")
            template += (TYPST / "figures.typ").read_text(encoding="utf-8")
        write(folder / "template.typ", template)
        names = (f'#include "chapters/c{number:03}.typ"\n' for number in range(self.chapters))
        write(folder / "main.typ", MAIN.format(title=title, chapters="".join(names)))
        write(folder / "presswork.toml", f'[project]\nname = "{title}"\n')

    def work(self, number):
        """Gives one entry of the bibliography."""
        random, words = self.random, self.words
        authors = " and ".join(
            f"{words.noun().capitalize()}, {random.choice('ABCDEFGHJKLMRST')}."
            for _ in range(random.randint(1, 3))
        )
        kind = random.choice(["article", "book", "inproceedings"])
        details = {
            "article": f"journal={{{words.title()}}}, volume={{{random.randint(1, 90)}}}, "
            f"pages={{{random.randint(1, 400)}--{random.randint(401, 800)}}}",
            "book": f"publisher={{{words.title()}}}, address={{London}}",
            "inproceedings": f"booktitle={{Proceedings of {words.title()}}}, "
            f"pages={{{random.randint(1, 99)}--{random.randint(100, 200)}}}",
        }
        return (
            f"@{kind}{{ref{number},\n author={{{authors}}},\n title={{{words.title()}}},\n"
            f" year={{{random.randint(1890, 2025)}}},\n {details[kind]}\n}}\n"
        )

    def photo(self):
        start = self.random.random() * 9
        across, down = np.meshgrid(np.arange(480), np.arange(300))
        red = 127 + 127 * np.sin(across / 17 + start)
        green = 127 + 127 * np.cos(down / 23 + start)
        blue = across * down // 97 % 256
        return Image.fromarray(np.stack([red, green, blue], axis=2).astype(np.uint8))

    def chart(self, number):
        lines = "".join(
            f'<polyline fill="none" stroke="hsl({self.random.randint(0, 359)},60%,40%)" '
            f'stroke-width="1.5" points="{self.wave(line)}"/>'
            for line in range(6)
        )
        return (
            '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 400 200">'
            f'<rect width="400" height="200" fill="#f7f7f4"/>{lines}'
            f'<text x="8" y="16" font-size="12">Series {number}</text></svg>'
        )

    def wave(self, line):
        across = np.arange(0, 401, 4)
        lengths = np.array([self.random.uniform(18, 22) for _ in across])
        heights = 100 + 70 * np.sin(across / lengths + line) * np.exp(-across / 400)
        return " ".join(f"{x},{y:.1f}" for x, y in zip(across, heights))

    def table(self):
        random, words = self.random, self.words
        rows = ["Item,Count,Mean,Range,Note\n"]
        for _ in range(random.randint(6, 26)):
            rows.append(
                f"{words.noun()},{random.randint(1, 9999)},{random.random() * 100:.2f},"
                f"{random.randint(1, 40)}-{random.randint(41, 99)},{words.noun()} {words.noun()}\n"
            )
        return "".join(rows)

    def chapter(self, number):
        words, parts = self.words, ['#import "../template.typ": *\n\n']
        if self.complex and number % 3 == 0:
            parts.append(f"#part[{words.title()}]\n\n")
        parts.append(f"= {words.title()} <ch{number}>\n\n")
        parts.append(f"#epigraph[{words.line(14)}.][{words.noun().capitalize()}]\n\n")
        for section in range(SECTIONS):
            label = f"sec-{number}-{section}"
            self.labels["sec"].append(label)
            parts.append(f"== {words.title()} <{label}>\n\n")
            for place in range(PARAGRAPHS):
                parts += self.block(place)
        return "".join(parts)[:-1]

    def block(self, place):
        """Gives a paragraph and, after some of them, an equation, a figure, or a list."""
        self.number += 1
        chance = self.random.random()
        parts = [f"{mark} {self.words.title()}\n\n" for mark in self.headings(place)]
        parts.append(self.paragraph() + "\n\n")
        for limit, kind in (
            (0.32, self.equation),
            (0.42, self.figure),
            (0.47, self.table_figure),
            (0.57, self.theorem),
            (0.60, self.code),
            (0.625, lambda: self.list("+")),
            (0.65, lambda: self.list("-")),
        ):
            if chance < limit:
                return [*parts, kind() + "\n\n"]
        return parts

    def headings(self, place):
        if not self.complex:
            return ["==="] if place == 11 else []
        return ["==="] if place in (6, 14) else ["===="] if place in (9, 11, 17) else []

    def label(self, kind):
        name = f"{kind}{self.number}"
        self.labels[kind].append(name)
        return f"<{name}>"

    def formula(self, choices, least, most):
        text = self.random.choice(choices)
        return text.replace("{k}", str(self.random.randint(least, most)))

    def equation(self):
        label = self.label("eq")
        return f"$ {self.formula(EQUATIONS, 2, 40)} $ {label}"

    def figure(self):
        random, titles = self.random, self.words.titles
        bodies = [
            f'image("../figures/chart{random.randrange(CHARTS)}.svg", width: 80%)',
            f'image("../figures/photo{random.randrange(PHOTOS)}.png", width: 60%)',
            f"plot({random.randint(1, 9)}, {random.uniform(0.5, 3):.2f}, {self.number})",
        ]
        if self.complex:
            bodies += 2 * [
                f"panels({self.number}, {titles(4)})",
                f"network({random.randint(16, 30)}, {self.number}, {titles(12)})",
                f"heatmap({random.randint(8, 14)}, {random.randint(10, 16)}, {self.number})",
                f"flow({self.number}, {titles(random.randint(6, 12))})",
            ]
        body = random.choice(bodies)
        label = self.label("fig")
        placement = random.choice(["", "placement: auto, "])
        return f"#figure({body}, {placement}caption: [{self.words.line(10)}.]) {label}"

    def table_figure(self):
        label = self.label("tbl")
        body = f'data-table("data/table{self.random.randrange(TABLES)}.csv")'
        if self.complex:
            titles = self.words.titles(self.random.choice([9, 12, 15]))
            body = self.random.choice([body, f"grouped-table({self.number}, {titles})"])
        return f"#figure({body}, caption: [{self.words.title()}]) {label}"

    def theorem(self):
        label = self.label("thm")
        kind = self.random.choice(["theorem", "lemma", "definition"])
        title, words = self.words.title(), self.words.line(22)
        formula = self.formula(EQUATIONS[4:], 2, 9)
        theorem = f"#{kind}[{title}][{words} $ {formula} $] {label}"
        return f"{theorem}\n\n#proof[{self.paragraph()}]"

    def code(self):
        words = " ".join(self.words.sentence(6))
        return CODE.replace("{number}", str(self.number)).replace("{words}", words)

    def list(self, mark):
        return "\n".join(f"{mark} {self.words.line()}." for _ in range(self.random.randint(3, 6)))

    def paragraph(self):
        random, sentences = self.random, []
        for _ in range(random.randint(4, 9)):
            words = self.words.sentence()
            if random.random() < 0.30:
                formula = self.formula(SHORT_EQUATIONS, 2, 99)
                words[random.randrange(2, len(words) - 1)] = formula
            if random.random() < 0.12:
                place = random.randrange(1, len(words) - 1)
                words[place] = f"_{words[place].strip(',')}_"
            if random.random() < 0.10:
                place = random.randrange(1, len(words) - 1)
                words[place] = f'#idx("{self.words.noun()}") {words[place]}'
            words[0] = words[0].capitalize()
            text = " ".join(words)
            if random.random() < self.citations:
                text += f" @ref{random.randrange(self.works)}"
            if random.random() < 0.16 and any(self.labels.values()):
                text += f", as {self.reference()} shows"
            sentences.append(text + ".")
        if random.random() < 0.22:
            sentences[0] = f"{sentences[0][:-1]}#footnote[{self.words.line(12)}.]."
        return " ".join(sentences)

    def reference(self):
        """Refers to a near place, or to any place before this one."""
        labels = self.labels[
            self.random.choice([kind for kind in self.labels if self.labels[kind]])
        ]
        near = self.random.random() < 0.6
        return "@" + self.random.choice(labels[-12:] if near else labels)


def write(file, text):
    file.write_text(text, encoding="utf-8")
