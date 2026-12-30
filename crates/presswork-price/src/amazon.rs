//! Amazon KDP. The rates are those of the shop in the country of the currency.
//!
//! Paperback: <https://kdp.amazon.com/en_US/help/topic/G201834340>.
//! Hardcover: <https://kdp.amazon.com/en_US/help/topic/GHT976ZKSKUXBB6H>.
//! Sizes: <https://kdp.amazon.com/en_US/help/topic/GVBQ3CMEQW3W2VL6> and
//! <https://kdp.amazon.com/en_US/help/topic/G201834180>.

use crate::{Binding, Book, Currency, INCH, Ink, Rates, Refusal};
use crate::{in_currency, is_above, is_between, is_size, needs_pages, rate};

/// A larger page costs more.
const REGULAR_WIDTH: f64 = 155.5;
const REGULAR_HEIGHT: f64 = 228.6;

const HARDCOVERS: [(f64, f64); 5] = [
    (5.5, 8.5),
    (6.0, 9.0),
    (6.14, 9.21),
    (7.0, 10.0),
    (8.25, 11.0),
];

/// The rates of a regular and of a large page.
struct Sizes {
    regular: Rates,
    large: Rates,
}

/// A short book has one price for all numbers of pages.
const BLACK_SHORT: Sizes = Sizes {
    regular: [
        Some(rate(23_000, 0)),
        Some(rate(20_500, 0)),
        Some(rate(19_300, 0)),
        Some(rate(29_900, 0)),
        Some(rate(47_400, 0)),
    ],
    large: [
        Some(rate(28_400, 0)),
        Some(rate(24_800, 0)),
        Some(rate(21_500, 0)),
        Some(rate(35_300, 0)),
        Some(rate(52_800, 0)),
    ],
};
const BLACK: Sizes = Sizes {
    regular: [
        Some(rate(10_000, 120)),
        Some(rate(7_500, 120)),
        Some(rate(8_500, 100)),
        Some(rate(12_600, 160)),
        Some(rate(24_200, 220)),
    ],
    large: [
        Some(rate(10_000, 170)),
        Some(rate(7_500, 160)),
        Some(rate(8_500, 120)),
        Some(rate(12_600, 210)),
        Some(rate(24_200, 270)),
    ],
};
const PREMIUM_SHORT: Sizes = Sizes {
    regular: [
        Some(rate(36_000, 0)),
        Some(rate(28_500, 0)),
        Some(rate(25_900, 0)),
        Some(rate(46_600, 0)),
        Some(rate(58_200, 0)),
    ],
    large: [
        Some(rate(42_000, 0)),
        Some(rate(36_100, 0)),
        Some(rate(32_400, 0)),
        Some(rate(52_600, 0)),
        Some(rate(64_200, 0)),
    ],
};
const PREMIUM: Sizes = Sizes {
    regular: [
        Some(rate(10_000, 650)),
        Some(rate(7_500, 525)),
        Some(rate(8_500, 435)),
        Some(rate(12_600, 850)),
        Some(rate(24_200, 850)),
    ],
    large: [
        Some(rate(10_000, 800)),
        Some(rate(7_500, 715)),
        Some(rate(8_500, 598)),
        Some(rate(12_600, 1_000)),
        Some(rate(24_200, 1_000)),
    ],
};
const STANDARD: Sizes = Sizes {
    regular: [
        Some(rate(10_000, 255)),
        Some(rate(7_500, 240)),
        Some(rate(8_500, 200)),
        Some(rate(12_600, 370)),
        None,
    ],
    large: [
        Some(rate(10_000, 402)),
        Some(rate(7_500, 350)),
        Some(rate(8_500, 270)),
        Some(rate(12_600, 520)),
        None,
    ],
};
const HARD_BLACK_SHORT: Sizes = Sizes {
    regular: [
        Some(rate(68_000, 0)),
        Some(rate(59_500, 0)),
        Some(rate(52_300, 0)),
        None,
        None,
    ],
    large: [
        Some(rate(74_900, 0)),
        Some(rate(63_500, 0)),
        Some(rate(54_500, 0)),
        None,
        None,
    ],
};
const HARD_BLACK: Sizes = Sizes {
    regular: [
        Some(rate(56_500, 120)),
        Some(rate(46_500, 120)),
        Some(rate(41_500, 100)),
        None,
        None,
    ],
    large: [
        Some(rate(56_500, 170)),
        Some(rate(46_500, 160)),
        Some(rate(41_500, 120)),
        None,
        None,
    ],
};
const HARD_PREMIUM: Sizes = Sizes {
    regular: [
        Some(rate(56_500, 650)),
        Some(rate(46_500, 570)),
        Some(rate(41_500, 450)),
        None,
        None,
    ],
    large: [
        Some(rate(56_500, 800)),
        Some(rate(46_500, 720)),
        Some(rate(41_500, 600)),
        None,
        None,
    ],
};

pub(crate) fn cost(book: &Book, currency: Currency) -> Result<u64, Refusal> {
    let sizes = match book.binding {
        Binding::Paperback => paperback(book, currency)?,
        Binding::Hardcover => hardcover(book)?,
    };
    let is_large = is_above(book.width, REGULAR_WIDTH) || is_above(book.height, REGULAR_HEIGHT);
    let rates = if is_large {
        &sizes.large
    } else {
        &sizes.regular
    };
    Ok(in_currency(rates, currency)?.cost(book.pages))
}

fn paperback(book: &Book, currency: Currency) -> Result<&'static Sizes, Refusal> {
    let (black, premium) = most_pages(book).ok_or(Refusal::Size)?;
    let mut short = 40;
    let (limits, short_rates, rates) = match book.ink {
        Ink::Black => {
            short = if currency == Currency::AustralianDollar {
                108
            } else {
                110
            };
            (24..=black, &BLACK_SHORT, &BLACK)
        }
        Ink::StandardColor if is_above(book.height, 11.0 * INCH) => return Err(Refusal::Size),
        Ink::StandardColor => (72..=600, &STANDARD, &STANDARD),
        Ink::PremiumColor => (24..=premium, &PREMIUM_SHORT, &PREMIUM),
    };
    needs_pages(book.pages, limits)?;
    Ok(if book.pages <= short {
        short_rates
    } else {
        rates
    })
}

/// The largest numbers of pages in black and in premium color. Amazon has them for a list of
/// sizes. A different size has those of the nearest size.
fn most_pages(book: &Book) -> Option<(usize, usize)> {
    if !is_between(book.width, 4.0 * INCH..=8.5 * INCH)
        || !is_between(book.height, 6.0 * INCH..=11.69 * INCH)
    {
        return None;
    }
    Some(if is_above(book.width, 8.3 * INCH) {
        (590, 590)
    } else if is_above(book.height, 11.0 * INCH) {
        (780, 590)
    } else if is_above(book.width, 8.1 * INCH) {
        (800, 800)
    } else {
        (828, 828)
    })
}

fn hardcover(book: &Book) -> Result<&'static Sizes, Refusal> {
    if book.ink == Ink::StandardColor {
        return Err(Refusal::Kind);
    }
    if !HARDCOVERS
        .into_iter()
        .any(|(width, height)| is_size(book, width, height))
    {
        return Err(Refusal::Size);
    }
    needs_pages(book.pages, 75..=550)?;
    Ok(match book.ink {
        Ink::Black if book.pages <= 108 => &HARD_BLACK_SHORT,
        Ink::Black => &HARD_BLACK,
        Ink::StandardColor | Ink::PremiumColor => &HARD_PREMIUM,
    })
}
