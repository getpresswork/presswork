//! Runs a program that Presswork does not trust.
//!
//! The program can read the files that it needs, and it can write in one folder. It
//! cannot reach other files, the network, or other programs. Presswork starts itself
//! again as the launcher. The launcher starts the program without these rights, so the
//! program and all programs that it starts have the same limits.

mod access;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
mod other;
#[cfg(test)]
mod tests;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::ffi::OsString;
use std::path::Path;
use std::process::Command;

#[cfg(windows)]
use self::windows as system;
pub use access::Access;
#[cfg(target_os = "linux")]
use linux as system;
#[cfg(target_os = "macos")]
use macos as system;
#[cfg(not(any(target_os = "linux", target_os = "macos", windows)))]
use other as system;

#[derive(Debug, thiserror::Error)]
pub enum SandboxError {
    /// Without a sandbox, the program does not start.
    #[error("{0}")]
    NotSupported(&'static str),
    #[error("the sandbox did not start: {0}")]
    Failed(String),
}

impl SandboxError {
    /// The message has all reasons, because the last one often has the only number.
    fn failed(error: impl std::error::Error) -> Self {
        let mut words = error.to_string();
        let mut reason = error.source();
        while let Some(error) = reason {
            let more = error.to_string();
            if !words.contains(&more) {
                words = format!("{words}: {more}");
            }
            reason = error.source();
        }
        Self::Failed(words)
    }
}

/// Starts programs in the sandbox.
#[derive(Debug, Clone)]
pub struct Sandbox {
    launcher: Vec<OsString>,
}

impl Sandbox {
    /// The launcher is a program of Presswork with an argument that makes it call
    /// [`enter`].
    pub fn new(launcher: impl IntoIterator<Item = impl Into<OsString>>) -> Self {
        Self {
            launcher: launcher.into_iter().map(Into::into).collect(),
        }
    }

    /// The command that starts a program in the sandbox. Its environment is empty.
    pub fn command(&self, access: &Access, program: &Path) -> Result<Command, SandboxError> {
        system::check()?;
        let mut launcher = self.launcher.iter();
        let name = launcher
            .next()
            .ok_or(SandboxError::NotSupported("the sandbox has no launcher"))?;
        let mut command = Command::new(name);
        command
            .args(launcher)
            .args(access.arguments())
            .arg(program)
            .env_clear()
            .envs(access::environment(&access.home));
        Ok(command)
    }
}

/// Starts the program in the arguments with only the rights that the arguments name.
/// This process becomes the program or ends with it. The function returns only if the
/// program did not start. On Windows, other threads write the words of the program, so
/// the caller must not lock the output.
#[must_use]
pub fn enter(arguments: impl IntoIterator<Item = OsString>) -> SandboxError {
    match access::parse(arguments) {
        Some(start) => system::enter(&start),
        None => SandboxError::NotSupported("the arguments of the sandbox are not correct"),
    }
}

/// Stops a program and all programs that it started, if it is the leader of its
/// process group. On Windows, these programs end with the launcher.
pub fn stop_group(id: u32) {
    #[cfg(unix)]
    unix::stop_group(id);
    #[cfg(not(unix))]
    let _ = id;
}
