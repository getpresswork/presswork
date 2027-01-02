//! Dates and times in the form of the language and the country.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::region::Order;
use crate::{FluentArgs, Localizer, Region};

/// The year shows only if it is not the year of `today`.
#[must_use]
pub fn day(localizer: &Localizer, date: Date, today: Date) -> String {
    let id = if date.year() == today.year() {
        "date-day"
    } else {
        "date-day-of-year"
    };
    written(localizer, id, date)
}

/// A date for a narrow place, for example Dec 30.
#[must_use]
pub fn short_day(localizer: &Localizer, date: Date, today: Date) -> String {
    let id = if date.year() == today.year() {
        "date-short"
    } else {
        "date-short-of-year"
    };
    written(localizer, id, date)
}

#[must_use]
pub fn day_of(localizer: &Localizer, at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let date = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    day(localizer, date(at), date(now))
}

#[must_use]
pub fn month(localizer: &Localizer, date: Date) -> String {
    written(localizer, "date-month-of-year", date)
}

/// A few letters of the name, for the head of a calendar.
#[must_use]
pub fn weekday(localizer: &Localizer, date: Date) -> String {
    let day = date.weekday().to_monday_one_offset();
    localizer.text(&format!("weekday-{day}"))
}

#[must_use]
pub fn time(localizer: &Localizer, at: Timestamp, zone: &TimeZone) -> String {
    let at = at.to_zoned_datetime(zone.clone());
    if !localizer.region().has_twelve_hours() {
        return at.strftime("%H:%M").to_string();
    }
    let mut args = FluentArgs::new();
    args.set("time", at.strftime("%-I:%M").to_string());
    let id = if at.hour() < 12 {
        "time-morning"
    } else {
        "time-afternoon"
    };
    localizer.format(id, &args)
}

#[must_use]
pub fn day_and_time(
    localizer: &Localizer,
    at: Timestamp,
    now: Timestamp,
    zone: &TimeZone,
) -> String {
    let mut args = FluentArgs::new();
    args.set("date", day_of(localizer, at, now, zone));
    args.set("time", time(localizer, at, zone));
    localizer.format("date-and-time", &args)
}

/// A date and a time for a narrow place, for example Dec 30, 9:33 AM.
#[must_use]
pub fn short_day_and_time(
    localizer: &Localizer,
    at: Timestamp,
    now: Timestamp,
    zone: &TimeZone,
) -> String {
    let date = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    let mut args = FluentArgs::new();
    args.set("date", short_day(localizer, date(at), date(now)));
    args.set("time", time(localizer, at, zone));
    localizer.format("date-and-time", &args)
}

fn written(localizer: &Localizer, id: &str, date: Date) -> String {
    let mut args = FluentArgs::new();
    let has_month_first = localizer.region().has_month_first();
    args.set("first", if has_month_first { "month" } else { "day" });
    args.set("day", date.day().to_string());
    args.set("month", localizer.text(&format!("month-{}", date.month())));
    let short = localizer.text(&format!("short-month-{}", date.month()));
    args.set("short", short);
    args.set("year", date.year().to_string());
    localizer.format(id, &args)
}

/// The text of a date in a field, for example 12/30/2026.
#[must_use]
pub fn in_field(region: Region, date: Date) -> String {
    let form = match region.order() {
        Order::Month => "%m/%d/%Y",
        Order::Day => "%d/%m/%Y",
        Order::Year => "%Y-%m-%d",
    };
    date.strftime(form).to_string()
}

/// The form of a date in a field, for example MM/DD/YYYY.
#[must_use]
pub fn form(localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    let first = match localizer.region().order() {
        Order::Month => "month",
        Order::Day => "day",
        Order::Year => "year",
    };
    args.set("first", first);
    localizer.format("date-form", &args)
}

/// Reads a date that a person typed. Each country can also type it as 2026-12-30.
#[must_use]
pub fn read(region: Region, typed: &str) -> Option<Date> {
    let parts: Vec<&str> = typed.trim().split(['/', '.', '-']).map(str::trim).collect();
    let [first, second, third] = parts[..] else {
        return None;
    };
    let (year, month, day) = match region.order() {
        _ if first.len() == 4 => (first, second, third),
        Order::Year => return None,
        Order::Month => (third, first, second),
        Order::Day => (third, second, first),
    };
    let century = match year.len() {
        2 => 2000,
        4 => 0,
        _ => return None,
    };
    let year = century + year.parse::<i16>().ok()?;
    Date::new(year, month.parse().ok()?, day.parse().ok()?).ok()
}

