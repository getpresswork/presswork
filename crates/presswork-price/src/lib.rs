//! The cost of one printed copy at companies that print on demand.
//!
//! The rates are public. The files of this crate name the page of each company and the day of
//! the last check. A cost does not include the shipment and the taxes.

mod amazon;
mod ingram;
mod lulu;

use std::ops::RangeInclusive;

/// The day of the last check of all rates.
pub const CHECKED: (i16, i8, i8) = (2026, 12, 30);

/// Page sizes come from the typesetting, so they can be some micrometers too large.
const TOLERANCE: f64 = 0.05;
const INCH: f64 = 25.4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Binding {
    #[default]
    Paperback,
    Hardcover,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Ink {
    #[default]
    Black,
    StandardColor,
    PremiumColor,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum Currency {
    #[default]
    UsDollar,
    Euro,
    PoundSterling,
    CanadianDollar,
    AustralianDollar,
}

impl Currency {
    pub const ALL: [Self; 5] = [
        Self::UsDollar,
        Self::Euro,
        Self::PoundSterling,
        Self::CanadianDollar,
        Self::AustralianDollar,
    ];

    #[must_use]
    pub fn code(self) -> &'static str {
        match self {
            Self::UsDollar => "USD",
            Self::Euro => "EUR",
            Self::PoundSterling => "GBP",
            Self::CanadianDollar => "CAD",
            Self::AustralianDollar => "AUD",
        }
    }

    #[must_use]
    pub fn parse(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.code() == code)
    }
}

impl Binding {
    pub const ALL: [Self; 2] = [Self::Paperback, Self::Hardcover];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Paperback => "paperback",
            Self::Hardcover => "hardcover",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.as_str() == text)
    }
}

impl Ink {
    pub const ALL: [Self; 3] = [Self::Black, Self::StandardColor, Self::PremiumColor];

    #[must_use]
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Black => "black",
            Self::StandardColor => "standard-color",
            Self::PremiumColor => "premium-color",
        }
    }

    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|known| known.as_str() == text)
    }
}

/// A book as a printer sees it. The size is in millimeters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Book {
    pub pages: usize,
    pub width: f64,
    pub height: f64,
    pub binding: Binding,
    pub ink: Ink,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Printer {
    Amazon,
    Ingram,
    Lulu,
}

impl Printer {
    pub const ALL: [Self; 3] = [Self::Amazon, Self::Ingram, Self::Lulu];

    /// The cost of one copy in hundredths of the currency.
    ///
    /// # Errors
    ///
    /// Returns the first reason why the printer cannot print the book.
    pub fn cost(self, book: &Book, currency: Currency) -> Result<u64, Refusal> {
        let book = Book {
            pages: sides(book.pages),
            ..*book
        };
        match self {
            Self::Amazon => amazon::cost(&book, currency),
            Self::Ingram => ingram::cost(&book, currency),
            Self::Lulu => lulu::cost(&book, currency),
        }
    }
}

