mod support;

use std::fmt::Write as _;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presswork_project::{ExportFormat, ExportProfile, TypesetSettings};
use presswork_typst::{Datetime, Fonts, Output, World, analyze};
use support::{Numbers, memory_in_mib, show, slow_and_median};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const TEMPLATE: &str = include_str!("complicated_book/template.typ");
const CHAPTERS: usize = 3;
const SECTIONS: usize = 10;
const PARAGRAPHS: usize = 29;
const WORKS: usize = 300;
const EDITS: usize = 30;
const TITLES: usize = 10;
const OPEN_LIMIT: Duration = Duration::from_secs(5);
const EDIT_LIMIT: Duration = Duration::from_millis(500);
const TITLE_LIMIT: Duration = Duration::from_secs(2);
const STRUCTURE_LIMIT: Duration = Duration::from_millis(50);
const CHECKS_LIMIT: Duration = Duration::from_secs(1);
const MEMORY_LIMIT: u64 = 768;
const EQUATIONS: [&str; 4] = [
    "integral_0^oo e^(-x^2) dif x = sum_(n=0)^oo (-1)^n / (n! (2 n + 1))",
    "bold(A) = mat(a_11, dots.c, a_(1 n); dots.v, dots.down, dots.v; a_(m 1), dots.c, a_(m n))",
    "f(x) = cases(x^2 sin(1/x) &\"if\" x != 0, 0 &\"if\" x = 0)",
    "nabla times bold(E) &= - (partial bold(B)) / (partial t) \\ nabla dot bold(B) &= 0",
];
const CODE: &str = "```rust\nfn middle(low: usize, high: usize) -> usize {\n    \
                    // The sum of the two can be too large.\n    low + (high - low) / 2\n}\n```\n\n";
const CHART: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" viewBox=\"0 0 400 200\">\
                     <rect width=\"400\" height=\"200\" fill=\"#f7f7f4\"/>\
                     <path d=\"M0 100 Q100 0 200 100 T400 100\" fill=\"none\" stroke=\"#335577\"/>\
                     </svg>";

struct Writer {
    numbers: Numbers,
    labels: usize,
}

impl Writer {
    fn one_in(&mut self, count: usize) -> bool {
        self.numbers.next().is_multiple_of(count)
    }

    fn label(&mut self) -> String {
        self.labels += 1;
        format!("<item-{}>", self.labels)
    }

    fn sentence(&mut self) -> String {
        let mut text = self.numbers.words(9);
        if self.one_in(3) {
            let _ = write!(text, " $x_{} in RR^n$", self.labels);
        }
        if self.one_in(8) {
            let _ = write!(text, " #entry(\"{}\")", self.numbers.word());
        }
        text.push(' ');
        text.push_str(&self.numbers.words(5));
        if self.one_in(6) {
            let _ = write!(text, " @work-{}", self.numbers.next() % WORKS);
        }
        if self.labels > 0 && self.one_in(6) {
            let _ = write!(text, " @item-{}", 1 + self.numbers.next() % self.labels);
        }
        if self.one_in(30) {
            let _ = write!(text, "#footnote[{}.]", self.numbers.words(12));
        }
        text + ". "
    }

    fn paragraph(&mut self) -> String {
        let text: String = (0..6).map(|_| self.sentence()).collect();
        text + "\n\n"
    }

    fn item(&mut self) -> String {
        let kind = self.numbers.next() % 20;
        let name = self.numbers.words(3);
        match kind {
            0..=5 => {
                let equation = EQUATIONS[self.numbers.next() % EQUATIONS.len()];
                format!("$ {equation} $ {}\n\n", self.label())
            }
            6 => {
                let (waves, seed) = (1 + self.numbers.next() % 9, self.labels);
                let label = self.label();
                format!("#figure(plot({waves}, {seed}), caption: [{name}]) {label}\n\n")
            }
            7 => format!(
                "#figure(image(\"../chart.svg\", width: 80%), placement: auto, caption: [{name}]) {}\n\n",
                self.label()
            ),
            8 => format!(
                "#figure(results(\"results.csv\"), caption: [{name}]) {}\n\n",
                self.label()
            ),
            9 | 10 => {
                let words = self.numbers.words(20);
                format!("#theorem[{name}][{words}] {}\n\n", self.label())
            }
            11 => CODE.to_owned(),
            12 => {
                (0..4)
                    .map(|_| format!("+ {}\n", self.numbers.words(12)))
                    .collect::<Vec<_>>()
                    .concat()
                    + "\n"
            }
            _ => String::new(),
        }
    }

    fn chapter(&mut self) -> String {
        let title = self.numbers.words(3);
        let mut text = format!("#import \"../template.typ\": *\n\n= {title}\n\n");
        for _ in 0..SECTIONS {
            let _ = write!(text, "== {}\n\n", self.numbers.words(3));
            for _ in 0..PARAGRAPHS {
                text.push_str(&self.paragraph());
                text.push_str(&self.item());
            }
        }
        text
    }

    fn works(&mut self) -> String {
        (0..WORKS).fold(String::new(), |mut text, work| {
            let (author, title) = (self.numbers.word(), self.numbers.words(4));
            let _ = writeln!(
                text,
                "@book{{work-{work}, author={{{author}, A.}}, title={{{title}}}, \
                 publisher={{{author}}}, year={{{}}}}}",
                1900 + work % 120
            );
            text
        })
    }

