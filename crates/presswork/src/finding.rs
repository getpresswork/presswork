//! The words about an assertion of a Python test that is false.

use presswork_i18n::numbers::decimal;
use presswork_python::{Finding, Relation, Unit, Value};

use crate::i18n::{FluentArgs, Localizer};

/// The measurements that have a sentence of their own.
const MEASURES: [(&str, &str); 25] = [
    ("left", "finding-left"),
    ("right", "finding-right"),
    ("center", "finding-center"),
    ("top", "finding-top"),
    ("bottom", "finding-bottom"),
    ("baseline", "finding-baseline"),
    ("width", "finding-width"),
    ("height", "finding-height"),
    ("indent", "finding-indent"),
    ("space_above", "finding-space-above"),
    ("size", "finding-size"),
    ("font", "finding-font"),
    ("weight", "finding-weight"),
    ("style", "finding-style"),
    ("color", "finding-color"),
    ("number", "finding-number"),
    ("label", "finding-label"),
    ("page", "finding-page"),
    ("space", "finding-space"),
    ("words", "finding-words"),
    ("is_right_hand", "finding-is-right-hand"),
    ("is_empty", "finding-is-empty"),
    ("is_first", "finding-is-first"),
    ("is_last", "finding-is-last"),
    ("is_hyphenated", "finding-is-hyphenated"),
];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 14] = [
    "finding-line",
    "finding-line-only",
    "finding-of-page",
    "finding-value",
    "finding-quoted",
    "finding-page-number",
    "finding-next-line",
    "finding-wants-equal",
    "finding-wants-different",
    "finding-wants-more",
    "finding-wants-at-least",
    "finding-wants-less",
    "finding-wants-at-most",
    "finding-and-wants",
];

/// Says what the test measured and what it wants.
pub(crate) fn in_words(finding: &Finding, localizer: &Localizer) -> String {
    let measure = MEASURES
        .iter()
        .find(|(measure, _)| *measure == finding.measure);
    let id = measure.map_or("finding-value", |(_, id)| id);
    let mut args = FluentArgs::new();
    args.set("it", part(finding, localizer));
    args.set("value", value(finding, &finding.value, localizer));
    args.set("other", other(finding, localizer));
    // A sentence about a truth has one form for "is" and one for "is not".
    args.set(
        "is",
        if finding.value == Value::Truth(true) {
            "yes"
        } else {
            "no"
        },
    );
    let wanted = finding
        .wanted
        .as_ref()
        .map(|wanted| value(finding, wanted, localizer));
    args.set("wanted", wanted.clone().unwrap_or_default());
    let sentence = localizer.format(id, &args);
    let Some((relation, wanted)) = finding.relation.zip(wanted) else {
        return sentence;
    };
    let mut args = FluentArgs::new();
    args.set("wanted", wanted);
    let wish = localizer.format(wish(relation), &args);
    let mut args = FluentArgs::new();
    args.set("finding", sentence);
    args.set("wish", wish);
    localizer.format("finding-and-wants", &args)
}

/// The line or the page that the test measured. Without these, it is the expression.
fn part(finding: &Finding, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("words", finding.words.clone().unwrap_or_default());
    args.set("page", finding.page.clone().unwrap_or_default());
    match (&finding.words, &finding.page) {
        (Some(_), Some(_)) => localizer.format("finding-line", &args),
        (Some(_), None) => localizer.format("finding-line-only", &args),
        (None, Some(_)) => localizer.format("finding-of-page", &args),
        (None, None) => finding.source.clone(),
    }
}

fn other(finding: &Finding, localizer: &Localizer) -> String {
    match &finding.other {
        Some(words) => quoted(words, localizer),
        None => localizer.text("finding-next-line"),
    }
}

fn quoted(words: &str, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("words", words.to_owned());
    localizer.format("finding-quoted", &args)
}

fn value(finding: &Finding, value: &Value, localizer: &Localizer) -> String {
    match value {
        Value::Text(page) if finding.measure == "page" => page_number(page, localizer),
        Value::Text(label) if finding.measure == "label" => label.clone(),
        Value::Text(text) => quoted(text, localizer),
        Value::Truth(_) => String::new(),
        Value::Number(number) => numbers(*number, *number, finding.digits, finding.unit, localizer),
    }
}