/// A sheet has two sides, so a printed book has an even number of pages.
#[must_use]
pub fn sides(pages: usize) -> usize {
    pages.next_multiple_of(2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The printer does not have this ink in this binding.
    Kind,
    Size,
    Pages {
        fewest: usize,
        most: usize,
    },
    Currency,
}

/// The amounts are in ten-thousandths of the currency.
#[derive(Debug, Clone, Copy)]
struct Rate {
    copy: u64,
    page: u64,
}

const fn rate(copy: u64, page: u64) -> Rate {
    Rate { copy, page }
}

impl Rate {
    /// Rounds to the nearest hundredth.
    fn cost(self, pages: usize) -> u64 {
        let pages = u64::try_from(pages).unwrap_or(u64::MAX);
        let whole = self.copy.saturating_add(self.page.saturating_mul(pages));
        whole.saturating_add(50) / 100
    }
}

/// The rates of one kind of book for each currency.
type Rates = [Option<Rate>; Currency::ALL.len()];

fn in_currency(rates: &Rates, currency: Currency) -> Result<Rate, Refusal> {
    Currency::ALL
        .into_iter()
        .zip(rates)
        .find_map(|(known, rate)| rate.filter(|_| known == currency))
        .ok_or(Refusal::Currency)
}

fn needs_pages(pages: usize, limits: RangeInclusive<usize>) -> Result<(), Refusal> {
    if limits.contains(&pages) {
        return Ok(());
    }
    let (fewest, most) = limits.into_inner();
    Err(Refusal::Pages { fewest, most })
}

fn is_above(length: f64, limit: f64) -> bool {
    length > limit + TOLERANCE
}

fn is_between(length: f64, limits: RangeInclusive<f64>) -> bool {
    let (shortest, longest) = limits.into_inner();
    !is_above(shortest, length) && !is_above(length, longest)
}

/// The printers round a size to millimeters or to hundredths of an inch.
fn is_size(book: &Book, width: f64, height: f64) -> bool {
    const ROUNDING: f64 = 0.6;
    (book.width - width * INCH).abs() <= ROUNDING && (book.height - height * INCH).abs() <= ROUNDING
}

#[cfg(test)]
mod tests {
    use super::*;

    fn book(pages: usize, width: f64, height: f64) -> Book {
        Book {
            pages,
            width: width * INCH,
            height: height * INCH,
            binding: Binding::Paperback,
            ink: Ink::Black,
        }
    }

    fn hard(book: Book) -> Book {
        Book {
            binding: Binding::Hardcover,
            ..book
        }
    }

    fn in_ink(ink: Ink, book: Book) -> Book {
        Book { ink, ..book }
    }

    #[test]
    fn amazon_has_the_costs_of_its_own_examples() {
        let cost = |book: Book, currency| Printer::Amazon.cost(&book, currency);
        let standard = |pages| in_ink(Ink::StandardColor, book(pages, 6.0, 9.0));

        assert_eq!(cost(book(300, 6.0, 9.0), Currency::UsDollar), Ok(460));
        assert_eq!(cost(book(55, 6.0, 9.0), Currency::PoundSterling), Ok(193));
        assert_eq!(cost(standard(150), Currency::Euro), Ok(435));
        assert_eq!(cost(standard(600), Currency::CanadianDollar), Ok(2346));
        let premium = in_ink(Ink::PremiumColor, book(50, 8.5, 11.0));
        assert_eq!(cost(premium, Currency::AustralianDollar), Ok(742));
        assert_eq!(cost(hard(book(300, 6.0, 9.0)), Currency::UsDollar), Ok(925));
    }

    #[test]
    fn a_short_book_at_amazon_has_one_price() {
        let cost = |pages, currency| Printer::Amazon.cost(&book(pages, 6.0, 9.0), currency);

        assert_eq!(cost(24, Currency::UsDollar), Ok(230));
        assert_eq!(cost(110, Currency::UsDollar), Ok(230));
        assert_eq!(cost(112, Currency::UsDollar), Ok(234));
        assert_eq!(cost(108, Currency::AustralianDollar), Ok(474));
        assert_eq!(cost(110, Currency::AustralianDollar), Ok(484));
    }

    #[test]
    fn a_larger_page_costs_more() {
        let costs = |width, height| {
            Printer::ALL.map(|printer| printer.cost(&book(300, width, height), Currency::UsDollar))
        };

        assert_eq!(costs(6.0, 9.0), [Ok(460), Ok(571), Ok(949)]);
        assert_eq!(costs(7.0, 10.0), [Ok(610), Ok(775), Ok(1371)]);
        assert_eq!(costs(148.0 / INCH, 210.0 / INCH), costs(6.0, 9.0));
    }

    #[test]
    fn lulu_has_the_prices_of_its_calculator() {
        let cost = |book: Book, currency| Printer::Lulu.cost(&book, currency);

        assert_eq!(cost(book(100, 6.0, 9.0), Currency::UsDollar), Ok(449));
        assert_eq!(cost(book(800, 6.0, 9.0), Currency::Euro), Ok(1820));
        assert_eq!(
            cost(hard(book(200, 7.5, 7.5)), Currency::UsDollar),
            Ok(1868)
        );
        let standard = in_ink(Ink::StandardColor, book(800, 8.5, 11.0));
        assert_eq!(cost(standard, Currency::AustralianDollar), Ok(10_384));
        let premium = in_ink(Ink::PremiumColor, hard(book(100, 6.0, 9.0)));
        assert_eq!(cost(premium, Currency::CanadianDollar), Ok(4137));
    }

    #[test]
    fn ingram_has_the_costs_of_its_rate_card() {
        let cost = |book: Book, currency| Printer::Ingram.cost(&book, currency);

        assert_eq!(cost(book(200, 5.5, 8.5), Currency::PoundSterling), Ok(369));
        assert_eq!(cost(hard(book(200, 8.5, 11.0)), Currency::Euro), Ok(1090));
        let premium = in_ink(Ink::PremiumColor, book(100, 6.0, 9.0));
        assert_eq!(cost(premium, Currency::UsDollar), Ok(856));
        assert_eq!(
            cost(book(200, 6.0, 9.0), Currency::CanadianDollar),
            Err(Refusal::Currency)
        );
    }

    #[test]
    fn an_odd_number_of_pages_gets_one_more() {
        let cost = |pages| Printer::Lulu.cost(&book(pages, 6.0, 9.0), Currency::UsDollar);

        assert_eq!(sides(299), 300);
        assert_eq!(sides(300), 300);
        assert_eq!(cost(299), cost(300));
    }

    #[test]
    fn a_printer_refuses_a_book_that_it_cannot_make() {
        let cost = |printer: Printer, book: Book| printer.cost(&book, Currency::UsDollar);

        assert_eq!(
            cost(Printer::Amazon, book(900, 6.0, 9.0)),
            Err(Refusal::Pages {
                fewest: 24,
                most: 828
            })
        );
        assert_eq!(
            cost(Printer::Amazon, book(700, 8.5, 11.0)),
            Err(Refusal::Pages {
                fewest: 24,
                most: 590
            })
        );
        assert_eq!(
            cost(Printer::Lulu, book(300, 11.0, 8.5)),
            Err(Refusal::Pages {
                fewest: 32,
                most: 250
            })
        );
        assert_eq!(
            cost(
                Printer::Amazon,
                in_ink(Ink::StandardColor, hard(book(200, 6.0, 9.0)))
            ),
            Err(Refusal::Kind)
        );
        assert_eq!(cost(Printer::Lulu, book(200, 6.5, 9.5)), Err(Refusal::Size));
        assert_eq!(
            cost(Printer::Amazon, hard(book(200, 5.83, 8.27))),
            Err(Refusal::Size)
        );
        for printer in Printer::ALL {
            assert_eq!(cost(printer, book(200, 12.0, 12.0)), Err(Refusal::Size));
        }
    }

    #[test]
    fn the_names_of_all_kinds_come_back() {
        for binding in Binding::ALL {
            assert_eq!(Binding::parse(binding.as_str()), Some(binding));
        }
        for ink in Ink::ALL {
            assert_eq!(Ink::parse(ink.as_str()), Some(ink));
        }
        for currency in Currency::ALL {
            assert_eq!(Currency::parse(currency.code()), Some(currency));
        }
        assert_eq!(Binding::parse("scroll"), None);
    }
}
