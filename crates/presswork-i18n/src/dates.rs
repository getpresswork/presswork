//! Dates and times in the form of the language.

use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

use crate::{FluentArgs, Localizer};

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
pub fn time(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%H:%M")
        .to_string()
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
    args.set("time", time(at, zone));
    localizer.format("date-and-time", &args)
}

fn written(localizer: &Localizer, id: &str, date: Date) -> String {
    let mut args = FluentArgs::new();
    args.set("day", date.day().to_string());
    args.set("month", localizer.text(&format!("month-{}", date.month())));
    args.set("year", date.year().to_string());
    localizer.format(id, &args)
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

        assert_eq!(day(date(2026, 11, 3)), "3 November");
        assert_eq!(day(date(2027, 1, 20)), "20 January 2027");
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

        assert_eq!(shown, "21 November, 00:30");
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
}
