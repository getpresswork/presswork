//! What a country does differently with dates and times.
//!
//! The lists are from Unicode CLDR 49.1: the date formats of English in each country, `timeData`,
//! and `weekData`.

use jiff::civil::Weekday;
use unic_langid::{LanguageIdentifier, subtags};

use crate::Language;

/// Countries that write "December 30" in English.
const MONTH_FIRST: &str = "AS BI CA GU JP MH MP PH PR UM US VI";
/// Countries that write 12/30/2026.
const MONTH_FIRST_IN_NUMBERS: &str = "AS BI GU MH MP PA PH PR UM US VI";
/// Countries that write 2026-12-30.
const YEAR_FIRST_IN_NUMBERS: &str = "CA JP SE ZA";
const TWELVE_HOURS: &str = "419 AE AG AL AS AU BB BD BH BM BN BO BS BT CA CO CR CU CY DJ DM DO DZ \
     EC EG EH ER ET FJ FM GD GH GM GR GT GU GY HK HN IN IQ JM JO KH KI KN KP KR KW KY LB LC LR LS \
     LY MH MO MP MR MW MX MY NA NI NZ OM PA PE PG PH PK PR PS PW QA SA SB SD SG SL SO SS SV SY SZ \
     TC TD TN TO TT TW UM US VC VE VG VI VU WS YE";
const SUNDAY_FIRST: &str = "AG AS BD BR BS BT BW BZ CA CO DM DO ET GT GU HK HN ID IL IN IS JM JP \
     KE KH KR LA MH MM MO MT MX MZ NI NP PA PE PH PK PR PT PY SA SG SV TH TT TW UM US VE VI WS YE \
     ZA ZW";
const SATURDAY_FIRST: &str = "AF BH DJ DZ EG IQ IR JO KW LY OM QA SD SY";
const FRIDAY_FIRST: &str = "MV";

/// The order of the parts in a date with numbers only.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Order {
    Day,
    Month,
    Year,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Region(subtags::Region);

impl Region {
    /// The country of the formats in the settings of the system.
    #[must_use]
    pub fn of_system() -> Option<Self> {
        Self::first_of(formats_of_system().chain(sys_locale::get_locales()))
    }

    fn first_of(mut tags: impl Iterator<Item = String>) -> Option<Self> {
        tags.find_map(|tag| Self::of_tag(&tag))
    }

    /// The country in the tag of a language, for example in `en-GB` and in `en_GB.UTF-8`.
    #[must_use]
    pub fn of_tag(tag: &str) -> Option<Self> {
        let tag = tag.split(['.', '@']).next()?;
        let language: LanguageIdentifier = tag.parse().ok()?;
        language.region.map(Self)
    }

    /// The country in the `Accept-Language` header of a browser, for example in `en-GB,en;q=0.9`.
    #[must_use]
    pub fn of_header(languages: &str) -> Option<Self> {
        let tag = |entry: &str| entry.split(';').next().map(|tag| tag.trim().to_owned());
        Self::first_of(languages.split(',').filter_map(tag))
    }

    /// The country for a language if the system names none.
    pub(crate) fn of_language(language: Language) -> Self {
        Self(match language {
            Language::English => unic_langid::region!("US"),
            Language::Spanish => unic_langid::region!("ES"),
        })
    }

    fn is_in(self, countries: &str) -> bool {
        countries
            .split(' ')
            .any(|country| country == self.0.as_str())
    }

    pub(crate) fn has_month_first(self) -> bool {
        self.is_in(MONTH_FIRST)
    }

    pub(crate) fn has_twelve_hours(self) -> bool {
        self.is_in(TWELVE_HOURS)
    }

    pub(crate) fn order(self) -> Order {
        if self.is_in(MONTH_FIRST_IN_NUMBERS) {
            Order::Month
        } else if self.is_in(YEAR_FIRST_IN_NUMBERS) {
            Order::Year
        } else {
            Order::Day
        }
    }

    /// The day in the first column of a calendar.
    #[must_use]
    pub fn first_weekday(self) -> Weekday {
        if self.is_in(SUNDAY_FIRST) {
            Weekday::Sunday
        } else if self.is_in(SATURDAY_FIRST) {
            Weekday::Saturday
        } else if self.is_in(FRIDAY_FIRST) {
            Weekday::Friday
        } else {
            Weekday::Monday
        }
    }
}

/// The formats can be of a different country than the language.
#[cfg(windows)]
fn formats_of_system() -> impl Iterator<Item = String> {
    windows_registry::CURRENT_USER
        .open(r"Control Panel\International")
        .and_then(|settings| settings.get_string("LocaleName"))
        .into_iter()
}

/// macOS puts the country of the formats into the tags of the languages.
#[cfg(target_os = "macos")]
fn formats_of_system() -> impl Iterator<Item = String> {
    std::iter::empty()
}

/// The formats can be of a different country than the language.
#[cfg(not(any(windows, target_os = "macos")))]
fn formats_of_system() -> impl Iterator<Item = String> {
    ["LC_ALL", "LC_TIME", "LANG"]
        .into_iter()
        .filter_map(|variable| std::env::var(variable).ok())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn region(tag: &str) -> Region {
        Region::of_tag(tag).unwrap()
    }

    #[test]
    fn the_first_tag_with_a_country_wins() {
        let first_of = |tags: &[&str]| Region::first_of(tags.iter().map(|tag| (*tag).to_owned()));

        assert_eq!(
            first_of(&["C.UTF-8", "en_GB.UTF-8", "en-US"]),
            Some(region("en-GB"))
        );
        assert_eq!(first_of(&["es", "es-419"]), Some(region("es-419")));
        assert_eq!(first_of(&["", "C", "POSIX", "en"]), None);
    }

    #[test]
    fn a_tag_can_have_an_alphabet_and_a_currency() {
        assert_eq!(Region::of_tag("sr-Latn-RS"), Some(region("sr-RS")));
        assert_eq!(Region::of_tag("de_DE@euro"), Some(region("de-DE")));
    }

    #[test]
    fn a_browser_names_its_country() {
        assert_eq!(
            Region::of_header("en, en-GB;q=0.9, de-DE;q=0.7"),
            Some(region("en-GB"))
        );
        assert_eq!(Region::of_header("en;q=0.5,*"), None);
    }

    #[test]
    fn each_country_has_its_own_first_day_of_the_week() {
        for (tag, day) in [
            ("en-US", Weekday::Sunday),
            ("es-MX", Weekday::Sunday),
            ("en-GB", Weekday::Monday),
            ("es-ES", Weekday::Monday),
            ("ar-EG", Weekday::Saturday),
            ("dv-MV", Weekday::Friday),
        ] {
            assert_eq!(region(tag).first_weekday(), day, "{tag}");
        }
    }

    #[test]
    fn a_language_without_a_country_has_a_usual_one() {
        assert_eq!(Region::of_language(Language::English), region("en-US"));
        assert_eq!(Region::of_language(Language::Spanish), region("es-ES"));
    }
}
