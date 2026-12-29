//! The line above a comment: who wrote it, and when.

use iced::Element;
use iced::alignment::Vertical;
use iced::widget::row;
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_i18n::dates;
use presswork_ui::avatar::avatar;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, space as gap, style};
use uuid::Uuid;

use crate::i18n::Localizer;

pub(crate) fn author<'a, M: 'a>(
    person: Option<Uuid>,
    name: &'a str,
    at: Timestamp,
    localizer: &Localizer,
    now: Timestamp,
    zone: &TimeZone,
) -> Element<'a, M> {
    row![
        avatar(name, person.map(|id| id.as_u128())),
        text(name).font(font::UI_SEMIBOLD).size(font_size::SMALL),
        text(dates::day_and_time(localizer, at, now, zone))
            .size(font_size::CAPTION)
            .line_height(line_height::CAPTION)
            .style(style::muted),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}
