use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The arguments before the folders to write, and before the program.
const WRITE: &str = "write";
const START: &str = "start";
const KEPT: [&str; 10] = [
    "COLORTERM",
    "COLUMNS",
    "LANG",
    "LC_ALL",
    "LC_CTYPE",
    "LINES",
    "NO_COLOR",
    "SOURCE_DATE_EPOCH",
    "TERM",
    "TZ",
];

/// The files that a program can reach, together with the files of the system that each
/// program needs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Access {
    /// The program can read and start these files, and all files in these folders.
    pub read: Vec<PathBuf>,
    /// The program can change the files in these folders.
    pub write: Vec<PathBuf>,
    /// The home folder of the program, which it can also change.
    pub home: PathBuf,
}

/// What the launcher reads from its arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Start {
    pub(crate) access: Access,
    pub(crate) program: OsString,
    pub(crate) arguments: Vec<OsString>,
}

impl Access {
    pub(crate) fn arguments(&self) -> Vec<OsString> {
        let mut arguments = vec![OsString::from(&self.home)];
        arguments.extend(self.read.iter().map(OsString::from));
        arguments.push(WRITE.into());
        arguments.extend(self.write.iter().map(OsString::from));
        arguments.push(START.into());
        arguments
    }

    /// The folders with files that the program can change.
    pub(crate) fn written(&self) -> impl Iterator<Item = &Path> {
        [&self.home]
            .into_iter()
            .chain(&self.write)
            .map(PathBuf::as_path)
    }
}

/// Each path is absolute, so it cannot be the word before the program.
pub(crate) fn parse(arguments: impl IntoIterator<Item = OsString>) -> Option<Start> {
    let mut arguments = arguments.into_iter();
    let home = arguments.next().map(PathBuf::from)?;
    let read = paths_before(&mut arguments, WRITE)?;
    let write = paths_before(&mut arguments, START)?;
    if !home.is_absolute() {
        return None;
    }
    Some(Start {
        access: Access { read, write, home },
        program: arguments.next()?,
        arguments: arguments.collect(),
    })
}

fn paths_before(
    arguments: &mut impl Iterator<Item = OsString>,
    word: &str,
) -> Option<Vec<PathBuf>> {
    arguments
        .take_while(|argument| argument != word)
        .map(|argument| Some(PathBuf::from(argument)).filter(|path| path.is_absolute()))
        .collect()
}

/// The variables of a program in the sandbox. A variable of the person can have a
/// password, so the program gets only the ones for the language and the terminal.
pub(crate) fn environment(home: &Path) -> Vec<(OsString, OsString)> {
    let kept = KEPT
        .into_iter()
        .chain(SYSTEM)
        .filter_map(|name| Some((name.into(), std::env::var_os(name)?)));
    let homes = HOMES
        .into_iter()
        .map(|name| (name.into(), home.as_os_str().to_owned()));
    kept.chain(homes).chain(fixed()).collect()
}

#[cfg(unix)]
const SYSTEM: [&str; 0] = [];
#[cfg(windows)]
const SYSTEM: [&str; 5] = [
    "ComSpec",
    "NUMBER_OF_PROCESSORS",
    "PATHEXT",
    "SystemDrive",
    "SystemRoot",
];

#[cfg(unix)]
const HOMES: [&str; 2] = ["HOME", "TMPDIR"];
#[cfg(windows)]
const HOMES: [&str; 5] = ["APPDATA", "LOCALAPPDATA", "TEMP", "TMP", "USERPROFILE"];

#[cfg(unix)]
fn fixed() -> Vec<(OsString, OsString)> {
    [
        ("PATH", "/usr/local/bin:/usr/bin:/bin"),
        ("USER", "sandbox"),
        ("LOGNAME", "sandbox"),
    ]
    .map(|(name, value)| (name.into(), value.into()))
    .to_vec()
}

#[cfg(windows)]
fn fixed() -> Vec<(OsString, OsString)> {
    let mut path = std::env::var_os("SystemRoot").unwrap_or_default();
    path.push("\\System32");
    vec![
        ("PATH".into(), path),
        ("USERNAME".into(), "sandbox".into()),
        // `rappct` tells why a program did not start only with this variable. The error that
        // it returns always has the number 203, which is not the reason.
        ("RAPPCT_DEBUG_LAUNCH".into(), "1".into()),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn absolute(name: &str) -> PathBuf {
        std::env::temp_dir().join(name)
    }

    #[test]
    fn the_launcher_reads_the_same_access() {
        let access = Access {
            read: vec![absolute("book"), absolute(START)],
            write: vec![absolute(WRITE)],
            home: absolute("home"),
        };
        let mut arguments = access.arguments();
        arguments.extend(["python", "-m", START].map(OsString::from));

        let start = parse(arguments).unwrap();

        assert_eq!(start.access, access);
        assert_eq!(start.program, "python");
        assert_eq!(start.arguments, ["-m", START]);
    }

    #[test]
    fn a_relative_path_or_a_missing_program_does_not_start() {
        let home = absolute("home").into_os_string();
        let words = |words: &[&str]| {
            let words = words.iter().map(OsString::from);
            [home.clone()].into_iter().chain(words).collect::<Vec<_>>()
        };

        for arguments in [
            vec![],
            words(&[WRITE, START]),
            words(&["book", WRITE, START, "python"]),
            words(&[WRITE, "cache", START, "python"]),
            words(&[START, "python"]),
        ] {
            assert_eq!(parse(arguments), None);
        }
    }

    #[test]
    fn the_folder_of_the_program_is_its_home() {
        let folder = absolute("home");
        let environment = environment(&folder);

        for home in HOMES {
            let place = environment.iter().find(|(name, _)| name == home).unwrap();
            assert_eq!(place.1, folder);
        }
    }
}
