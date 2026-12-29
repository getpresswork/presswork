//! An app container is the sandbox that Windows has for the apps of its store. The
//! program gets a name of its own, and it can open only the files that permit this name.
//! It has no network. The launcher stays, because a program cannot go into a container
//! after its start. The launcher copies the output, and gives the exit code.

use std::collections::hash_map::DefaultHasher;
use std::ffi::c_void;
use std::fs::{self, File};
use std::hash::{Hash as _, Hasher as _};
use std::io::{self, Read, Write};
use std::thread;

use rappct::acl::{AccessMask, ResourcePath, grant_to_package};
use rappct::launch::{
    JobLimits, JobObjectDropGuard, LaunchOptions, StdioConfig, launch_in_container_with_io,
};
use rappct::{AppContainerProfile, SecurityCapabilitiesBuilder};
use windows::Win32::Foundation::HANDLE;

use crate::SandboxError;
use crate::access::Start;

const READ: AccessMask = AccessMask(0x0012_00A9);
const CHANGE: AccessMask = AccessMask(0x0013_01BF);
/// Windows gives this number to each process for itself.
const OWN_PROCESS: isize = -1;
const LARGEST_PROCESS: usize = 4 * 1024 * 1024 * 1024;
/// This file is in the folder of the home folders, so all launchers of a person use it.
const LOCK: &str = "presswork-sandbox.lock";
const NOT_TEXT: &str = "a path of the project is not correct text";

#[expect(
    clippy::unnecessary_wraps,
    reason = "a different system can have no sandbox"
)]
pub(crate) fn check() -> Result<(), SandboxError> {
    Ok(())
}

pub(crate) fn enter(start: &Start) -> SandboxError {
    match run(start) {
        Ok(code) => std::process::exit(code.cast_signed()),
        Err(error) => error,
    }
}

fn run(start: &Start) -> Result<u32, SandboxError> {
    fs::metadata(&start.program).map_err(SandboxError::failed)?;
    let name = name(start);
    let container = AppContainerProfile::ensure(
        &name,
        "Presswork tests",
        Some("The Python tests of a project"),
    )
    .map_err(SandboxError::failed)?;
    let lock = lock_permissions(start).map_err(SandboxError::failed)?;
    for path in &start.access.read {
        // A person cannot change the permissions of a system folder. Most of these
        // folders already permit each container to read.
        let _ = grant_to_package(resource(path), &container.sid, READ);
    }
    for path in start.access.written() {
        grant_to_package(resource(path), &container.sid, CHANGE).map_err(SandboxError::failed)?;
    }
    drop(lock);
    // Windows changes `TEMP` and `TMP` to this folder, but it does not make the folder.
    let temporary = start.access.home.join("Packages").join(&name);
    fs::create_dir_all(temporary.join(r"AC\Temp")).map_err(SandboxError::failed)?;
    let job = JobObjectDropGuard::new().map_err(SandboxError::failed)?;
    let joined = job.assign_process_handle(HANDLE(OWN_PROCESS as *mut c_void));
    // If the job closes, Windows also stops this process. So it stays open until the
    // end, and then stops the programs that the program left behind.
    std::mem::forget(job);
    joined.map_err(SandboxError::failed)?;
    let rights = SecurityCapabilitiesBuilder::new(&container.sid)
        .build()
        .map_err(SandboxError::failed)?;
    let options = LaunchOptions {
        exe: start.program.clone().into(),
        cmdline: Some(command_line(start)?),
        cwd: Some(std::env::current_dir().map_err(SandboxError::failed)?),
        env: Some(std::env::vars_os().collect()),
        stdio: StdioConfig::Pipe,
        suspended: false,
        join_job: Some(JobLimits {
            memory_bytes: Some(LARGEST_PROCESS),
            cpu_rate_percent: None,
            kill_on_job_close: true,
        }),
        startup_timeout: None,
    };
    let mut program =
        launch_in_container_with_io(&rights, &options).map_err(SandboxError::failed)?;
    drop(program.stdin.take());
    let output = program
        .stdout
        .take()
        .map(|from| pass_on(from, io::stdout()));
    let errors = program
        .stderr
        .take()
        .map(|from| pass_on(from, io::stderr()));
    let code = program.wait(None).map_err(SandboxError::failed)?;
    for copy in [output, errors].into_iter().flatten() {
        // The output of a stopped program can end early.
        let _ = copy.join();
    }
    // The permissions of the files stay, but they are only for this container.
    let _ = container.delete();
    Ok(code)
}

/// Two launchers can change the permissions of the same Python at the same time. Each one
/// reads the list and writes a new one, so without a lock an entry can go.
fn lock_permissions(start: &Start) -> io::Result<File> {
    let file = File::options()
        .create(true)
        .truncate(false)
        .write(true)
        .open(start.access.home.with_file_name(LOCK))?;
    file.lock()?;
    Ok(file)
}

fn pass_on(
    mut from: impl Read + Send + 'static,
    mut to: impl Write + Send + 'static,
) -> thread::JoinHandle<io::Result<()>> {
    thread::spawn(move || {
        io::copy(&mut from, &mut to)?;
        to.flush()
    })
}

fn resource(path: &std::path::Path) -> ResourcePath {
    if path.is_dir() {
        ResourcePath::Directory(path.to_path_buf())
    } else {
        ResourcePath::File(path.to_path_buf())
    }
}

/// Projects have different names, so the tests of one project cannot read the files of
/// a different project. The same project always has the same name, so the list of the
/// permissions of a file stays short.
fn name(start: &Start) -> String {
    let mut hasher = DefaultHasher::new();
    start.access.read.hash(&mut hasher);
    format!("Presswork.Tests.{:016x}", hasher.finish())
}

/// Windows gives a program one text, and the program divides it into its arguments.
fn command_line(start: &Start) -> Result<String, SandboxError> {
    let mut line = String::new();
    for argument in [start.program.as_os_str()]
        .into_iter()
        .chain(start.arguments.iter().map(AsRef::as_ref))
    {
        let argument = argument
            .to_str()
            .ok_or(SandboxError::NotSupported(NOT_TEXT))?;
        if !line.is_empty() {
            line.push(' ');
        }
        push_argument(&mut line, argument);
    }
    Ok(line)
}

/// A backslash is a usual sign, but not before a quotation mark.
fn push_argument(line: &mut String, argument: &str) {
    line.push('"');
    let mut slashes = 0;
    for sign in argument.chars() {
        if sign == '\\' {
            slashes += 1;
            continue;
        }
        let count = if sign == '"' {
            2 * slashes + 1
        } else {
            slashes
        };
        line.extend(std::iter::repeat_n('\\', count));
        line.push(sign);
        slashes = 0;
    }
    line.extend(std::iter::repeat_n('\\', 2 * slashes));
    line.push('"');
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_gets_its_arguments_without_a_change() {
        let mut line = String::new();
        for argument in ["a b", "", r"C:\ink\", r#"say "ink""#, r#"\""#] {
            push_argument(&mut line, argument);
            line.push(' ');
        }

        assert_eq!(line, r#""a b" "" "C:\ink\\" "say \"ink\"" "\\\"" "#);
    }
}
