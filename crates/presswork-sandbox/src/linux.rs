//! Landlock closes the files, and seccomp closes the calls to the kernel that reach
//! other programs and the network. An older kernel has no Landlock. There, bubblewrap
//! gives the program a view of the disk with only the permitted files.

mod calls;

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;

use landlock::{
    ABI, Access as _, AccessFs, AccessNet, BitFlags, CompatLevel, Compatible as _, Ruleset,
    RulesetAttr as _, RulesetCreatedAttr as _, RulesetError, RulesetStatus, Scope,
    path_beneath_rules,
};

use crate::SandboxError;
use crate::access::Start;
use crate::unix;

const OPEN_FILES: &str = "/proc/self/fd";
const BUBBLEWRAP: [&str; 2] = ["/usr/bin/bwrap", "/usr/local/bin/bwrap"];
/// Reports the launcher that bubblewrap already closed the files.
const INSIDE: &str = "inside-bubblewrap";
const NOT_SUPPORTED: &str = "this system cannot limit the tests. Update Linux to version 5.13 or later, or install bubblewrap";
/// The newest rights that this program knows. An older kernel uses the ones that it has.
const NEWEST: ABI = ABI::V10;
const SYSTEM: [&str; 12] = [
    "/bin",
    "/etc",
    "/gnu/store",
    "/lib",
    "/lib32",
    "/lib64",
    "/libx32",
    "/nix/store",
    "/sbin",
    "/sys/devices/system/cpu",
    "/usr",
    "/run/current-system/sw",
];
const DEVICES: [&str; 5] = [
    "/dev/full",
    "/dev/null",
    "/dev/random",
    "/dev/urandom",
    "/dev/zero",
];

/// Returns `true` if a program can start in the sandbox on this computer.
pub(crate) fn check() -> Result<(), SandboxError> {
    static IS_SUPPORTED: OnceLock<bool> = OnceLock::new();
    if *IS_SUPPORTED.get_or_init(|| has_landlock() || bubblewrap().is_some()) {
        return Ok(());
    }
    Err(SandboxError::NotSupported(NOT_SUPPORTED))
}

pub(crate) fn enter(start: &Start) -> SandboxError {
    prepare(start, has_landlock()).unwrap_or_else(|error| error)
}

/// The way of an older kernel, for the tests.
#[cfg(test)]
pub(crate) fn enter_without_landlock(start: &Start) -> SandboxError {
    prepare(start, false).unwrap_or_else(|error| error)
}

fn prepare(start: &Start, has_landlock: bool) -> Result<SandboxError, SandboxError> {
    unix::close_open_files(Path::new(OPEN_FILES))?;
    let is_inside = std::env::var_os(INSIDE).is_some();
    if !is_inside && !has_landlock {
        let program = bubblewrap().ok_or(SandboxError::NotSupported(NOT_SUPPORTED))?;
        let folder = std::env::current_dir().map_err(SandboxError::failed)?;
        let own = std::env::current_exe().map_err(SandboxError::failed)?;
        let mut command = Command::new(program);
        command
            .args(view(start, &own, &folder))
            .arg(own)
            .args(std::env::args_os().skip(1));
        return Ok(unix::become_program(&mut command));
    }
    unix::limit(half_of_the_memory())?;
    if !is_inside {
        let status = close_other_files(start).map_err(SandboxError::failed)?;
        if status == RulesetStatus::NotEnforced {
            return Err(SandboxError::NotSupported(NOT_SUPPORTED));
        }
    }
    calls::close()?;
    let mut command = Command::new(&start.program);
    command.args(&start.arguments).env_remove(INSIDE);
    Ok(unix::become_program(&mut command))
}

fn has_landlock() -> bool {
    Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(ABI::V1))
        .and_then(Ruleset::create)
        .is_ok()
}

