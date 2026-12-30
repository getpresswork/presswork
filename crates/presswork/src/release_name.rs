use crate::i18n::{FluentArgs, Localizer};

const NAMES: &str = include_str!("../release-names.txt");

fn name(version: &str) -> Option<&'static str> {
    let major = version.split('.').next()?;
    NAMES
        .lines()
        .filter_map(|line| line.split_once(' '))
        .find_map(|(number, name)| (number == major).then_some(name))
}

/// The first two numbers of the version, the name of the release, and its stage before the
/// final release.
pub(crate) fn short(localizer: &Localizer, version: &str) -> String {
    let numbers: Vec<&str> = version.split('.').take(2).collect();
    let mut words = numbers.join(".");
    if let Some(name) = name(version) {
        words = format!("{words} “{name}”");
    }
    if let Some(stage) = stage(localizer, version) {
        words = format!("{words}, {stage}");
    }
    words
}

/// The numbers of the version and its stage, for example "1.0 alpha 5".
pub(crate) fn number(localizer: &Localizer, version: &str) -> String {
    let numbers = version.split('-').next().unwrap_or(version);
    let numbers = numbers.strip_suffix(".0").unwrap_or(numbers).to_owned();
    match stage(localizer, version) {
        Some(stage) => format!("{numbers} {stage}"),
        None => numbers,
    }
}

pub(crate) fn is_prerelease(version: &str) -> bool {
    version.contains('-')
}

fn stage(localizer: &Localizer, version: &str) -> Option<String> {
    let (_, stage) = version.split_once('-')?;
    let (stage, number) = stage.split_once('.')?;
    let mut args = FluentArgs::new();
    args.set("stage", stage.to_owned());
    args.set("number", number.to_owned());
    Some(localizer.format("release-stage", &args))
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
    fn the_number_of_a_version_has_no_zero_at_its_end() {
        let localizer = Localizer::english();
        let shown = |version| number(&localizer, version);

        assert_eq!(shown("1.0.0-alpha.5"), "1.0 alpha 5");
        assert_eq!(shown("1.0.0"), "1.0");
        assert_eq!(shown("1.2.3"), "1.2.3");
    }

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
        let localizer = Localizer::english();

        assert_eq!(short(&localizer, "1.4.2"), "1.4 “Diderot”");
        assert_eq!(short(&localizer, "0.4.6"), "0.4");
    }

    #[test]
    fn the_short_form_of_a_prerelease_has_its_stage() {
        let localizer = Localizer::english();

        for (version, stage) in [
            ("1.0.0-alpha.3", "alpha 3"),
            ("1.0.0-beta.1", "beta 1"),
            ("1.0.0-rc.2", "release candidate 2"),
        ] {
            assert!(is_prerelease(version));
            assert_eq!(
                short(&localizer, version),
                format!("1.0 “Diderot”, {stage}")
            );
        }
        assert!(!is_prerelease("1.0.0"));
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
