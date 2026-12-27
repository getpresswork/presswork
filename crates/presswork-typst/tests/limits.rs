mod support;

use std::fmt::Write;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use presswork_typst::{Datetime, Fonts, World, analyze};
use support::{Numbers, memory_in_mib, show, slow_and_median};

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

const CHAPTERS: usize = 30;
const PARAGRAPHS: usize = 30;
const WORDS: usize = 95;
const EDITS: usize = 50;
const OPEN_LIMIT: Duration = Duration::from_secs(2);
const EDIT_LIMIT: Duration = Duration::from_millis(150);
const MEMORY_LIMIT: u64 = 768;
const HEAD: &str = "#set page(\"a5\", numbering: \"1\")\n\
                    #set par(justify: true, first-line-indent: 1em)\n\
                    #set text(lang: \"en\")\n\
                    #set heading(numbering: \"1.1\")\n\
                    #show heading.where(level: 1): it => { pagebreak(weak: true); it }\n\
                    #outline()\n";

fn book() -> String {
    let mut numbers = Numbers(1455);
    let mut text = HEAD.to_owned();
    for chapter in 1..=CHAPTERS {
        let _ = write!(text, "\n= Chapter {chapter}\n\n");
        for paragraph in 1..=PARAGRAPHS {
            if paragraph % 15 == 0 {
                let _ = write!(text, "== Section {paragraph}\n\n");
            }
            text.push_str(&numbers.words(WORDS));
            if paragraph % 10 == 0 {
                let _ = write!(text, "#footnote[{}]", numbers.word());
            }
            text.push_str(".\n\n");
        }
    }
    text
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
    let times: Vec<Duration> = (0..EDITS)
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
    let (edit, median) = slow_and_median(times);
    eprintln!("new preview after an edit: {edit:?}, median {median:?} (limit {EDIT_LIMIT:?})");

    let memory = memory_in_mib("VmHWM:");
    if let Some(memory) = memory {
        eprintln!("peak memory: {memory} MiB (limit {MEMORY_LIMIT} MiB)");
    }

    assert!(open <= OPEN_LIMIT, "the book opened in {open:?}");
    assert!(edit <= EDIT_LIMIT, "the new preview took {edit:?}");
    assert!(memory.is_none_or(|memory| memory <= MEMORY_LIMIT));
}