pub(crate) fn page_number(page: &str, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("page", page.to_owned());
    localizer.format("finding-page-number", &args)
}

/// A number, or the smallest and the largest one if they are different.
pub(crate) fn numbers(
    least: f64,
    most: f64,
    digits: usize,
    unit: Option<Unit>,
    localizer: &Localizer,
) -> String {
    let number = |value: f64| decimal(localizer, &format!("{value:.digits$}"));
    let (least, most) = (number(least), number(most));
    let numbers = if least == most {
        least
    } else {
        format!("{least}\u{2013}{most}")
    };
    match unit {
        Some(Unit::Mm) => format!("{numbers}\u{a0}mm"),
        Some(Unit::Pt) => format!("{numbers}\u{a0}pt"),
        None => numbers,
    }
}

fn wish(relation: Relation) -> &'static str {
    match relation {
        Relation::Equal => "finding-wants-equal",
        Relation::Different => "finding-wants-different",
        Relation::More => "finding-wants-more",
        Relation::AtLeast => "finding-wants-at-least",
        Relation::Less => "finding-wants-less",
        Relation::AtMost => "finding-wants-at-most",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::i18n::Language;

    fn finding(measure: &str, value: Value) -> Finding {
        Finding {
            measure: measure.to_owned(),
            value,
            source: "line.left".to_owned(),
            unit: None,
            digits: 0,
            words: Some("Black ink".to_owned()),
            page: Some("12".to_owned()),
            other: None,
            relation: None,
            wanted: None,
        }
    }

    fn left() -> Finding {
        Finding {
            unit: Some(Unit::Mm),
            digits: 1,
            relation: Some(Relation::More),
            wanted: Some(Value::Number(60.0)),
            ..finding("left", Value::Number(28.88))
        }
    }

    fn english(finding: &Finding) -> String {
        in_words(finding, &Localizer::english())
    }

    #[test]
    fn a_length_has_its_line_and_the_wanted_value() {
        assert_eq!(
            english(&left()),
            "“Black ink” on page 12 starts 28.9\u{a0}mm from the left edge of the page. \
             The test wants more than 60.0\u{a0}mm."
        );
    }

    #[test]
    fn a_number_has_the_decimal_mark_of_the_language() {
        let spanish = in_words(&left(), &Localizer::new(Language::Spanish));

        assert!(spanish.contains("28,9\u{a0}mm"), "{spanish}");
    }

    #[test]
    fn a_page_can_be_the_measurement_and_the_wanted_value() {
        let finding = Finding {
            relation: Some(Relation::Equal),
            wanted: Some(Value::Text("14".to_owned())),
            ..finding("page", Value::Text("12".to_owned()))
        };

        assert_eq!(
            english(&finding),
            "“Black ink” on page 12 is on page 12. The test wants page 14."
        );
    }

    #[test]
    fn a_truth_has_a_sentence_for_yes_and_for_no() {
        let page = |value: bool| Finding {
            words: None,
            ..finding("is_right_hand", Value::Truth(value))
        };

        assert_eq!(english(&page(true)), "Page 12 is a right-hand page.");
        assert_eq!(english(&page(false)), "Page 12 is not a right-hand page.");
    }

    #[test]
    fn a_space_has_its_two_lines() {
        let finding = Finding {
            other: Some("Good paper".to_owned()),
            unit: Some(Unit::Mm),
            digits: 1,
            ..finding("space", Value::Number(4.7))
        };

        assert_eq!(
            english(&finding),
            "The space between “Black ink” on page 12 and “Good paper” is 4.7\u{a0}mm."
        );
    }

    #[test]
    fn an_expression_without_a_line_shows_itself() {
        let finding = Finding {
            source: "len(book.pages)".to_owned(),
            words: None,
            page: None,
            relation: Some(Relation::Equal),
            wanted: Some(Value::Number(158.0)),
            ..finding("value", Value::Number(160.0))
        };

        assert_eq!(
            english(&finding),
            "len(book.pages) is 160. The test wants 158."
        );
    }

    #[test]
    fn each_sentence_has_its_text() {
        let localizer = Localizer::english();
        let ids = MEASURES.iter().map(|(_, id)| *id).chain(TEXT_IDS);

        for id in ids {
            assert_ne!(localizer.format(id, &FluentArgs::new()), id);
        }
    }
}
