use crate::i18n::{FluentArgs, Localizer};

const NAMES: &str = include_str!("../release-names.txt");

fn name(version: &str) -> Option<&'static str> {
    let major = version.split('.').next()?;
    NAMES
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find_map(|(number, name)| (number == major).then_some(name))
}

/// The first two numbers of the version, and the name of the release if it has one.
pub(crate) fn short(version: &str) -> String {
    let numbers: Vec<&str> = version.split('.').take(2).collect();
    let numbers = numbers.join(".");
    match name(version) {
        Some(name) => format!("{numbers} “{name}”"),
        None => numbers,
    }
}

pub(crate) fn title(localizer: &Localizer, version: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("version", version.to_owned());
    match name(version) {
        Some(name) => {
            args.set("name", name);
            localizer.format("release-with-name", &args)
        }
        None => localizer.format("release-without-name", &args),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_has_the_name_of_its_major_version() {
        let localizer = Localizer::english();

        for version in ["1.0.0-alpha.1", "1.0.0", "1.4.2"] {
            assert_eq!(
                title(&localizer, version),
                format!("Presswork {version} “Diderot”")
            );
        }
    }

    #[test]
    fn a_release_before_the_first_major_version_has_no_name() {
        assert_eq!(title(&Localizer::english(), "0.4.6"), "Presswork 0.4.6");
    }

    #[test]
    fn the_short_form_has_two_numbers_and_the_name() {
        assert_eq!(short("1.0.0-alpha.1"), "1.0 “Diderot”");
        assert_eq!(short("1.4.2"), "1.4 “Diderot”");
        assert_eq!(short("0.4.6"), "0.4");
    }

    #[test]
    fn a_major_version_is_compared_as_a_full_number() {
        assert_eq!(name("10.0.0"), None);
    }

    #[test]
    fn the_version_of_this_program_has_a_name_from_release_1_0() {
        let version = env!("CARGO_PKG_VERSION");

        assert_eq!(name(version).is_some(), !version.starts_with("0."));
    }
}
