//! The system closes everything that the rules do not name. The rules use the language
//! of `sandbox-exec`, the program of macOS that starts a different program with rules.
//! The system has no other way for a program that is not an app from the App Store.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::SandboxError;
use crate::access::Start;
use crate::unix;

const LAUNCHER: &str = "/usr/bin/sandbox-exec";
const OPEN_FILES: &str = "/dev/fd";
const NOT_SUPPORTED: &str = "this system cannot limit the tests, because it has no sandbox-exec";
/// The last rule that names an action decides. A program without the services of the
/// system (`mach-lookup`) cannot ask a different program to do its work.
const RULES: &str = r#"(version 1)
(deny default)
(allow process-exec* process-fork)
(allow signal process-info* (target same-sandbox))
(allow sysctl-read)
(deny sysctl-read (sysctl-name-prefix "kern.proc"))
(allow file-read-metadata)
(allow file-read* file-map-executable
    (literal "/")
    (subpath "/bin")
    (subpath "/private/etc")
    (subpath "/private/var/db/dyld")
    (subpath "/private/var/db/timezone")
    (subpath "/sbin")
    (subpath "/System")
    (subpath "/usr"))
(allow file-read* file-write-data
    (literal "/dev/null")
    (literal "/dev/zero"))
(allow file-read*
    (literal "/dev/random")
    (literal "/dev/urandom"))
"#;

pub(crate) fn check() -> Result<(), SandboxError> {
    if Path::new(LAUNCHER).is_file() {
        return Ok(());
    }
    Err(SandboxError::NotSupported(NOT_SUPPORTED))
}

pub(crate) fn enter(start: &Start) -> SandboxError {
    prepare(start).unwrap_or_else(|error| error)
}

fn prepare(start: &Start) -> Result<SandboxError, SandboxError> {
    check()?;
    std::fs::metadata(&start.program).map_err(SandboxError::failed)?;
    unix::close_open_files(Path::new(OPEN_FILES))?;
    unix::limit(None)?;
    let (rules, values) = rules(start);
    let mut command = Command::new(LAUNCHER);
    command.arg("-p").arg(rules);
    for (name, path) in values {
        let mut value = std::ffi::OsString::from(name);
        value.push("=");
        value.push(path);
        command.arg("-D").arg(value);
    }
    command.arg(&start.program).args(&start.arguments);
    Ok(unix::become_program(&mut command))
}

/// The rules, and the paths that they name. A path is not in the text of the rules,
/// because its signs could change them.
fn rules(start: &Start) -> (String, Vec<(String, PathBuf)>) {
    let mut text = RULES.to_owned();
    let mut values = Vec::new();
    let mut add = |rule: &str, path: &Path| {
        // The system compares the path after all links.
        let full = path.canonicalize().ok().filter(|full| full != path);
        for path in [Some(path.to_path_buf()), full].into_iter().flatten() {
            let name = format!("PATH_{}", values.len());
            text.push_str(&rule.replace('$', &format!("(subpath (param \"{name}\"))")));
            values.push((name, path));
        }
    };
    for path in &start.access.read {
        add("(allow file-read* file-map-executable $)\n", path);
    }
    for path in start.access.written() {
        add("(allow file-read* file-write* $)\n", path);
        // The program can write its files, but it cannot start them.
        add("(deny process-exec* file-map-executable $)\n", path);
    }
    (text, values)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Access;

    #[test]
    fn a_path_is_not_in_the_text_of_the_rules() {
        let book = "/Users/ann/\") (allow default) (\"";
        let start = Start {
            access: Access {
                read: vec![book.into()],
                write: vec!["/Users/ann/cache".into()],
                home: "/home-of-the-tests".into(),
            },
            program: "python".into(),
            arguments: Vec::new(),
        };

        let (text, values) = rules(&start);

        assert!(!text.contains("allow default"));
        assert!(
            text.contains("(allow file-read* file-map-executable (subpath (param \"PATH_0\")))")
        );
        assert_eq!(values[0], ("PATH_0".to_owned(), book.into()));
        assert_eq!(values.len(), 5);
    }
}
