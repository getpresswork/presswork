use std::sync::{Arc, Mutex};

use presswork_typst::{Datetime, Fonts, Output, World, analyze};

fn typeset(text: &str) -> Output {
    let today = Datetime::from_ymd(2026, 12, 29);
    let world = Mutex::new(World::new(Arc::new(Fonts::embedded()), today));
    analyze(&world, text)
}

fn messages(output: &Output) -> Vec<&str> {
    output
        .diagnostics
        .iter()
        .map(|diagnostic| diagnostic.message.as_str())
        .collect()
}

#[test]
fn a_text_with_thousands_of_rules_has_pages() {
    let output = typeset(&"#set text(red)\n\nA line of text.\n\n".repeat(2_500));

    assert_eq!(messages(&output), [""; 0]);
    assert!(output.has_pages());
}

#[test]
fn a_part_after_a_page_break_can_have_thousands_of_rules() {
    let rules = "#set text(red)\n\nA line.\n\n".repeat(2_500);
    let output = typeset(&format!(
        "A #pagebreak() B\n\n#block[{rules}] #pagebreak() C"
    ));

    assert_eq!(messages(&output), [""; 0]);
    assert!(output.has_pages());
}

#[test]
fn too_many_rules_are_an_error() {
    let output = typeset(&"#show heading: set text(red)\n".repeat(16_000));

    assert_eq!(
        messages(&output),
        ["maximum number of set and show rules exceeded"]
    );
}

#[test]
fn a_sum_with_too_many_terms_is_an_error() {
    let output = typeset(&format!("#let sum = 0{}", " + 1".repeat(16_000)));

    assert!(
        messages(&output)
            .iter()
            .all(|message| *message == "maximum length of a chain of operations exceeded"),
        "{:?}",
        output.diagnostics
    );
    assert_ne!(output.diagnostics, []);
}
