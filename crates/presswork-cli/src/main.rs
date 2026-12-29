mod cli;
mod i18n;
mod location;
mod packages;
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
    // The sandbox of Windows writes from other threads, so this thread does not lock the
    // output.
    ExitCode::from(run::run(
        &cli,
        i18n::of_system(),
        &mut io::stdout(),
        &mut io::stderr(),
    ))
}