fn close_other_files(start: &Start) -> Result<RulesetStatus, RulesetError> {
    let read = AccessFs::from_read(NEWEST);
    let devices = AccessFs::ReadFile | AccessFs::WriteFile;
    // The program can write its files, but it cannot start them.
    let write: BitFlags<AccessFs> = AccessFs::from_all(NEWEST)
        & !(AccessFs::Execute
            | AccessFs::IoctlDev
            | AccessFs::MakeBlock
            | AccessFs::MakeChar
            | AccessFs::MakeSock
            | AccessFs::ResolveUnix);
    let restriction = Ruleset::default()
        .handle_access(AccessFs::from_all(NEWEST))?
        .handle_access(AccessNet::from_all(NEWEST))?
        .scope(Scope::from_all(NEWEST))?
        .create()?
        .add_rules(path_beneath_rules(SYSTEM, read))?
        .add_rules(path_beneath_rules(&start.access.read, read))?
        .add_rules(path_beneath_rules(DEVICES, devices))?
        .add_rules(path_beneath_rules(start.access.written(), write))?
        .restrict_self()?;
    Ok(restriction.ruleset)
}

fn half_of_the_memory() -> Option<u64> {
    let text = fs::read_to_string("/proc/meminfo").ok()?;
    let kilobytes: u64 = text
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))?
        .trim()
        .strip_suffix("kB")?
        .trim()
        .parse()
        .ok()?;
    Some(kilobytes * 1024 / 2)
}

/// The path of bubblewrap, if it can start a program here. Some systems do not permit
/// this.
pub(crate) fn bubblewrap() -> Option<PathBuf> {
    let program = BUBBLEWRAP
        .iter()
        .map(PathBuf::from)
        .find(|path| path.is_file())?;
    let works = Command::new(&program)
        .args(["--unshare-all", "--ro-bind", "/", "/", "/usr/bin/true"])
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    works.then_some(program)
}

/// The arguments that make bubblewrap show only the permitted files.
fn view(start: &Start, own: &Path, folder: &Path) -> Vec<OsString> {
    let mut arguments: Vec<OsString> = [
        "--unshare-all",
        "--die-with-parent",
        "--proc",
        "/proc",
        "--dev",
        "/dev",
        "--setenv",
        INSIDE,
        "1",
    ]
    .map(OsString::from)
    .to_vec();
    let mut show = |option: &str, path: &Path| {
        arguments.extend([option.into(), path.into(), path.into()]);
    };
    let system = SYSTEM.iter().map(Path::new);
    for path in system.chain(start.access.read.iter().map(PathBuf::as_path)) {
        show("--ro-bind-try", path);
    }
    show("--ro-bind", own);
    for folder in start.access.written() {
        show("--bind", folder);
    }
    arguments.extend([
        "--remount-ro".into(),
        "/".into(),
        "--chdir".into(),
        folder.into(),
        "--".into(),
    ]);
    arguments
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Access;

    #[test]
    fn bubblewrap_shows_the_permitted_files_and_no_home_folder() {
        let start = Start {
            access: Access {
                read: vec!["/home/ann/book".into()],
                write: vec!["/data/cache".into()],
                home: "/tmp/home".into(),
            },
            program: "python".into(),
            arguments: Vec::new(),
        };

        let arguments = view(
            &start,
            Path::new("/opt/presswork"),
            Path::new("/home/ann/book"),
        );

        let shown: Vec<&str> = arguments
            .windows(2)
            .filter(|pair| pair[0].to_string_lossy().contains("bind"))
            .filter_map(|pair| pair[1].to_str())
            .filter(|path| !SYSTEM.contains(path))
            .collect();
        assert_eq!(
            shown,
            [
                "/home/ann/book",
                "/opt/presswork",
                "/tmp/home",
                "/data/cache"
            ]
        );
        assert!(arguments.contains(&"--unshare-all".into()));
    }

    #[test]
    fn half_of_the_memory_is_a_limit_that_python_can_use() {
        assert!(half_of_the_memory().unwrap() > 256 * 1024 * 1024);
    }
}
