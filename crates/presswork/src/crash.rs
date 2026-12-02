use std::io;
use std::panic::PanicHookInfo;
use std::path::{Path, PathBuf};

const PREFIX: &str = "crash-";
const SUFFIX: &str = ".log";
const MARKER: &str = "last-crash";

pub(crate) struct Crash<'a> {
    pub(crate) message: &'a str,
    pub(crate) location: Option<String>,
    pub(crate) thread: &'a str,
    pub(crate) backtrace: &'a str,
    pub(crate) at: jiff::Timestamp,
}

pub(crate) fn report(crash: &Crash<'_>) -> String {
    format!(
        "Presswork {} stopped because of an error.\nTime: {}\nSystem: {} {}\nThread: {}\nPlace: {}\nError: {}\n\nBacktrace:\n{}\n",
        env!("CARGO_PKG_VERSION"),
        crash.at.strftime("%Y-%m-%dT%H:%M:%SZ"),
        std::env::consts::OS,
        std::env::consts::ARCH,
        crash.thread,
        crash.location.as_deref().unwrap_or("unknown"),
        crash.message,
        crash.backtrace,
    )
}

pub(crate) fn file_name(at: jiff::Timestamp) -> String {
    format!("{PREFIX}{}{SUFFIX}", at.strftime("%Y-%m-%dT%H%M%SZ"))
}

pub(crate) fn is_crash_file(name: &str) -> bool {
    name.starts_with(PREFIX) && name.ends_with(SUFFIX)
}

pub(crate) fn write(folder: &Path, crash: &Crash<'_>) -> io::Result<PathBuf> {
    std::fs::create_dir_all(folder)?;
    let path = folder.join(file_name(crash.at));
    std::fs::write(&path, report(crash))?;
    std::fs::write(folder.join(MARKER), file_name(crash.at))?;
    Ok(path)
}

pub(crate) fn take_marker(folder: &Path) -> bool {
    std::fs::remove_file(folder.join(MARKER)).is_ok()
}

fn message(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "an error without a message".to_owned())
}

pub(crate) fn install(folder: Option<PathBuf>) {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let message = message(info);
        let location = info
            .location()
            .map(|location| format!("{}:{}", location.file(), location.line()));
        let thread = std::thread::current();
        let backtrace = std::backtrace::Backtrace::force_capture().to_string();
        tracing::error!(
            error = %message,
            place = location.as_deref().unwrap_or("unknown"),
            "Presswork stopped because of an error"
        );
        if let Some(folder) = &folder {
            let crash = Crash {
                message: &message,
                location,
                thread: thread.name().unwrap_or("unnamed"),
                backtrace: &backtrace,
                at: jiff::Timestamp::now(),
            };
            let _ = write(folder, &crash);
        }
        previous(info);
    }));
}

#[cfg(test)]
mod tests {
    use super::*;

    fn crash(at: &str) -> Crash<'static> {
        Crash {
            message: "index out of bounds",
            location: Some("crates/presswork/src/app.rs:12".to_owned()),
            thread: "main",
            backtrace: "0: presswork::app::App::update",
            at: at.parse().unwrap(),
        }
    }

    #[test]
    fn a_report_tells_the_version_the_place_the_error_and_the_backtrace() {
        let text = report(&crash("2026-12-01T10:15:00Z"));

        for line in [
            concat!(
                "Presswork ",
                env!("CARGO_PKG_VERSION"),
                " stopped because of an error."
            ),
            "Time: 2026-12-01T10:15:00Z",
            "Thread: main",
            "Place: crates/presswork/src/app.rs:12",
            "Error: index out of bounds",
            "0: presswork::app::App::update",
        ] {
            assert!(text.contains(line), "{line} is not in:\n{text}");
        }
    }

    #[test]
    fn a_crash_file_has_the_time_in_its_name() {
        let name = file_name("2026-12-01T10:15:00Z".parse().unwrap());

        assert_eq!(name, "crash-2026-12-01T101500Z.log");
        assert!(is_crash_file(&name));
        assert!(!is_crash_file("presswork.2026-12-01.log"));
    }

    #[test]
    fn a_written_crash_leaves_a_report_and_a_marker_for_one_start() {
        let folder = tempfile::tempdir().unwrap();
        let logs = folder.path().join("logs");

        let path = write(&logs, &crash("2026-12-01T10:15:00Z")).unwrap();

        assert!(
            std::fs::read_to_string(path)
                .unwrap()
                .contains("index out of bounds")
        );
        assert!(take_marker(&logs));
        assert!(!take_marker(&logs));
    }
}
