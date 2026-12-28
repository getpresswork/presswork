//! The punctuation at the margins, which stays as in Typst 0.15.1 (D409).
//!
//! If a test fails after a change to a new Typst version, do not change the expected values.
//! Add a patch that gives back the behavior of 0.15.1.

use std::sync::Arc;

use presswork_typst::{Datetime, Fonts, PagedDocument, World, compile, proof_pages};
use typst::layout::{Frame, FrameItem, Point};

const MARGIN: f64 = 40.0;
const PAGE: f64 = 200.0;

/// The part of each mark, in percent of its width, that is outside the margin at the end of a line.
const AT_THE_END: [(char, i32); 24] = [
    ('.', 80),
    (',', 80),
    (';', 30),
    (':', 30),
    ('-', 55),
    ('–', 20),
    ('—', 20),
    ('”', 0),
    ('’', 0),
    ('“', 0),
    ('‘', 0),
    ('»', 0),
    ('›', 0),
    ('«', 0),
    ('‹', 0),
    ('"', 0),
    ('\'', 0),
    ('!', 0),
    ('?', 0),
    (')', 0),
    (']', 0),
    ('…', 0),
    ('*', 0),
    ('n', 0),
];

const AT_THE_START: [char; 17] = [
    '“', '‘', '„', '‚', '”', '’', '«', '‹', '»', '›', '"', '\'', '(', '[', '–', '—', 'n',
];

fn document(text: &str) -> Option<PagedDocument> {
    let today = Datetime::from_ymd(2026, 12, 28);
    let mut world = World::new(Arc::new(Fonts::embedded()), today);
    world.set_main_text(text);
    compile(&world).document
}

/// The start and the end of the only line, and the widths of its first and last glyphs.
#[derive(Debug, Default)]
struct Ends {
    start: f64,
    end: f64,
    first: f64,
    last: f64,
}

fn ends(frame: &Frame, offset: Point) -> Option<Ends> {
    frame.items().find_map(|(position, item)| {
        let at = offset + *position;
        match item {
            FrameItem::Group(group) => ends(&group.frame, at),
            FrameItem::Text(text) => Some(Ends {
                start: at.x.to_pt(),
                end: (at.x + text.width()).to_pt(),
                first: text.glyphs.first()?.x_advance.at(text.size).to_pt(),
                last: text.glyphs.last()?.x_advance.at(text.size).to_pt(),
            }),
            _ => None,
        }
    })
}

fn line(align: &str, words: &str) -> Option<Ends> {
    let document = document(&format!(
        "#set page(width: {PAGE}pt, height: 100pt, margin: {MARGIN}pt)\n\
         #set align({align})\n\
         #text({words:?})"
    ))?;
    ends(&document.pages().first()?.frame, Point::zero())
}

fn percent(part: f64, width: f64) -> Option<i32> {
    format!("{:.0}", 100.0 * part / width).parse().ok()
}

#[test]
fn each_mark_at_the_end_of_a_line_hangs_as_in_typst_0_15_1() {
    let found = AT_THE_END.map(|(mark, _)| {
        let line = line("right", &format!("nn{mark}")).unwrap();
        (
            mark,
            percent(line.end - (PAGE - MARGIN), line.last).unwrap(),
        )
    });

    assert_eq!(found, AT_THE_END);
}

#[test]
fn no_mark_at_the_start_of_a_line_hangs() {
    let found = AT_THE_START.map(|mark| {
        let line = line("left", &format!("{mark}nn")).unwrap();
        (mark, percent(MARGIN - line.start, line.first).unwrap())
    });

    assert_eq!(found, AT_THE_START.map(|mark| (mark, 0)));
}

/// The comma of the second word needs one point more than the width of the text.
#[test]
fn a_mark_that_hangs_does_not_change_the_line_breaks() {
    let words = "nnnn nnnn,";
    let line = line("left", words).unwrap();
    let width = line.end - line.start - 1.0;
    assert!(line.last * 0.8 > 1.0, "{line:?}");

    for justify in [false, true] {
        let document = document(&format!(
            "#set page(width: {width}pt, height: 100pt, margin: 0pt)\n\
             #set par(justify: {justify})\n\
             {words}"
        ))
        .unwrap();

        let text = &proof_pages(&document).unwrap()[0].text;
        let lines: Vec<&str> = text.lines().map(str::trim).collect();

        assert_eq!(lines, ["nnnn", "nnnn,"], "justify: {justify}");
    }
}
