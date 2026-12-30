//! `IngramSpark`. The rates are the global rates of 1 February 2026.
//!
//! Rates: <https://www.ingramspark.com/hubfs/Rate%20Card_IngramSpark_2026.pdf>.
//! Sizes: <https://www.ingramspark.com/plan-your-book/print/trim-sizes>.

use crate::{Binding, Book, Currency, INCH, Ink, Rates, Refusal};
use crate::{in_currency, is_above, is_between, needs_pages, rate};

/// A wider page has the rate of a large book.
const SMALL_WIDTH: f64 = 156.2;

/// The rates of a small and of a large book. The rate card has no rates in Canadian dollars.
struct Sizes {
    small: Rates,
    large: Rates,
}

const PAPER_BLACK: Sizes = Sizes {
    small: [
        Some(rate(13_300, 146)),
        Some(rate(16_100, 136)),
        Some(rate(13_700, 116)),
        None,
        Some(rate(25_000, 248)),
    ],
    large: [
        Some(rate(13_900, 212)),
        Some(rate(16_100, 231)),
        Some(rate(13_700, 196)),
        None,
        Some(rate(25_000, 351)),
    ],
};
const HARD_BLACK: Sizes = Sizes {
    small: [
        Some(rate(53_100, 132)),
        Some(rate(59_700, 136)),
        Some(rate(50_600, 116)),
        None,
        Some(rate(93_600, 233)),
    ],
    large: [
        Some(rate(52_600, 185)),
        Some(rate(61_400, 238)),
        Some(rate(52_100, 202)),
        None,
        Some(rate(93_600, 331)),
    ],
};
const PAPER_STANDARD: Sizes = Sizes {
    small: [
        Some(rate(11_600, 249)),
        Some(rate(16_600, 261)),
        Some(rate(14_100, 222)),
        None,
        Some(rate(25_700, 401)),
    ],
    large: [
        Some(rate(12_300, 392)),
        Some(rate(16_600, 381)),
        Some(rate(14_100, 325)),
        None,
        Some(rate(25_700, 586)),
    ],
};
const HARD_STANDARD: Sizes = Sizes {
    small: [
        Some(rate(63_800, 276)),
        Some(rate(61_400, 261)),
        Some(rate(52_100, 222)),
        None,
        Some(rate(96_300, 378)),
    ],
    large: [
        Some(rate(65_500, 427)),
        Some(rate(61_400, 381)),
        Some(rate(52_100, 325)),
        None,
        Some(rate(96_300, 553)),
    ],
};
const PAPER_PREMIUM: Sizes = Sizes {
    small: [
        Some(rate(13_500, 721)),
        Some(rate(16_600, 537)),
        Some(rate(14_100, 457)),
        None,
        Some(rate(25_700, 598)),
    ],
    large: [
        Some(rate(14_100, 946)),
        Some(rate(16_600, 748)),
        Some(rate(14_100, 637)),
        None,
        Some(rate(25_700, 1_127)),
    ],
};
const HARD_PREMIUM: Sizes = Sizes {
    small: [
        Some(rate(65_100, 752)),
        Some(rate(61_400, 523)),
        Some(rate(52_100, 443)),
        None,
        Some(rate(96_300, 604)),
    ],
    large: [
        Some(rate(66_900, 1_003)),
        Some(rate(61_400, 760)),
        Some(rate(52_100, 618)),
        None,
        Some(rate(96_300, 1_170)),
    ],
};

pub(crate) fn cost(book: &Book, currency: Currency) -> Result<u64, Refusal> {
    let (narrowest, shortest) = match book.binding {
        Binding::Paperback => (4.0, 6.0),
        Binding::Hardcover => (5.0, 8.0),
    };
    if !is_between(book.width, narrowest * INCH..=8.5 * INCH)
        || !is_between(book.height, shortest * INCH..=11.0 * INCH)
    {
        return Err(Refusal::Size);
    }
    let (sizes, most) = match (book.binding, book.ink) {
        (Binding::Paperback, Ink::Black) => (&PAPER_BLACK, 1200),
        (Binding::Hardcover, Ink::Black) => (&HARD_BLACK, 1200),
        (Binding::Paperback, Ink::StandardColor) => (&PAPER_STANDARD, 1200),
        (Binding::Hardcover, Ink::StandardColor) => (&HARD_STANDARD, 1200),
        (Binding::Paperback, Ink::PremiumColor) => (&PAPER_PREMIUM, 900),
        (Binding::Hardcover, Ink::PremiumColor) => (&HARD_PREMIUM, 840),
    };
    needs_pages(book.pages, 18..=most)?;
    let rates = if is_above(book.width, SMALL_WIDTH) {
        &sizes.large
    } else {
        &sizes.small
    };
    Ok(in_currency(rates, currency)?.cost(book.pages))
}
