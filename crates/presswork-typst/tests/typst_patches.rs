//! The behavior that the patches in `third-party/typst/patches` give to Typst.

use std::sync::Arc;

use presswork_typst::{Datetime, Fonts, PagedDocument, World, compile, page_sizes, proof_pages};

const SMALL_PAGE: &str = "#set page(width: 200pt, height: 120pt, margin: 10pt)\n\
                          #set text(size: 10pt)\n";

fn document(text: &str) -> Option<PagedDocument> {
    let today = Datetime::from_ymd(2026, 12, 27);
    let mut world = World::new(Arc::new(Fonts::embedded()), today);
    world.set_main_text(text);
    compile(&world).document
}

fn pages(text: &str) -> Option<Vec<String>> {
    let pages = proof_pages(&document(text)?).ok()?;
    let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");
    Some(pages.iter().map(|page| words(&page.text)).collect())
}

fn page_of(pages: &[String], word: &str) -> Option<usize> {
    pages.iter().position(|page| page.contains(word))
}

#[test]
fn a_footnote_is_not_before_its_reference() {
    let text = format!(
        "{SMALL_PAGE}#lorem(2) Reference#footnote[Entry #lorem(30)#footnote[#lorem(10)]]. #lorem(40)"
    );

    let pages = pages(&text).unwrap();

    assert_eq!(page_of(&pages, "Entry"), page_of(&pages, "Reference"));
}

#[test]
fn a_footnote_in_a_footnote_is_on_a_page_of_the_correct_size() {
    let text = format!(
        "{SMALL_PAGE}#lorem(12) a#footnote[#lorem(30)#footnote[Inner #lorem(10)]]. #lorem(40)"
    );

    let document = document(&text).unwrap();

    assert!(
        page_sizes(&document, false)
            .iter()
            .all(|size| (size.height - 120.0).abs() < 0.1)
    );
}

#[test]
fn a_footnote_in_a_footnote_is_on_a_page() {
    let text = format!(
        "{SMALL_PAGE}#lorem(12) a#footnote[#lorem(30)#footnote[Inner #lorem(10)]]. #lorem(40)"
    );

    assert!(page_of(&pages(&text).unwrap(), "Inner").is_some());
}

#[test]
fn a_heading_moves_with_the_paragraph_below_it() {
    let text = "#set page(width: 200pt, height: 160pt, margin: 20pt)\n\
                #set text(size: 10pt)\n\
                #lorem(22)\n\
                = Title\n\
                Reference#footnote[Entry #lorem(16)] #lorem(40)";

    let pages = pages(text).unwrap();

    assert_eq!(page_of(&pages, "Title"), page_of(&pages, "Reference"));
}

#[test]
fn a_figure_across_the_columns_keeps_its_footnote() {
    let text = "#set page(width: 300pt, height: 300pt, columns: 2)\n\
                #lorem(30)\n\
                #figure(\n\
                  placement: top,\n\
                  scope: \"parent\",\n\
                  caption: [Reference#footnote[Entry]],\n\
                  rect(width: 80%),\n\
                )\n\
                #lorem(80)";

    let pages = pages(text).unwrap();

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
