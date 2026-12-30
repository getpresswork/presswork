//! The functions of Presswork that use Claude.
//!
//! The server has the key, so only the server sends requests. It sends the picture of one
//! table and gets the content of that table, never code.

mod models;
mod price;
mod table;

pub use models::Models;
pub use price::monthly_limit;
pub use table::{Claude, Outcome, Reading, Trouble};
