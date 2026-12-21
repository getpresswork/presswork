use std::fmt::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presswork_typst::{
    Datetime, Fonts, Output, PagedDocument, World, analyze, page_sizes, render_page,
};

const CHAPTERS: usize = 30;
const PARAGRAPHS: usize = 30;
const WORDS: usize = 95;
const EDITS: usize = 20;
const OPEN_LIMIT: Duration = Duration::from_secs(2);
const EDIT_LIMIT: Duration = Duration::from_millis(150);
const MEMORY_LIMIT: u64 = 1024;
const SYLLABLES: [&str; 16] = [
    "pa", "per", "ink", "ma", "ter", "fo", "lio", "ble", "ra", "ton", "se", "ver", "li", "na",
    "dor", "mi",
];
const HEAD: &str = "#set page(\"a5\", numbering: \"1\")\n\
                    #set par(justify: true, first-line-indent: 1em)\n\
                    #set text(lang: \"en\")\n\
                    #set heading(numbering: \"1.1\")\n\
                    #show heading.where(level: 1): it => { pagebreak(weak: true); it }\n\
                    #outline()\n";

struct Numbers(u64);

impl Numbers {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(self.0 >> 33).unwrap_or(0)
    }

    fn word(&mut self) -> String {
        let count = 1 + self.next() % 4;
        (0..count)
            .map(|_| SYLLABLES[self.next() % SYLLABLES.len()])
            .collect()
    }

    fn paragraph(&mut self) -> String {
        let words: Vec<String> = (0..WORDS).map(|_| self.word()).collect();
        words.join(" ")
    }
}

fn book() -> String {
    let mut numbers = Numbers(1455);
    let mut text = HEAD.to_owned();
    for chapter in 1..=CHAPTERS {
        let _ = write!(text, "\n= Chapter {chapter}\n\n");
        for paragraph in 1..=PARAGRAPHS {
            if paragraph % 15 == 0 {
                let _ = write!(text, "== Section {paragraph}\n\n");
            }
            text.push_str(&numbers.paragraph());
            if paragraph % 10 == 0 {
                let _ = write!(text, "#footnote[{}]", numbers.word());
            }
            text.push_str(".\n\n");
        }
    }
    text
}

fn document(output: &Output) -> Option<&PagedDocument> {
    output.analysis.as_ref()?.shared_document().map(Arc::as_ref)
}

fn show(output: &Output, first: usize) -> usize {
    let Some(document) = document(output) else {
        return 0;
    };
    for index in first..first + 2 {
        let _ = render_page(document, index, 2.0, false);
    }
    page_sizes(document, false).len()
}

fn memory_in_mib(name: &str) -> Option<u64> {
    let status = std::fs::read_to_string("/proc/self/status").ok()?;
    let line = status.lines().find(|line| line.starts_with(name))?;
    let kib: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    Some(kib / 1024)
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn a_book_of_three_hundred_pages_opens_and_changes_fast() {
    let mut text = book();

    let start = Instant::now();
    let today = Datetime::from_ymd(2026, 11, 15);
    let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), today));
    let mut output = analyze(&world, &text);
    let pages = show(&output, 0);
    let open = start.elapsed();
    eprintln!("open a book of {pages} pages: {open:?} (limit {OPEN_LIMIT:?})");
    assert!(output.diagnostics.is_empty(), "{:?}", output.diagnostics);
    assert!((300..330).contains(&pages), "the book has {pages} pages");
    let opened = memory_in_mib("VmRSS:").unwrap_or(0);
    eprintln!("memory with the book open: {opened} MiB (no limit)");

    let middle = text[..text.len() / 2].rfind(' ').unwrap();
    let mut numbers = Numbers(1922);
    let mut times: Vec<Duration> = (0..EDITS)
        .map(|edit| {
            text.insert_str(middle, &format!(" {}", numbers.word()));
            let start = Instant::now();
            output = analyze(&world, &text);
            assert!(show(&output, pages / 2) >= 300);
            let time = start.elapsed();
            let memory = memory_in_mib("VmRSS:").unwrap_or(0);
            eprintln!("edit {edit}: {time:?}, memory {memory} MiB (no limit)");
            time
        })
        .collect();
    times.sort();
    let edit = times[times.len() * 9 / 10];
    eprintln!(
        "new preview after an edit: {edit:?}, median {:?} (limit {EDIT_LIMIT:?})",
        times[times.len() / 2]
    );

    let memory = memory_in_mib("VmHWM:");
    if let Some(memory) = memory {
        eprintln!("peak memory: {memory} MiB (limit {MEMORY_LIMIT} MiB)");
    }

    assert!(open <= OPEN_LIMIT, "the book opened in {open:?}");
    assert!(edit <= EDIT_LIMIT, "the new preview took {edit:?}");
    assert!(memory.is_none_or(|memory| memory <= MEMORY_LIMIT));
}
