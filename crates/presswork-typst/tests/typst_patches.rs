//! The behavior that the patches in `third-party/typst/patches` give to Typst.

use std::sync::Arc;

use presswork_typst::{
    Datetime, Fonts, PageLayout, PagedDocument, World, compile, page_sizes, proof_pages,
};

const NOTE_IN_NOTE: &str = "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
                            #set text(size: 10pt)\n\
                            #lorem(2) Reference#footnote[Entry #lorem(30)#footnote[#lorem(10)]]. \
                            #lorem(40)";

const LONG_NOTE_IN_NOTE: &str = "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
                                 #set text(size: 10pt)\n\
                                 #lorem(12) a#footnote[#lorem(30)#footnote[Inner #lorem(10)]]. \
                                 #lorem(40)";

const HEADING: &str = "#set page(width: 200pt, height: 160pt, margin: 20pt)\n\
    #set text(size: 10pt)\n\
    #lorem(22)\n\
    = Title\n\
    Reference#footnote[Entry #lorem(16)] #lorem(40)";

const WIDE_FIGURE: &str = "#set page(width: 300pt, height: 300pt, columns: 2)\n\
    #lorem(30)\n\
    #figure(\n\
    placement: top,\n\
    scope: \"parent\",\n\
    caption: [Reference#footnote[Entry]],\n\
    rect(width: 80%),\n\
    )\n\
    #lorem(80)";

const FLOATS: &str = "#set page(width: 100mm, height: 80mm, margin: 10mm, numbering: \"1\")\n\
    #set text(size: 10pt)\n\
    #outline(target: figure)\n\
    #pagebreak()\n\
    #lorem(60)\n\
    #figure(rect(height: 40mm), caption: [Alpha], placement: top)\n\
    #lorem(80)\n\
    #figure(rect(height: 40mm), caption: [Beta], placement: bottom)\n\
    #lorem(100)";

const STICKY_TABLE: &str = "#set page(width: 200pt, height: 160pt, margin: 10pt)\n\
    #set text(size: 10pt)\n\
    #show figure: set block(breakable: true)\n\
    = Title\n\
    #figure(\n\
      block(sticky: true, table(columns: 2, ..range(40).map(i => [cell #i]))),\n\
      caption: [Caption],\n\
    )";

const NOTE_IN_LAST_LINE: &str = "#set page(width: 200pt, height: 80pt, margin: 10pt)\n\
    #set text(size: 10pt)\n\
    One \\ Two \\ Three \\ Four#footnote[Entry]";

fn document_of(text: &str, layout: PageLayout) -> Option<PagedDocument> {
    let today = Datetime::from_ymd(2026, 12, 27);
    let mut world = World::new(Arc::new(Fonts::embedded()), today).with_page_layout(layout);
    world.set_main_text(text);
    compile(&world).document
}

fn document(text: &str) -> Option<PagedDocument> {
    document_of(text, PageLayout::Corrected)
}

fn pages(text: &str) -> Option<Vec<String>> {
    pages_of(text, PageLayout::Corrected)
}

fn pages_of(text: &str, layout: PageLayout) -> Option<Vec<String>> {
    let pages = proof_pages(&document_of(text, layout)?).ok()?;
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(pages.iter().map(|page| words(&page.text)).collect())
}

/// A heading and a table with its caption above, below some free space.
fn captioned_table(space: u32) -> String {
    format!(
        "#set page(width: 100mm, height: 80mm, margin: 10mm)\n\
         #set text(size: 10pt)\n\
         #set figure.caption(position: top)\n\
         #show figure: set block(breakable: true)\n\
         #v({space}pt)\n\
         = Title\n\
         #figure(\n\
           table(columns: 2, inset: 8pt, ..range(20).map(i => [cell #i])),\n\
           caption: [Caption],\n\
         )"
    )
}

fn outline(space: u32) -> String {
    format!(
        "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
         #set text(size: 10pt)\n\
         #block(height: {space}pt)[Start]\n\
         #outline()\n\
         #pagebreak()\n\
         = First chapter\n\
         = Second chapter"
    )
}

/// The page numbers in the list of figures on the first page. A word joiner is
/// before each of them.
fn listed_pages(pages: &[String]) -> Vec<usize> {
    pages[0]
        .split('\u{2060}')
        .skip(1)
        .filter_map(|part| part.split_whitespace().next()?.parse().ok())
        .collect()
}

fn page_of(pages: &[String], word: &str) -> Option<usize> {
    pages.iter().position(|page| page.contains(word))
}

#[test]
fn a_footnote_is_not_before_its_reference() {
    let pages = pages(NOTE_IN_NOTE).unwrap();

    assert_eq!(page_of(&pages, "Entry"), page_of(&pages, "Reference"));
}

#[test]
fn a_footnote_in_a_footnote_is_on_a_page_of_the_correct_size() {
    let document = document(LONG_NOTE_IN_NOTE).unwrap();

    assert!(
        page_sizes(&document, false)
            .iter()
            .all(|size| (size.height - 120.0).abs() < 0.1)
    );
}

#[test]
fn a_footnote_in_a_footnote_is_on_a_page() {
    assert!(page_of(&pages(LONG_NOTE_IN_NOTE).unwrap(), "Inner").is_some());
}

