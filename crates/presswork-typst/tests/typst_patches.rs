//! The behavior that the patches in `third-party/typst/patches` give to Typst.

use std::sync::Arc;

use presswork_typst::{
    Datetime, ExportSettings, Fonts, Format, PageLayout, PagedDocument, World, compile, export,
    page_sizes, proof_pages,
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

const LONG_NOTE: &str = "#set page(width: 200pt, height: 200pt, margin: 10pt)\n\
    #set text(size: 10pt)\n\
    Line 0#footnote(range(40).map(i => [Entry #i.]).join(linebreak()))\n\
    #for i in range(1, 30) [\\ Line #i.]";

const NOTE_IN_LONG_NOTE: &str = "#set page(width: 200pt, height: 200pt, margin: 10pt)\n\
    #set text(size: 10pt)\n\
    Line 0#footnote[\n\
      #for i in range(20) [Entry #i. \\ ]\n\
      Reference#footnote[Inner]\n\
    ]\n\
    #for i in range(1, 30) [\\ Line #i.]";

const NOTES_IN_TITLES: &str = "#set page(width: 300pt, height: 200pt, margin: 20pt)\n\
    #set footnote(numbering: \"[1]\")\n\
    #outline()\n\
    #outline(title: none, target: figure)\n\
    #pagebreak()\n\
    = Chapter#footnote[Entry in a heading]\n\
    #figure(rect(), caption: [Picture#footnote[Entry in a caption]])\n\
    Text#footnote[Entry in the text]";

fn world(text: &str) -> World {
    let today = Datetime::from_ymd(2026, 12, 27);
    let mut world = World::new(Arc::new(Fonts::embedded()), today);
    world.set_main_text(text);
    world
}

fn document_of(text: &str, layout: PageLayout) -> Option<PagedDocument> {
    compile(&world(text).with_page_layout(layout)).document
}

fn messages(text: &str) -> Vec<String> {
    let problems = compile(&world(text)).diagnostics;
    problems
        .into_iter()
        .map(|problem| problem.message)
        .collect()
}

fn pdf_size(text: &str) -> Result<usize, String> {
    let settings = ExportSettings {
        format: Format::Pdf,
        standards: Vec::new(),
        print_profile: None,
        pixel_per_pt: 1.0,
        date: None,
        pages: None,
    };
    let document = document(text).ok_or("the text has an error")?;
    let files = export(&document, &settings).map_err(|error| error.to_string())?;
    Ok(files.concat().len())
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

/// A heading, the two lines of a title, and a list, below some free space.
fn titled_list(space: u32) -> String {
    format!(
        "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
         #set text(size: 10pt)\n\
         #block(height: {space}pt)[Start]\n\
         = Education\n\
         #block(sticky: true)[University \\ Degree]\n\
         - First\n\
         - Second"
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
fn a_title_of_two_lines_stays_with_the_text_below_it() {
    for space in 0..90 {
        let pages = pages(&titled_list(space)).unwrap();

        let first = page_of(&pages, "First");
        for word in ["Education", "University", "Degree"] {
            assert_eq!(page_of(&pages, word), first, "{word} at {space}");
        }
    }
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

#[test]
fn each_page_has_three_lines_of_text_above_a_long_footnote() {
    let pages = pages(LONG_NOTE).unwrap();

    let last = page_of(&pages, "Entry 39.").unwrap();
    assert!(last > 0);
    for page in &pages[..=last] {
        assert!(page.matches("Line").count() >= 3, "{page}");
    }
}

#[test]
fn a_long_footnote_keeps_all_its_lines_in_the_correct_sequence() {
    let text = pages(LONG_NOTE).unwrap().join(" ");

    let entries: Vec<usize> = text
        .split("Entry ")
        .skip(1)
        .filter_map(|rest| rest.split('.').next()?.parse().ok())
        .collect();
    assert_eq!(entries, (0..40).collect::<Vec<_>>());
}

#[test]
fn a_footnote_in_the_rest_of_a_footnote_is_on_the_page_of_its_reference() {
    let pages = pages(NOTE_IN_LONG_NOTE).unwrap();

    assert_ne!(page_of(&pages, "Reference"), Some(0));
    assert_eq!(page_of(&pages, "Inner"), page_of(&pages, "Reference"));
}

#[test]
fn a_footnote_keeps_its_text_on_pages_that_are_too_small_for_it() {
    for height in (14..=50).step_by(4) {
        let text = format!(
            "#set page(width: 90pt, height: {height}pt, margin: 5pt)\n\
             #set text(size: 7pt)\n\
             Reference#footnote(range(40).map(i => [word#i.]).join(\" \")) More text"
        );
        let text = pages(&text).unwrap().join(" ");

        let words = (0..40).filter(|i| text.contains(&format!("word{i}.")));
        assert_eq!(words.count(), 40, "{height} pt");
    }
}

#[test]
fn an_outline_does_not_have_the_footnotes_of_the_titles() {
    let pages = pages(NOTES_IN_TITLES).unwrap();

    assert!(pages[0].contains("Chapter"));
    assert!(pages[0].contains("Picture"));
    assert!(!pages[0].contains("Entry"), "{}", pages[0]);
}

#[test]
fn an_outline_does_not_change_the_numbers_of_the_footnotes() {
    let pages = pages(NOTES_IN_TITLES).unwrap();

    assert!(!pages[0].contains('['), "{}", pages[0]);
    assert!(pages[1].contains("Text [3]"), "{}", pages[1]);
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
    assert_eq!(
        places(LONG_NOTE, ["Line 1.", "Entry 39."]),
        [Some(2), Some(2)]
    );
    assert_eq!(
        places(NOTES_IN_TITLES, ["Chapter", "Entry in a heading"]),
        [Some(0), Some(0)]
    );
    let document = document_of(LONG_NOTE_IN_NOTE, PageLayout::Official).unwrap();
    let heights: Vec<String> = page_sizes(&document, false)
        .iter()
        .map(|size| format!("{:.0}", size.height))
        .collect();
    assert_eq!(heights, ["180", "120"]);
}

/// A gray JPEG with 144 by 72 pixels and 144 pixels per inch. It has no Huffman tables,
/// so no program can decode its pixels.
fn photo_without_pixels() -> Vec<u8> {
    let start = [0xff, 0xd8];
    let density = *b"\xff\xe0\0\x10JFIF\0\x01\x01\x01\0\x90\0\x90\0\0";
    let quantization = [&[0xff, 0xdb, 0, 67, 0][..], &[16; 64]].concat();
    let size = [0xff, 0xc0, 0, 11, 8, 0, 72, 0, 144, 1, 1, 0x11, 0];
    let pixels = [0xff, 0xda, 0, 8, 1, 1, 0, 0, 63, 0, 0x28, 0xaf, 0xff, 0xd9];
    [&start[..], &density, &quantization, &size, &pixels].concat()
}

#[test]
fn a_photo_gets_its_place_from_its_header() {
    let photo = format!("{:?}", photo_without_pixels()).replace(['[', ']'], "");
    let text = format!(
        "#set page(width: auto, height: auto, margin: 0pt)\n\
         #image(bytes(({photo})), format: \"jpg\")"
    );

    let size = page_sizes(&document(&text).unwrap(), false)[0];

    assert_eq!((size.width.round(), size.height.round()), (72.0, 36.0));
}

#[test]
fn a_link_with_the_first_part_of_a_divided_word_has_a_pdf() {
    let text = "#set text(hyphenate: true)\n\
                #block(width: 0.9cm)[#link(\"https://example.org\")[test]ing]";

    assert!(pdf_size(text).unwrap() > 0);
}

#[test]
fn a_repeated_hyphen_after_a_link_has_a_pdf() {
    let text = "#set text(lang: \"cs\", hyphenate: true)\n\
                #block(width: 0.9cm)[#link(\"https://example.org\")[test-]ing]";

    assert!(pdf_size(text).unwrap() > 0);
}

#[test]
fn a_link_in_a_link_across_two_paragraphs_has_a_pdf() {
    let text = "This #link(\"https://example.org\")[is a link\n\
                #link(\"https://example.com\")[ with two paragraphs.\n\n\
                Thanks for the] attention.] Okay.";

    assert!(pdf_size(text).unwrap() > 0);
}

#[test]
fn a_math_show_rule_without_an_end_is_an_error() {
    let text = "#show math.equation: it => { show rect: it; it }\n$ cancel(std.rect()) $";

    assert_eq!(messages(text), ["maximum show rule depth exceeded"]);
}

#[test]
fn a_file_that_evaluates_itself_is_an_error() {
    let text = "#eval(\"import \\\"main.typ\\\"\")";

    assert_eq!(messages(text), ["cyclic import"]);
}
