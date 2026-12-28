use std::io;
use std::path::{Path, PathBuf};

use presswork_project::MANIFEST;
use presswork_python::{Runner, has_tests, serve};
use presswork_toolchain::{Client, ToolchainError, Uv, block_on};

use crate::cli::Tests;
use crate::i18n::FluentArgs;
use crate::run::{Console, Failed, USER_AGENT, data_folder};

const PACKAGE: &str = "typst.toml";
const MEGABYTE: u64 = 1_000_000;

/// Runs pytest in the terminal of the user.
pub(crate) fn test(tests: &Tests, console: &mut Console<'_>) -> Result<(), Failed> {
    let stopped = |console: &mut Console<'_>, error: &dyn std::fmt::Display| {
        let mut args = FluentArgs::new();
        args.set("error", error.to_string());
        console.fail("test-stopped", &args)
    };
    let root = std::path::absolute(&tests.folder).map_err(|error| stopped(console, &error))?;
    let shown = |id: &str, console: &mut Console<'_>| {
        let mut args = FluentArgs::new();
        args.set("folder", tests.folder.display().to_string());
        console.fail(id, &args)
    };
    if ![MANIFEST, PACKAGE]
        .iter()
        .any(|name| root.join(name).is_file())
    {
        return Err(shown("test-no-project", console));
    }
    if !tests.set_up && !has_tests(&root) {
        return Err(shown("test-none", console));
    }
    let runner = runner(tests.uv.as_deref(), console)
        .and_then(|runner| runner.map_err(|error| stopped(console, &error)))?;
    let mut saves = false;
    if tests.set_up {
        let written = block_on(runner.set_up(&root, |note| console.note(note)))
            .map_err(|error| stopped(console, &error))?
            .map_err(|error| stopped(console, &error))?;
        // The first run saves the measurements that later runs compare with. The
        // measurements of tests that were there stay.
        saves = written.iter().any(|file| file.starts_with("tests"));
        for file in written {
            console.wrote(&tests.folder.join(file));
        }
    }
    let status = block_on(runner.command(&root, |note| console.note(note)))
        .map_err(|error| stopped(console, &error))?
        .map_err(|error| stopped(console, &error))?
        .args(saves.then_some("--record"))
        .args(&tests.pytest)
        .status()
        .map_err(|error| stopped(console, &error))?;
    if status.success() {
        Ok(())
    } else {
        Err(Failed)
    }
}

fn runner(
    uv: Option<&Path>,
    console: &mut Console<'_>,
) -> Result<Result<Runner, ToolchainError>, Failed> {
    let (Some(folder), Some(programs)) = (data_folder("python"), data_folder("uv")) else {
        return Err(console.fail("test-no-folder", &FluentArgs::new()));
    };
    let installed = uv.map_or_else(|| install(programs, console), |uv| Ok(uv.to_path_buf()));
    Ok(installed.and_then(|uv| {
        let program = std::env::current_exe()
            .map_err(|error| ToolchainError::Interrupted(error.to_string()))?;
        Ok(Runner {
            uv,
            folder,
            engine: vec![program.to_string_lossy().into_owned(), "engine".to_owned()],
        })
    }))
}

fn install(folder: PathBuf, console: &mut Console<'_>) -> Result<PathBuf, ToolchainError> {
    let uv = Uv::new(folder)?;
    if let Some(program) = uv.program() {
        return Ok(program);
    }
    if let Some(bytes) = uv.missing_bytes() {
        let mut args = FluentArgs::new();
        args.set("program", "uv");
        args.set("size", bytes.div_ceil(MEGABYTE));
        console.tell("verify-download", &args);
    }
    let client = Client::new(USER_AGENT)?;
    block_on(uv.install(&client, |_| {})).flatten()
}

/// Typesets the documents of the tests until the tests close the input.
pub(crate) fn engine(console: &mut Console<'_>) -> Result<(), Failed> {
    let output = io::BufWriter::new(io::stdout().lock());
    serve(io::stdin().lock(), output, USER_AGENT).map_err(|error| {
        let mut args = FluentArgs::new();
        args.set("error", error.to_string());
        console.fail("test-stopped", &args)
    })
}

#[cfg(test)]
mod tests {
    use clap::Parser as _;

    use crate::cli::Cli;
    use crate::run::{FAILURE, run};

    fn error(files: &[&str]) -> String {
        let folder = tempfile::tempdir().unwrap();
        for file in files {
            std::fs::write(folder.path().join(file), "").unwrap();
        }
        let path = folder.path().display().to_string();
        let cli = Cli::try_parse_from(["presswork-cli", "test", "--uv", "uv", &path]).unwrap();
        let mut errors = Vec::new();
        assert_eq!(run(&cli, &mut Vec::new(), &mut errors), FAILURE);
        String::from_utf8(errors).unwrap()
    }

    #[test]
    fn a_folder_needs_a_project_and_its_tests() {
        assert!(error(&[]).contains("has no presswork.toml or typst.toml"));
        assert!(error(&["presswork.toml"]).contains("use --set-up"));
        assert!(error(&["typst.toml"]).contains("use --set-up"));
    }

    /// The options of pytest after a setup of a book that has these files.
    #[cfg(unix)]
    fn options_after_the_setup(files: &[(&str, &str)]) -> String {
        use std::fs;
        use std::os::unix::fs::PermissionsExt as _;

        let folder = tempfile::tempdir().unwrap();
        let book = folder.path().join("book");
        fs::create_dir_all(book.join("tests")).unwrap();
        for (name, text) in files.iter().chain(&[("presswork.toml", "")]) {
            fs::write(book.join(name), text).unwrap();
        }
        let uv = folder.path().join("uv");
        let python = "#!/bin/sh\\necho \"$@\" > options\\n";
        let script = format!(
            "#!/bin/sh\nmkdir -p .venv/bin\nprintf '{python}' > .venv/bin/python\nchmod +x .venv/bin/python\n"
        );
        fs::write(&uv, script).unwrap();
        fs::set_permissions(&uv, fs::Permissions::from_mode(0o755)).unwrap();
        let [uv, path] = [&uv, &book].map(|path| path.display().to_string());
        let cli = Cli::try_parse_from(["presswork-cli", "test", "--set-up", "--uv", &uv, &path]);
        run(&cli.unwrap(), &mut Vec::new(), &mut Vec::new());
        fs::read_to_string(book.join("options")).unwrap()
    }

    #[cfg(unix)]
    #[test]
    fn the_setup_saves_measurements_only_for_the_tests_that_it_writes() {
        let own = [("tests/test_own.py", "def test_a(): pass\n")];

        assert!(options_after_the_setup(&[]).contains("--record"));
        assert!(!options_after_the_setup(&own).contains("--record"));
    }
}
