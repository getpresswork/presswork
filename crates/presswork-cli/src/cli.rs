use std::ffi::OsString;
use std::path::PathBuf;

use clap::{Args, Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(
    name = "presswork-cli",
    version,
    about = "Build and check Presswork projects without the desktop application."
)]
pub(crate) struct Cli {
    #[command(subcommand)]
    pub(crate) command: Command,
}

#[derive(Debug, Clone, PartialEq, Eq, Subcommand)]
pub(crate) enum Command {
    #[command(about = "Compile the project and write the files of its export profiles.")]
    Build(Build),
    #[command(about = "Compile the project and find preflight problems. Write no files.")]
    Check(Target),
    #[command(about = "Write the Typst files of the project in the standard format.")]
    Format(Files),
    #[command(
        about = "Run the Python tests of the project. The first run downloads uv and Python."
    )]
    Test(Tests),
    #[command(
        about = "Publish a Typst package for an organization on a Presswork server.",
        long_about = "Publish a Typst package for an organization on a Presswork server. PRESSWORK_SERVER is the address of the server, and PRESSWORK_TOKEN is an access token of an administrator."
    )]
    PublishPackage(Publish),
    /// The Python tests start this command to typeset their documents.
    #[command(hide = true)]
    Engine { packages: Vec<PathBuf> },
    /// Starts the Python tests with limits.
    #[command(hide = true, disable_help_flag = true)]
    Sandbox {
        #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
        arguments: Vec<OsString>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub(crate) struct Tests {
    #[arg(
        long,
        help = "Write the files that a project needs for its tests, and add pytest. Files that are already there stay as they are."
    )]
    pub(crate) set_up: bool,
    #[arg(
        long,
        value_name = "PROGRAM",
        help = "Use this uv program. The default is the uv of the desktop application."
    )]
    pub(crate) uv: Option<PathBuf>,
    #[arg(
        value_name = "FOLDER",
        default_value = ".",
        help = "The folder of the project or of the Typst package."
    )]
    pub(crate) folder: PathBuf,
    #[arg(last = true, value_name = "OPTION", help = "Options for pytest.")]
    pub(crate) pytest: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub(crate) struct Publish {
    #[arg(
        long,
        value_name = "NAME",
        help = "The organization that gets the package. This is necessary only for an administrator of more than one."
    )]
    pub(crate) organization: Option<String>,
    #[arg(
        value_name = "FOLDER",
        default_value = ".",
        help = "The folder with the typst.toml file of the package."
    )]
    pub(crate) folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub(crate) struct Files {
    #[arg(
        long,
        help = "Write no files. Name the files that need a change, and fail if there are any."
    )]
    pub(crate) check: bool,
    #[arg(
        value_name = "FOLDER",
        default_value = ".",
        help = "The project folder."
    )]
    pub(crate) folder: PathBuf,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub(crate) struct Build {
    #[arg(
        long,
        help = "Check each PDF/A, PDF/UA, and EPUB file with veraPDF or EPUBCheck, and fail if a file does not agree with its standard. The first check downloads these programs."
    )]
    pub(crate) verify: bool,
    #[arg(
        long,
        value_name = "FOLDER",
        requires = "verify",
        help = "The folder for veraPDF and EPUBCheck. The default is the folder of the desktop application."
    )]
    pub(crate) checkers: Option<PathBuf>,
    #[arg(
        long,
        help = "Also write the ONIX file with the data of the book for shops, next to the main file. The book needs an ISBN, a publisher, and a date of publication."
    )]
    pub(crate) shop_data: bool,
    #[command(flatten)]
    pub(crate) target: Target,
}

#[derive(Debug, Clone, PartialEq, Eq, Args)]
pub(crate) struct Target {
    #[arg(
        long = "profile",
        value_name = "NAME",
        help = "Use only this export profile. Give the option again for more profiles."
    )]
    pub(crate) profiles: Vec<String>,
    #[arg(
        long = "dictionaries",
        value_name = "FOLDER",
        help = "The folder with the downloaded dictionaries. The default is the folder of the desktop application."
    )]
    pub(crate) dictionaries: Option<PathBuf>,
    #[arg(
        value_name = "FOLDER",
        default_value = ".",
        help = "The project folder."
    )]
    pub(crate) folder: PathBuf,
}

#[cfg(test)]
mod tests {
    use clap::CommandFactory as _;

    use super::*;

    fn parse(arguments: &[&str]) -> Cli {
        Cli::try_parse_from(std::iter::once("presswork-cli").chain(arguments.iter().copied()))
            .unwrap()
    }

    #[test]
    fn the_commands_are_valid() {
        Cli::command().debug_assert();
    }

    #[test]
    fn a_command_uses_the_current_folder_and_all_profiles_by_default() {
        assert_eq!(
            parse(&["build"]).command,
            Command::Build(Build {
                verify: false,
                checkers: None,
                shop_data: false,
                target: Target {
                    profiles: Vec::new(),
                    dictionaries: None,
                    folder: PathBuf::from("."),
                },
            })
        );
    }

    #[test]
    fn the_test_command_gives_the_last_options_to_pytest() {
        assert_eq!(
            parse(&["test", "books/notes", "--", "--record", "-k", "pages"]).command,
            Command::Test(Tests {
                set_up: false,
                uv: None,
                folder: PathBuf::from("books/notes"),
                pytest: ["--record", "-k", "pages"].map(str::to_owned).into(),
            })
        );
    }

    #[test]
    fn a_command_takes_profiles_and_a_folder() {
        assert_eq!(
            parse(&[
                "check",
                "--profile",
                "print",
                "--profile",
                "screen",
                "books/notes"
            ])
            .command,
            Command::Check(Target {
                profiles: vec!["print".to_owned(), "screen".to_owned()],
                dictionaries: None,
                folder: PathBuf::from("books/notes"),
            })
        );
    }
}
