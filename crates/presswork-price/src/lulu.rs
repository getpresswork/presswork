//! Lulu has no list of rates. These rates come from the prices of its calculator,
//! <https://www.lulu.com/pricing>, for books with 100, 200, 300, and 800 pages.

use crate::{Binding, Book, Currency, Ink, Rate, Refusal};
use crate::{is_size, needs_pages, rate};

/// Width, height, and if the page has the rate of a large book.
const SIZES: [(f64, f64, bool); 15] = [
    (4.25, 6.875, false),
    (5.0, 8.0, false),
    (5.5, 8.5, false),
    (5.83, 8.27, false),
    (6.0, 9.0, false),
    (6.14, 9.21, true),
    (7.0, 10.0, true),
    (7.44, 9.68, true),
    (7.5, 7.5, true),
    (8.27, 11.69, true),
    (8.5, 8.5, true),
    (8.5, 11.0, true),
    (9.0, 7.0, true),
    (11.0, 8.5, true),
    (11.69, 8.27, true),
];

pub(crate) fn cost(book: &Book, currency: Currency) -> Result<u64, Refusal> {
    let is_large = SIZES
        .into_iter()
        .find(|(width, height, _)| is_size(book, *width, *height))
        .map(|(.., is_large)| is_large)
        .ok_or(Refusal::Size)?;
    let limits = match book.binding {
        Binding::Hardcover => 24..=800,
        Binding::Paperback if book.width > book.height => 32..=250,
        Binding::Paperback => 32..=800,
    };
    needs_pages(book.pages, limits)?;
    Ok(rate_of(book, currency, is_large).cost(book.pages))
}

/// The cover and the pages have their own rates.
fn rate_of(book: &Book, currency: Currency, is_large: bool) -> Rate {
    let (soft, hard, black, standard, premium) = match (currency, is_large) {
        (Currency::UsDollar, false) => (19_900, 106_800, 250, 442, 1_389),
        (Currency::UsDollar, true) => (21_600, 109_800, 385, 562, 2_148),
        (Currency::Euro, false) => (27_600, 90_000, 193, 385, 1_134),
        (Currency::Euro, true) => (30_500, 95_900, 250, 505, 1_888),
        (Currency::PoundSterling, false) => (15_600, 81_600, 193, 385, 1_134),
        (Currency::PoundSterling, true) => (18_700, 87_600, 297, 442, 1_638),
        (Currency::CanadianDollar, false) => (37_200, 162_000, 385, 635, 2_517),
        (Currency::CanadianDollar, true) => (40_200, 173_900, 505, 812, 3_152),
        (Currency::AustralianDollar, false) => (28_200, 155_900, 385, 635, 2_148),
        (Currency::AustralianDollar, true) => (31_200, 167_900, 505, 1_259, 3_271),
    };
    let copy = match book.binding {
        Binding::Paperback => soft,
        Binding::Hardcover => hard,
    };
    let page = match book.ink {
        Ink::Black => black,
        Ink::StandardColor => standard,
        Ink::PremiumColor => premium,
    };
    rate(copy, page)
}
