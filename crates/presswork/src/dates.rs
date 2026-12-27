use jiff::Timestamp;
use jiff::civil::Date;
use jiff::tz::TimeZone;

/// The year shows only if it is not the year of `today`.
pub(crate) fn day(date: Date, today: Date) -> String {
    let format = if date.year() == today.year() {
        "%-d %B"
    } else {
        "%-d %B %Y"
    };
    date.strftime(format).to_string()
}

pub(crate) fn day_of(at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    let date = |time: Timestamp| time.to_zoned_datetime(zone.clone()).date();
    day(date(at), date(now))
}

pub(crate) fn time(at: Timestamp, zone: &TimeZone) -> String {
    at.to_zoned_datetime(zone.clone())
        .strftime("%H:%M")
        .to_string()
}

pub(crate) fn day_and_time(at: Timestamp, now: Timestamp, zone: &TimeZone) -> String {
    format!("{}, {}", day_of(at, now, zone), time(at, zone))
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    #[test]
    fn a_day_shows_its_year_only_if_it_is_a_different_one() {
        let today = date(2026, 12, 23);

        assert_eq!(day(date(2026, 11, 3), today), "3 November");
        assert_eq!(day(date(2027, 1, 20), today), "20 January 2027");
    }

    #[test]
    fn a_time_comes_after_the_day_in_the_time_zone_of_the_person() {
        let zone = TimeZone::fixed(jiff::tz::offset(2));
        let now: Timestamp = "2026-12-23T09:00:00Z".parse().unwrap();

        let shown = day_and_time("2026-11-20T22:30:00Z".parse().unwrap(), now, &zone);

        assert_eq!(shown, "21 November, 00:30");
    }
}