#[test]
fn a_heading_moves_with_the_paragraph_below_it() {
    let pages = pages(HEADING).unwrap();

    assert_eq!(page_of(&pages, "Title"), page_of(&pages, "Reference"));
}

#[test]
fn a_figure_across_the_columns_keeps_its_footnote() {
    let pages = pages(WIDE_FIGURE).unwrap();

    assert_eq!(page_of(&pages, "Entry"), page_of(&pages, "Reference"));
}

#[test]
fn a_table_keeps_all_rows_when_a_footnote_moves_its_page_break() {
    let text = "#set page(width: 160pt, height: 150pt, margin: 12pt)\n\
                #set text(size: 8pt)\n\
                #lorem(4)\n\
                #table(\n\
                  [One #lorem(12)],\n\
                  [Two],\n\
                  [Three #lorem(12)#footnote[#lorem(80)]],\n\
                  [Four #lorem(12)],\n\
                  [Five], [Six], [Seven], [Eight],\n\
                )";

    let text = pages(text).unwrap().join(" ");

    assert_eq!(
        text.matches("Lorem ipsum dolor sit amet, consectetur adipiscing elit, sed do")
            .count(),
        4
    );
}

#[test]
fn the_list_of_figures_gives_the_page_of_a_floating_figure() {
    let pages = pages(FLOATS).unwrap();

    let first = page_of(&pages, "Figure 1: Alpha").unwrap() + 1;
    let second = page_of(&pages, "Figure 2: Beta").unwrap() + 1;
    assert_eq!(first, 3);
    assert_eq!(listed_pages(&pages), [first, second]);
}

#[test]
fn a_reference_goes_to_the_place_of_a_floating_figure() {
    let text = "#set page(width: 200pt, height: 100pt, margin: 10pt)\n\
                #set text(size: 10pt)\n\
                #lorem(20)\n\
                #figure(rect(height: 40pt), caption: [Alpha], placement: top) <a>\n\
                #context [At #locate(<a>).page()]";

    let pages = pages(text).unwrap();

    let page = page_of(&pages, "Alpha").unwrap() + 1;
    assert_eq!(page, 2);
    assert!(pages.join(" ").contains(&format!("At {page}")));
}

#[test]
fn a_floating_figure_keeps_its_number() {
    let text = "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
                #set text(size: 10pt)\n\
                #lorem(16)\n\
                #figure(rect(height: 60pt), caption: [Alpha], placement: top)\n\
                #figure([x], caption: [Beta])";

    let pages = pages(text).unwrap();

    assert!(page_of(&pages, "Beta") < page_of(&pages, "Alpha"));
    assert!(page_of(&pages, "Figure 1: Alpha").is_some());
    assert!(page_of(&pages, "Figure 2: Beta").is_some());
}

#[test]
fn a_heading_and_a_caption_move_with_the_table_below_them() {
    for space in 126..=153 {
        let pages = pages(&captioned_table(space)).unwrap();

        let table = page_of(&pages, "cell 0");
        assert_eq!(page_of(&pages, "Title"), table, "{space} pt");
        assert_eq!(page_of(&pages, "Caption"), table, "{space} pt");
    }
}

#[test]
fn a_heading_stays_before_a_long_table_that_sticks_to_its_caption() {
    let pages = pages(STICKY_TABLE).unwrap();

    assert_eq!(page_of(&pages, "Title"), Some(0));
    assert_eq!(page_of(&pages, "cell 0"), Some(0));
}

#[test]
fn the_title_of_an_outline_moves_with_its_first_entry() {
    for space in 60..=85 {
        let pages = pages(&outline(space)).unwrap();

        assert_eq!(
            page_of(&pages, "Contents"),
            page_of(&pages, "First chapter"),
            "{space} pt"
        );
    }
}

#[test]
fn the_last_line_of_a_paragraph_is_not_alone_because_of_its_footnote() {
    let pages = pages(NOTE_IN_LAST_LINE).unwrap();

    assert_eq!(page_of(&pages, "Three"), page_of(&pages, "Four"));
    assert_eq!(page_of(&pages, "Entry"), page_of(&pages, "Four"));
}

/// The expected values come from the program of the official release 0.15.1.
#[test]
fn the_official_layout_has_the_pages_of_the_official_release() {
    let places = |text, words: [&str; 2]| {
        let pages = pages_of(text, PageLayout::Official).unwrap();
        words.map(|word| page_of(&pages, word))
    };

    assert_eq!(
        places(NOTE_IN_NOTE, ["Entry", "Reference"]),
        [Some(0), Some(1)]
    );
    assert_eq!(places(HEADING, ["Title", "Reference"]), [Some(0), Some(1)]);
    assert_eq!(places(WIDE_FIGURE, ["Reference", "Entry"]), [Some(0), None]);
    assert_eq!(places(LONG_NOTE_IN_NOTE, ["Inner", "Entry"]), [None, None]);
    let document = document_of(LONG_NOTE_IN_NOTE, PageLayout::Official).unwrap();
    let heights: Vec<String> = page_sizes(&document, false)
        .iter()
        .map(|size| format!("{:.0}", size.height))
        .collect();
    assert_eq!(heights, ["180", "120"]);
}
