//! Python in a project: the tests of its pages, and their setup.

mod plugin;
mod runner;
mod service;
mod setup;

pub use plugin::write as write_package;
pub use runner::{Event, Outcome, Runner, Test, TestError};
pub use service::serve;
pub use setup::{has_own_programs, has_tests, new_files};
