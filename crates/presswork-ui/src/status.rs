//! One line about a state. The icon has the color of the status, and the words have the color
//! of body text. A page with more than one message then stays easy to read.

use iced::Element;
use iced::widget::text::IntoFragment;
use iced::widget::{container, row};

use crate::icon::{Icon, icon};
use crate::style::{self, Tone};
use crate::widget::text;
use crate::{focus, font_size, line_height, size, space};

impl Tone {
    /// The icon that has the same meaning in the full application.
    #[must_use]
    pub fn symbol(self) -> Icon {
        match self {
            Self::Danger => Icon::CircleX,
            Self::Warning => Icon::TriangleAlert,
            Self::Success => Icon::CircleCheck,
            Self::Neutral | Self::Accent | Self::Info => Icon::Info,
        }
    }
}

pub fn status<'a, Message: 'a>(tone: Tone, words: impl IntoFragment<'a>) -> Element<'a, Message> {
    with_symbol(tone.symbol(), tone, words)
}

/// What is wrong with a complete page or dialog. [`focus::Step::Problem`] finds it. The problem
/// of one field is a [`crate::widget::problem`].
pub fn trouble<'a, Message: 'a>(words: impl IntoFragment<'a>) -> Element<'a, Message> {
    focus::problem(status(Tone::Danger, words))
}

/// A state with its own icon, such as work in progress.
pub fn with_symbol<'a, Message: 'a>(
    symbol: Icon,
    tone: Tone,
    words: impl IntoFragment<'a>,
) -> Element<'a, Message> {
    row![mark(symbol, tone), text(words).size(font_size::SMALL)]
        .spacing(space::S)
        .into()
}

/// The icon is in the middle of the first line, also if the words need more lines.
#[must_use]
pub fn mark<'a, Message: 'a>(symbol: Icon, tone: Tone) -> Element<'a, Message> {
    container(icon(symbol).size(size::ICON_SMALL).style(style::tone(tone)))
        .center_x(size::ICON_SMALL)
        .center_y(line_height::BODY_PIXELS)
        .into()
}

#[cfg(test)]
mod tests {
    use iced::{Settings, Size};
    use iced_test::simulator::Simulator;

    use super::*;

    const LONG: &str = "The disk is full. Delete files that you do not need, and export again.";

    fn shown(width: f32, words: &'static str) -> Simulator<'static, ()> {
        let line = container(status(Tone::Danger, words));
        Simulator::with_size(Settings::default(), Size::new(width, 200.0), line)
    }

    #[test]
    fn the_words_start_at_one_place_with_each_icon() {
        let starts = [Tone::Danger, Tone::Warning, Tone::Success, Tone::Neutral].map(|tone| {
            let line: Element<'_, ()> = status(tone, "The state");
            let mut ui = iced_test::simulator(line);
            ui.find("The state").unwrap().bounds().x
        });

        assert!(starts.iter().all(|start| (start - starts[0]).abs() < 0.01));
    }

    #[test]
    fn a_long_message_wraps_and_its_icon_stays_at_the_first_line() {
        let symbol = Icon::CircleX.unicode().to_string();
        let mut ui = shown(200.0, LONG);
        let words = ui.find(LONG).unwrap().bounds();
        let icon = ui.find(symbol.as_str()).unwrap().bounds();

        assert!(words.height > 2.0 * line_height::BODY_PIXELS);
        assert!(words.x + words.width <= 200.0);
        let first = words.y + line_height::BODY_PIXELS / 2.0;
        assert!((icon.center_y() - first).abs() < 0.01);
        assert!((words.x - size::ICON_SMALL - space::S).abs() < 0.01);
    }
}
