use std::path::Path;
use std::process::Command;

use crate::clipboard_image::{self, Pasted};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Opener {
    pub(crate) link: fn(&str) -> bool,
    pub(crate) file: fn(&Path) -> bool,
    pub(crate) folder: fn(&Path) -> bool,
    pub(crate) clipboard: fn() -> Option<Pasted>,
}

impl Opener {
    pub(crate) const SYSTEM: Self = Self {
        link: open,
        file: open_file,
        folder: show_in_folder,
        clipboard: clipboard_image::read,
    };
}

impl Default for Opener {
    fn default() -> Self {
        Self {
            link: |_| false,
            file: |_| false,
            folder: |_| false,
            clipboard: || None,
        }
    }
}

pub(crate) fn is_web_link(url: &str) -> bool {
    url.strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .is_some_and(|rest| {
            !rest.is_empty()
                && !url
                    .chars()
                    .any(|character| character.is_whitespace() || character.is_control())
        })
}

pub(crate) fn open(url: &str) -> bool {
    if !is_web_link(url) {
        return false;
    }
    let mut command = opener();
    match command.arg(url).spawn() {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, "The link did not open");
            false
        }
    }
}

pub(crate) fn open_file(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    match opener().arg(path).spawn() {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "The file did not open");
            false
        }
    }
}

/// Shows a file in its folder, or opens a folder.
fn show_in_folder(path: &Path) -> bool {
    let mut command = if path.is_dir() {
        let mut command = opener();
        command.arg(path);
        command
    } else if path.is_file() {
        folder_command(path)
    } else {
        return false;
    };
    match command.spawn() {
        Ok(_) => true,
        Err(error) => {
            tracing::warn!(%error, path = %path.display(), "The folder did not open");
            false
        }
    }
}

#[cfg(windows)]
fn folder_command(path: &Path) -> Command {
    use std::os::windows::process::CommandExt;
    let mut command = Command::new("explorer");
    command.raw_arg(format!("/select,\"{}\"", path.display()));
    command
}

#[cfg(target_os = "macos")]
fn folder_command(path: &Path) -> Command {
    let mut command = Command::new("open");
    command.arg("-R").arg(path);
    command
}

#[cfg(not(any(windows, target_os = "macos")))]
fn folder_command(path: &Path) -> Command {
    let mut command = Command::new("xdg-open");
    command.arg(path.parent().unwrap_or(path));
    command
}

#[cfg(windows)]
fn opener() -> Command {
    let mut command = Command::new("rundll32");
    command.arg("url.dll,FileProtocolHandler");
    command
}

#[cfg(target_os = "macos")]
fn opener() -> Command {
    Command::new("open")
}

#[cfg(not(any(windows, target_os = "macos")))]
fn opener() -> Command {
    Command::new("xdg-open")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_that_is_gone_does_not_open() {
        let gone = Path::new("no-folder/no-file.pdf");

        assert!(!(Opener::SYSTEM.file)(gone));
        assert!(!(Opener::SYSTEM.folder)(gone));
        assert!(!(Opener::SYSTEM.link)("file:///etc"));
        let none = Opener::default();
        assert!(!(none.link)("https://typst.app") && !(none.file)(gone) && !(none.folder)(gone));
    }

    #[test]
    fn the_folder_command_names_the_file_or_its_folder() {
        let file = Path::new("out").join("My book.pdf");

        let command = format!("{:?}", folder_command(&file));

        assert!(command.contains("out"), "{command}");
    }

    #[test]
    fn only_web_links_open() {
        for url in ["https://typst.app/universe", "http://example.com/a?b=c&d=e"] {
            assert!(is_web_link(url), "{url}");
        }
        for url in [
            "file:///C:/Windows/System32/calc.exe",
            "javascript:alert(1)",
            "./docs/manual.md",
            "#usage",
            "https://example.com/a b",
            "https://example.com/\n",
            "https://",
            "",
        ] {
            assert!(!is_web_link(url), "{url:?}");
        }
    }
}
