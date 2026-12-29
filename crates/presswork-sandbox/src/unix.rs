use std::fs;
use std::os::unix::process::CommandExt as _;
use std::path::Path;
use std::process::Command;

use nix::sys::resource::{Resource, setrlimit};
use nix::sys::signal::{Signal, killpg};
use nix::unistd::{Pid, close};

use crate::SandboxError;

const FIRST_OPEN_FILE: i32 = 3;
const GIGABYTE: u64 = 1024 * 1024 * 1024;
const PROCESSOR_SECONDS: u64 = 60 * 60;

pub(crate) fn stop_group(id: u32) {
    if let Some(id) = i32::try_from(id).ok().filter(|id| *id > 1) {
        // The programs can already be at their end.
        let _ = killpg(Pid::from_raw(id), Signal::SIGKILL);
    }
}

/// Closes the files that the application left open, for example the connection to the
/// display. The program could use them, although it cannot open them.
pub(crate) fn close_open_files(list: &Path) -> Result<(), SandboxError> {
    let files: Vec<i32> = fs::read_dir(list)
        .map_err(SandboxError::failed)?
        .flatten()
        .filter_map(|entry| entry.file_name().to_str()?.parse().ok())
        .filter(|file| *file >= FIRST_OPEN_FILE)
        .collect();
    for file in files {
        // The list itself was one of them.
        let _ = close(file);
    }
    Ok(())
}

/// Limits the memory, the time on the processor, and the size of a file, for each
/// process.
pub(crate) fn limit(memory: Option<u64>) -> Result<(), SandboxError> {
    let limits = [
        (Resource::RLIMIT_CORE, Some(0)),
        (Resource::RLIMIT_CPU, Some(PROCESSOR_SECONDS)),
        (Resource::RLIMIT_FSIZE, Some(GIGABYTE)),
        (Resource::RLIMIT_DATA, memory),
    ];
    for (resource, limit) in limits {
        if let Some(limit) = limit {
            setrlimit(resource, limit, limit).map_err(SandboxError::failed)?;
        }
    }
    Ok(())
}

/// Replaces this process with the program.
pub(crate) fn become_program(command: &mut Command) -> SandboxError {
    SandboxError::failed(command.exec())
}
