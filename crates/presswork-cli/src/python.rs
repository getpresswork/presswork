use std::ffi::OsString;
use std::io;
use std::path::{Path, PathBuf};

use presswork_project::{MANIFEST, Project, Repositories};
use presswork_python::{Runner, enter_sandbox, has_tests, serve};
use presswork_toolchain::{Client, ToolchainError, Uv, block_on};

use crate::cli::Tests;
use crate::i18n::FluentArgs;
use crate::packages::{self, Access};
use crate::run::{Console, Failed, USER_AGENT, data_folder};

const PACKAGE: &str = "typst.toml";
/// The option of the plugin that saves the measurements.
const RECORD: &str = "--record";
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
    let runner = runner(&root, tests.uv.as_deref(), console)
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
    let mut ready = block_on(runner.tests(&root, |note| console.note(note)))
        .map_err(|error| stopped(console, &error))?
        .map_err(|error| stopped(console, &error))?;
    let status = ready
        .command
        .args(saves.then_some(RECORD))
        .args(&tests.pytest)
        .status()
        .map_err(|error| stopped(console, &error))?;
    if saves || tests.pytest.iter().any(|option| option == RECORD) {
        ready
            .keep_records()
            .map_err(|error| stopped(console, &error))?;
    }
    if status.success() {
        Ok(())
    } else {
        Err(Failed)
    }
}

fn runner(
    root: &Path,
    uv: Option<&Path>,
    console: &mut Console<'_>,
) -> Result<Result<Runner, ToolchainError>, Failed> {
    let (Some(folder), Some(programs)) = (data_folder("python"), data_folder("uv")) else {
        return Err(console.fail("test-no-folder", &FluentArgs::new()));
    };
    let access = Access::of_environment(console)?;
    // A folder with a package and its tests has no project file.
    let repositories = Project::open(root).map_or_else(
        |_| Repositories::default(),
        |project| project.manifest().packages.clone(),
    );
    let installed = uv.map_or_else(|| install(programs, console), |uv| Ok(uv.to_path_buf()));
    Ok(installed.and_then(|uv| {
        let program = std::env::current_exe()
            .map_err(|error| ToolchainError::Interrupted(error.to_string()))?;
        let own = |command: &str| vec![program.to_string_lossy().into_owned(), command.to_owned()];
        Ok(Runner {
            uv,
            folder,
            engine: own("engine"),
            launcher: own("sandbox"),
            packages: packages::folders(&repositories),
            downloader: Some(packages::downloader(access, &repositories)),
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
pub(crate) fn engine(packages: &[PathBuf], console: &mut Console<'_>) -> Result<(), Failed> {
    let output = io::BufWriter::new(io::stdout().lock());
    serve(io::stdin().lock(), output, packages.to_vec()).map_err(|error| {
        let mut args = FluentArgs::new();
        args.set("error", error.to_string());
        console.fail("test-stopped", &args)
    })
}

/// Becomes a program with only the rights in the arguments.
pub(crate) fn sandbox(arguments: &[OsString], console: &mut Console<'_>) -> Result<(), Failed> {
    let error = enter_sandbox(arguments.iter().cloned());
    let mut args = FluentArgs::new();
    args.set("error", error.to_string());
    Err(console.fail("test-stopped", &args))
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
        assert_eq!(
            run(&cli, crate::i18n::english(), &mut Vec::new(), &mut errors),
            FAILURE
        );
        String::from_utf8(errors).unwrap()
    }

    #[test]
    fn a_folder_needs_a_project_and_its_tests() {
        assert!(error(&[]).contains("has no presswork.toml or typst.toml"));
        assert!(error(&["presswork.toml"]).contains("use --set-up"));
        assert!(error(&["typst.toml"]).contains("use --set-up"));
    }
}
