mod cli;
mod i18n;
mod location;
mod python;
mod run;
mod verify;

use std::io;
use std::process::ExitCode;

use clap::Parser as _;

#[global_allocator]
static ALLOCATOR: mimalloc::MiMalloc = mimalloc::MiMalloc;

fn main() -> ExitCode {
    let cli = cli::Cli::parse();
    ExitCode::from(run::run(
        &cli,
        &mut io::stdout().lock(),
        &mut io::stderr().lock(),
    ))
}
