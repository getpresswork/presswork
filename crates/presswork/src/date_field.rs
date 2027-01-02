use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, padding};
use jiff::ToSpan;
use jiff::civil::Date;
use presswork_i18n::{Region, dates};
use presswork_ui::control::WithKeys as _;
use presswork_ui::widget::{problem, small_button, small_field, text};
use presswork_ui::{font_size, space as gap, style};

use crate::i18n::{FluentArgs, Localizer};

const WIDTH: f32 = 120.0;
/// Its day cannot be a month, so the example shows the order.
const EXAMPLE: Date = jiff::civil::date(2026, 12, 24);

/// The text in a field for a date. A date shows in the form of the country until the person types.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DateText {
    Date(Option<Date>),
    Typed { text: String, date: Option<Date> },
}

/// The text in the field is not a date.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct NotADate;

impl Default for DateText {
    fn default() -> Self {
        Self::Date(None)
    }
}

impl DateText {
    pub(crate) fn typed(region: Region, text: String) -> Self {
        let date = dates::read(region, &text);
        Self::Typed { text, date }
    }

    pub(crate) fn text(&self, region: Region) -> String {
        match self {
            Self::Date(date) => date.map_or_default(|date| dates::in_field(region, date)),
            Self::Typed { text, .. } => text.clone(),
        }
    }

    /// Nothing if the field is empty.
    pub(crate) fn date(&self) -> Result<Option<Date>, NotADate> {
        match self {
            Self::Date(date) => Ok(*date),
            Self::Typed { text, .. } if text.trim().is_empty() => Ok(None),
            Self::Typed { date, .. } => date.map(Some).ok_or(NotADate),
        }
    }
}

/// A message with the form of a date and an example.
pub(crate) fn with_example(localizer: &Localizer, id: &str) -> String {
    let mut args = FluentArgs::new();
    args.set("form", dates::form(localizer));
    args.set("example", dates::in_field(localizer.region(), EXAMPLE));
    localizer.format(id, &args)
}

/// The field for a due date, with the dates that persons often select.
pub(crate) struct DueField<'a> {
    pub(crate) text: &'a DateText,
    pub(crate) is_wrong: bool,
    pub(crate) today: Date,
}

impl DueField<'_> {
    pub(crate) fn view<'a, M: Clone + 'a>(
        &self,
        localizer: &Localizer,
        on_input: fn(DateText) -> M,
        set: M,
        set_to: fn(Option<Date>) -> M,
    ) -> Element<'a, M> {
        let region = localizer.region();
        let typed = row![
            small_field(&dates::form(localizer), &self.text.text(region))
                .on_input(move |text| on_input(DateText::typed(region, text)))
                .on_submit(set.clone())
                .width(WIDTH),
            small_button(localizer.text("tasks-due-set"), style::secondary)
                .on_press(set)
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let after = |days: i64| self.today.checked_add(days.days()).ok();
        let shortcuts = [
            ("tasks-due-today", Some(self.today)),
            ("tasks-due-tomorrow", after(1)),
            ("tasks-due-week", after(7)),
            ("tasks-due-remove", None),
        ]
        .map(|(label, date)| {
            button(text(localizer.text(label)).size(font_size::SMALL))
                .padding([gap::XXS, gap::XS])
                .style(style::link)
                .on_press(set_to(date))
                .into()
        });
        // The first word is below the text of the field.
        let shortcuts = container(row(shortcuts)).padding(padding::left(gap::XS));
        let wrong = self
            .is_wrong
            .then(|| problem(with_example(localizer, "tasks-due-invalid")));
        column![column![typed, shortcuts].spacing(gap::XXS)]
            .push(wrong)
            .spacing(gap::XS)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use jiff::civil::date;

    use super::*;

    fn us() -> Region {
        Region::of_tag("en-US").unwrap()
    }

    #[test]
    fn a_saved_date_shows_in_the_form_of_the_country() {
        let saved = DateText::Date(Some(date(2026, 12, 30)));

        assert_eq!(saved.text(us()), "12/30/2026");
        assert_eq!(saved.text(Region::of_tag("en-GB").unwrap()), "30/12/2026");
        assert_eq!(saved.date(), Ok(Some(date(2026, 12, 30))));
        assert_eq!(DateText::default().text(us()), "");
    }

    #[test]
    fn a_typed_text_stays_as_the_person_typed_it() {
        let read = |text: &str| {
            let typed = DateText::typed(us(), text.to_owned());
            assert_eq!(typed.text(us()), text);
            typed.date()
        };

        assert_eq!(read("1/5/27"), Ok(Some(date(2027, 1, 5))));
        assert_eq!(read("  "), Ok(None));
        assert_eq!(read("in May"), Err(NotADate));
    }
}
