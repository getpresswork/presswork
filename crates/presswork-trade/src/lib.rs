//! The book trade: ISBNs, and product data for shops and distributors.

mod isbn;
pub mod onix;

pub use isbn::{Isbn, MAX_NUMBERS, NumbersError, is_isbn, read_numbers};
