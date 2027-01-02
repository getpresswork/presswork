//! Numbers in the form of the language.

use std::fmt::Display;

use crate::{FluentArgs, Localizer};

/// The Spanish form has no mark in a number with four digits.
const SHORT: usize = 4;

/// Puts a mark between the thousands.
#[must_use]
pub fn grouped(localizer: &Localizer, number: usize) -> String {
    marked(localizer, &number.to_string())
}

/// Writes a count of any integer type. A number below zero stays as it is.
#[must_use]
pub fn whole(localizer: &Localizer, number: impl Display) -> String {
    let digits = number.to_string();
    if digits.bytes().all(|digit| digit.is_ascii_digit()) {
        marked(localizer, &digits)
    } else {
        digits
    }
}

/// Puts a mark between the thousands of a number that has only digits.
pub(crate) fn marked(localizer: &Localizer, digits: &str) -> String {
    let mark = localizer.text("thousands-mark");
    if mark.trim().is_empty() && digits.len() <= SHORT {
        return digits.to_owned();
    }
    let mut text = String::new();
    for (place, digit) in digits.chars().enumerate() {
        if place > 0 && (digits.len() - place).is_multiple_of(3) {
            text.push_str(&mark);
        }
        text.push(digit);
    }
    text
}

/// Changes the point of a decimal number to the mark of the language.
#[must_use]
pub fn decimal(localizer: &Localizer, number: &str) -> String {
    number.replace('.', &localizer.text("decimal-mark"))
}

/// Writes the size of a file in the largest unit that it fills. Only a number below ten has a
/// decimal.
#[must_use]
pub fn size(localizer: &Localizer, bytes: u64) -> String {
    const UNITS: [&str; 4] = ["KB", "MB", "GB", "TB"];
    if bytes < 1000 {
        return format!("{bytes} B");
    }
    let mut unit = 0;
    let mut whole = 1000;
    while unit + 1 < UNITS.len() && bytes / whole >= 1000 {
        whole *= 1000;
        unit += 1;
    }
    let tenths = (bytes + whole / 20) / (whole / 10);
    let number = if tenths >= 100 {
        ((bytes + whole / 2) / whole).to_string()
    } else if tenths % 10 == 0 {
        (tenths / 10).to_string()
    } else {
        decimal(localizer, &format!("{}.{}", tenths / 10, tenths % 10))
    };
    format!("{number} {}", UNITS[unit])
}

/// Writes an amount in hundredths of a currency, for example `$4.60`. The code is `USD`, `EUR`,
/// `GBP`, `CAD`, or `AUD`.
#[must_use]
pub fn money(localizer: &Localizer, hundredths: u64, code: &str) -> String {
    let whole = usize::try_from(hundredths / 100).unwrap_or(usize::MAX);
    let number = format!(
        "{}{}{:02}",
        grouped(localizer, whole),
        localizer.text("decimal-mark"),
        hundredths % 100
    );
    let mut args = FluentArgs::new();
    args.set("number", number);
    args.set("currency", code.to_owned());
    localizer.format("money", &args)
}

/// Writes a number with its percent sign. The number can have a sign and decimals.
#[must_use]
pub fn percent(localizer: &Localizer, number: impl Display) -> String {
    let mut args = FluentArgs::new();
    args.set("number", decimal(localizer, &format!("{number}")));
    localizer.format("percent", &args)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Language, Texts};

    fn localizer(language: Language) -> Localizer {
        let texts = Texts {
            english: "",
            spanish: "",
        };
        Localizer::new(language, texts)
    }

    #[test]
    fn a_large_number_has_marks_between_the_thousands() {
        let english = localizer(Language::English);

        assert_eq!(grouped(&english, 999), "999");
        assert_eq!(grouped(&english, 1000), "1,000");
        assert_eq!(grouped(&english, 1_234_567), "1,234,567");
    }

    #[test]
    fn a_count_of_any_integer_type_has_marks() {
        let english = localizer(Language::English);

        assert_eq!(whole(&english, 12_000_i64), "12,000");
        assert_eq!(whole(&english, 7_u32), "7");
        assert_eq!(whole(&english, -1200_i64), "-1200");
    }

    #[test]
    fn an_amount_has_the_sign_of_its_currency() {
        let english = localizer(Language::English);
        let spanish = localizer(Language::Spanish);

        assert_eq!(money(&english, 460, "USD"), "$4.60");
        assert_eq!(money(&english, 123_405, "EUR"), "€1,234.05");
        assert_eq!(money(&english, 99, "GBP"), "£0.99");
        assert_eq!(money(&english, 500, "CAD"), "CA$5.00");
        assert_eq!(money(&spanish, 460, "USD"), "4,60\u{a0}US$");
        assert_eq!(money(&spanish, 460, "AUD"), "4,60\u{a0}AU$");
        assert_eq!(money(&spanish, 460, "EUR"), "4,60\u{a0}€");
    }

    #[test]
    fn a_spanish_number_has_spaces_from_five_digits() {
        let spanish = localizer(Language::Spanish);

        assert_eq!(grouped(&spanish, 1000), "1000");
        assert_eq!(grouped(&spanish, 12_345), "12\u{a0}345");
        assert_eq!(grouped(&spanish, 1_234_567), "1\u{a0}234\u{a0}567");
    }

    #[test]
    fn a_percentage_has_the_space_of_its_language() {
        assert_eq!(percent(&localizer(Language::English), 98), "98%");
        assert_eq!(percent(&localizer(Language::Spanish), 98), "98\u{a0}%");
        assert_eq!(percent(&localizer(Language::Spanish), 0.5), "0,5\u{a0}%");
    }

    #[test]
    fn a_size_has_the_largest_unit_that_it_fills() {
        let size = |bytes| size(&localizer(Language::English), bytes);

        assert_eq!(size(0), "0 B");
        assert_eq!(size(999), "999 B");
        assert_eq!(size(12_570), "13 KB");
        assert_eq!(size(9_960), "10 KB");
        assert_eq!(size(4_000), "4 KB");
        assert_eq!(size(2_500_000), "2.5 MB");
        assert_eq!(size(3_200_000_000), "3.2 GB");
        assert_eq!(size(7_000_000_000_000_000), "7000 TB");
    }

    #[test]
    fn a_spanish_size_has_a_decimal_comma() {
        assert_eq!(size(&localizer(Language::Spanish), 2_500_000), "2,5 MB");
    }
}