/// The text of a date in a field that can also have only a year or a month. A file has such a date
/// as 2026, 2026-12, or 2026-12-30.
#[must_use]
pub fn part_in_field(region: Region, date: &str) -> String {
    if let Ok(day) = date.parse() {
        return in_field(region, day);
    }
    match date.split_once('-') {
        Some((year, month)) if region.order() != Order::Year && has_digits(month, 2) => {
            format!("{month}/{year}")
        }
        _ => date.to_owned(),
    }
}

/// Changes a typed day, month, or year to the form in a file. A different text stays the same.
#[must_use]
pub fn read_part(region: Region, typed: &str) -> String {
    let typed = typed.trim();
    if let Some(day) = read(region, typed) {
        return day.to_string();
    }
    match typed.split_once(['/', '.', '-']) {
        Some((month, year))
            if has_digits(year, 4) && (has_digits(month, 1) || has_digits(month, 2)) =>
        {
            format!("{year}-{month:0>2}")
        }
        _ => typed.to_owned(),
    }
}

fn has_digits(text: &str, count: usize) -> bool {
    text.len() == count && text.bytes().all(|byte| byte.is_ascii_digit())
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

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
    fn a_day_shows_its_year_only_if_it_is_a_different_one() {
        let today = date(2026, 12, 23);
        let day = |date| day(&localizer(Language::English), date, today);

        assert_eq!(day(date(2026, 11, 3)), "November 3");
        assert_eq!(day(date(2027, 1, 20)), "January 20, 2027");
    }

    #[test]
    fn a_short_day_has_a_short_month() {
        let today = date(2026, 12, 23);
        let uk = Region::of_tag("en-GB");
        for (localizer, near, far) in [
            (localizer(Language::English), "Nov 3", "Jan 20, 2027"),
            (
                localizer(Language::English).in_region(uk),
                "3 Nov",
                "20 Jan 2027",
            ),
            (localizer(Language::Spanish), "3 nov", "20 ene 2027"),
        ] {
            assert_eq!(short_day(&localizer, date(2026, 11, 3), today), near);
            assert_eq!(short_day(&localizer, date(2027, 1, 20), today), far);
        }
    }

    #[test]
    fn a_country_has_its_own_order_of_day_and_month() {
        let today = date(2026, 12, 23);
        let written = |language, tag, date| {
            let localizer = localizer(language).in_region(Region::of_tag(tag));
            day(&localizer, date, today)
        };

        for (tag, words) in [
            ("en-GB", "30 December"),
            ("de-DE", "30 December"),
            ("en-CA", "December 30"),
        ] {
            let shown = written(Language::English, tag, date(2026, 12, 30));
            assert_eq!(shown, words, "{tag}");
        }
        assert_eq!(
            written(Language::English, "en-GB", date(2027, 1, 20)),
            "20 January 2027"
        );
        assert_eq!(
            written(Language::Spanish, "en-US", date(2026, 12, 30)),
            "30 de diciembre"
        );
    }

    #[test]
    fn a_spanish_day_has_the_words_between_its_parts() {
        let today = date(2026, 12, 23);
        let day = |date| day(&localizer(Language::Spanish), date, today);

        assert_eq!(day(date(2026, 11, 3)), "3 de noviembre");
        assert_eq!(day(date(2027, 1, 20)), "20 de enero de 2027");
    }

    #[test]
    fn a_time_comes_after_the_day_in_the_time_zone_of_the_person() {
        let zone = TimeZone::fixed(jiff::tz::offset(2));
        let now: Timestamp = "2026-12-23T09:00:00Z".parse().unwrap();
        let at: Timestamp = "2026-11-20T22:30:00Z".parse().unwrap();

        let shown = day_and_time(&localizer(Language::English), at, now, &zone);

        assert_eq!(shown, "November 21, 12:30\u{a0}AM");
    }

    #[test]
    fn a_short_day_and_time_has_a_short_month() {
        let zone = TimeZone::fixed(jiff::tz::offset(2));
        let now: Timestamp = "2026-12-23T09:00:00Z".parse().unwrap();
        let at: Timestamp = "2025-11-20T22:30:00Z".parse().unwrap();

        let shown = short_day_and_time(&localizer(Language::English), at, now, &zone);

        assert_eq!(shown, "Nov 21, 2025, 12:30\u{a0}AM");
    }

    #[test]
    fn a_country_has_twelve_or_twenty_four_hours() {
        let shown = |language, tag, at: &str| {
            let localizer = localizer(language).in_region(Region::of_tag(tag));
            time(&localizer, at.parse().unwrap(), &TimeZone::UTC)
        };

        for (at, twelve, twenty_four) in [
            ("2026-12-30T00:05:00Z", "12:05\u{a0}AM", "00:05"),
            ("2026-12-30T07:19:00Z", "7:19\u{a0}AM", "07:19"),
            ("2026-12-30T12:00:00Z", "12:00\u{a0}PM", "12:00"),
            ("2026-12-30T18:40:00Z", "6:40\u{a0}PM", "18:40"),
        ] {
            assert_eq!(shown(Language::English, "en-US", at), twelve);
            assert_eq!(shown(Language::English, "en-GB", at), twenty_four);
            assert_eq!(shown(Language::Spanish, "es-ES", at), twenty_four);
        }
        assert_eq!(
            shown(Language::Spanish, "es-MX", "2026-12-30T18:40:00Z"),
            "6:40\u{a0}p.\u{a0}m."
        );
    }

    #[test]
    fn a_field_has_the_form_of_the_country() {
        let day = date(2027, 3, 1);
        for (tag, form_of_country, text) in [
            ("en-US", "MM/DD/YYYY", "03/01/2027"),
            ("en-GB", "DD/MM/YYYY", "01/03/2027"),
            ("en-CA", "YYYY-MM-DD", "2027-03-01"),
        ] {
            let localizer = localizer(Language::English).in_region(Region::of_tag(tag));
            let region = localizer.region();

            assert_eq!(form(&localizer), form_of_country);
            assert_eq!(in_field(region, day), text);
            assert_eq!(read(region, text), Some(day), "{tag}");
        }
        assert_eq!(form(&localizer(Language::Spanish)), "DD/MM/AAAA");
    }

    #[test]
    fn a_typed_date_can_be_short_and_can_start_with_the_year() {
        let us = Region::of_tag("en-US").unwrap();
        let uk = Region::of_tag("en-GB").unwrap();

        for typed in [
            "3/1/27",
            " 03/01/2027 ",
            "3.1.2027",
            "3-1-2027",
            "2027-03-01",
        ] {
            assert_eq!(read(us, typed), Some(date(2027, 3, 1)), "{typed}");
        }
        for typed in ["1/3/27", "1.3.2027", "2027-3-1"] {
            assert_eq!(read(uk, typed), Some(date(2027, 3, 1)), "{typed}");
        }
    }

    #[test]
    fn a_text_that_is_not_a_date_of_the_country_is_no_date() {
        let us = Region::of_tag("en-US").unwrap();

        for typed in [
            "",
            "soon",
            "30/12/2026",
            "2/30/2027",
            "12/30",
            "12/30/026",
            "2027-03",
            "+1/2/2027/4",
        ] {
            assert_eq!(read(us, typed), None, "{typed}");
        }
        assert_eq!(read(Region::of_tag("en-CA").unwrap(), "12/30/2026"), None);
    }

    #[test]
    fn a_calendar_has_the_names_of_the_language() {
        let monday = date(2026, 12, 28);
        let sunday = date(2027, 1, 3);
        let english = localizer(Language::English);
        let spanish = localizer(Language::Spanish);

        assert_eq!(month(&english, monday), "December 2026");
        assert_eq!(month(&spanish, monday), "diciembre de 2026");
        assert_eq!(weekday(&english, monday), "Mon");
        assert_eq!(weekday(&spanish, sunday), "dom");
    }

    #[test]
    fn a_year_and_a_month_have_the_form_of_the_country_too() {
        let us = Region::of_tag("en-US").unwrap();
        let canada = Region::of_tag("en-CA").unwrap();

        for (file, field, field_in_canada) in [
            ("2027", "2027", "2027"),
            ("2027-03", "03/2027", "2027-03"),
            ("2027-03-01", "03/01/2027", "2027-03-01"),
            ("in-May", "in-May", "in-May"),
            ("", "", ""),
        ] {
            assert_eq!(part_in_field(us, file), field);
            assert_eq!(read_part(us, field), file);
            assert_eq!(part_in_field(canada, file), field_in_canada);
            assert_eq!(read_part(canada, field_in_canada), file);
        }
        assert_eq!(read_part(us, " 3/2027 "), "2027-03");
        assert_eq!(read_part(us, "2027-03"), "2027-03");
    }
}