    fn results(&mut self) -> String {
        let rows = (0..18).map(|_| {
            let (item, count, note) = (
                self.numbers.word(),
                self.numbers.next() % 9999,
                self.numbers.words(3),
            );
            format!("{item},{count},{}.5,{note}\n", count / 7)
        });
        "Item,Count,Mean,Note\n".to_owned() + &rows.collect::<Vec<_>>().concat()
    }
}

fn write_book(folder: &Path) -> io::Result<(String, Vec<PathBuf>)> {
    let mut writer = Writer {
        numbers: Numbers(1455),
        labels: 0,
    };
    let mut main = "#import \"template.typ\": *\n#show: book\n".to_owned();
    fs::create_dir(folder.join("chapters"))?;
    let names: Vec<String> = (1..=CHAPTERS)
        .map(|chapter| format!("chapters/{chapter}.typ"))
        .collect();
    for name in &names {
        fs::write(folder.join(name), writer.chapter())?;
        let _ = writeln!(main, "#include \"{name}\"");
    }
    main.push_str("#bibliography(\"works.bib\", style: \"ieee\")\n= Index\n#index()\n");
    for (name, text) in [
        ("template.typ", TEMPLATE.to_owned()),
        ("works.bib", writer.works()),
        ("results.csv", writer.results()),
        ("chart.svg", CHART.to_owned()),
        ("main.typ", main.clone()),
    ] {
        fs::write(folder.join(name), text)?;
    }
    Ok((main, names.into_iter().map(PathBuf::from).collect()))
}

fn structure_and_checks(output: &Output) -> Option<(Duration, Duration)> {
    let analysis = output.analysis.as_ref()?;
    let start = Instant::now();
    let headings = analysis.outline().len();
    let figures = analysis.figures().len();
    let structure = start.elapsed();
    assert!(headings > CHAPTERS * SECTIONS && figures > 0);

    let settings = TypesetSettings::default();
    let start = Instant::now();
    let problems = analysis.quality(&settings).len();
    let _ = analysis.baseline_grid(&settings);
    let words = analysis.words().total();
    let _ = output.preflight_profiles(&[ExportProfile::named("PDF", ExportFormat::Pdf)]);
    let checks = start.elapsed();
    assert!(problems > 0 && words > 50_000, "{problems}, {words}");
    Some((structure, checks))
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn a_complicated_book_of_three_hundred_pages_opens_and_changes_fast() {
    let folder = tempfile::tempdir().unwrap();
    let (main, chapters) = write_book(folder.path()).unwrap();

    let start = Instant::now();
    let world = Mutex::new(World::open(
        Arc::new(Fonts::embedded()),
        Datetime::from_ymd(2026, 12, 26),
        folder.path().to_path_buf(),
        Path::new("main.typ"),
    ));
    let mut output = analyze(&world, &main);
    let pages = show(&output, 0);
    let open = start.elapsed();
    eprintln!("open a complicated book of {pages} pages: {open:?} (limit {OPEN_LIMIT:?})");
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    assert!((290..330).contains(&pages), "the book has {pages} pages");

    let (structure, checks) = structure_and_checks(&output).unwrap();
    eprintln!("structure of the book: {structure:?} (limit {STRUCTURE_LIMIT:?})");
    eprintln!("checks of the book: {checks:?} (limit {CHECKS_LIMIT:?})");

    let path = &chapters[CHAPTERS / 2];
    let mut text = fs::read_to_string(folder.path().join(path)).unwrap();
    let middle = text[..text.len() / 2].rfind(". ").unwrap();
    let title = text.find("\n== ").unwrap() + "\n==".len();
    let mut numbers = Numbers(1922);
    let mut change = |at: usize, count: usize| {
        let times = (0..count).map(|_| {
            text.insert_str(at, &format!(" {}", numbers.word()));
            let start = Instant::now();
            world.lock().unwrap().set_text(path, &text);
            output = analyze(&world, &main);
            assert!(show(&output, pages / 2) >= 290);
            start.elapsed()
        });
        slow_and_median(times.collect())
    };
    let (edit, median) = change(middle, EDITS);
    eprintln!(
        "new preview of it after an edit: {edit:?}, median {median:?} (limit {EDIT_LIMIT:?})"
    );
    let (new_title, median) = change(title, TITLES);
    eprintln!(
        "new preview of it after a new title: {new_title:?}, median {median:?} (limit {TITLE_LIMIT:?})"
    );

    let memory = memory_in_mib("VmHWM:");
    if let Some(memory) = memory {
        eprintln!("peak memory of it: {memory} MiB (limit {MEMORY_LIMIT} MiB)");
    }

    assert!(open <= OPEN_LIMIT, "the book opened in {open:?}");
    assert!(
        structure <= STRUCTURE_LIMIT,
        "the structure took {structure:?}"
    );
    assert!(checks <= CHECKS_LIMIT, "the checks took {checks:?}");
    assert!(edit <= EDIT_LIMIT, "the new preview took {edit:?}");
    assert!(new_title <= TITLE_LIMIT, "the new title took {new_title:?}");
    assert!(memory.is_none_or(|memory| memory <= MEMORY_LIMIT));
}
