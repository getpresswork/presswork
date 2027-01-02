//! How a person shows in a list, and above a comment.

use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{Row, column, row};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_i18n::dates;
use presswork_ui::avatar::{avatar, large_avatar};
use presswork_ui::line::line;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, space as gap, style};
use uuid::Uuid;

use crate::i18n::Localizer;

/// A person in a list: the mark, the name, and a second line, such as the email address.
pub(crate) fn person<'a, M: 'a>(id: Uuid, name: &'a str, detail: &'a str) -> Element<'a, M> {
    row![
        large_avatar(name, Some(id.as_u128())),
        column![
            line(name).font(font::UI_SEMIBOLD),
            line(detail).size(font_size::SMALL).style(style::muted),
        ]
        .spacing(gap::XXS),
    ]
    .spacing(gap::M)
    .align_y(Vertical::Center)
    .into()
}

/// Who wrote a comment, and when.
pub(crate) fn author<'a, M: 'a>(
    person: Option<Uuid>,
    name: &'a str,
    at: Timestamp,
    localizer: &Localizer,
    now: Timestamp,
    zone: &TimeZone,
) -> Element<'a, M> {
    byline(person, name, dates::day_and_time(localizer, at, now, zone)).into()
}

/// The mark of a person, the name, and the time. More facts can follow.
pub(crate) fn byline<'a, M: 'a>(person: Option<Uuid>, name: &'a str, time: String) -> Row<'a, M> {
    let words = row![
        text(name).font(font::UI_SEMIBOLD).size(font_size::SMALL),
        text(time)
            .size(font_size::CAPTION)
            .line_height(line_height::CAPTION)
            .style(style::muted),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center);
    row![
        avatar(name, person.map(|id| id.as_u128())),
        // A time that does not fit beside the name goes below it.
        words.wrap().vertical_spacing(0),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
}
