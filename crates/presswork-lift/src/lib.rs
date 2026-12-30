//! The way of a table from a page of a book to Typst.
//!
//! This crate cuts the picture of the table out of the page, compares the content that comes
//! back with the words of the page, and writes the content as Typst code.

mod check;
mod marks;
mod picture;
mod source;

pub use check::{Check, check};
pub use marks::plain;
pub use picture::{PictureError, cut, png, scale};
pub use source::{Form, code};
