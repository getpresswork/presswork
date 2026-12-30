//! Python in a project: the tests of its pages, and their setup.

mod example;
mod finding;
mod packages;
mod place;
mod plugin;
mod records;
mod runner;
mod service;
mod setup;

pub use example::{Example, examples};
pub use finding::{Finding, LineValue, Mark, Measured, MeasuredPage, Relation, Unit, Value};
pub use place::environment;
pub use plugin::{module_of, write as write_package};
pub use presswork_sandbox::enter as enter_sandbox;
pub use records::test_files;
pub use runner::{Event, Outcome, Runner, Test, TestError, Tests};
pub use service::serve;
pub use setup::{has_own_programs, has_tests, new_files};
