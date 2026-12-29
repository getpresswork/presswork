use iced::alignment::Vertical;
use iced::widget::{Id, button, container, row, space, tooltip};
use iced::{Element, Fill};
use presswork_ui::confirm::confirms;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::widget::text;
use presswork_ui::{font, size, space as gap, style};

use crate::chrome;
use crate::i18n::Localizer;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 1] = ["tool-hide"];

pub(crate) fn hide_id(name: &str) -> String {
    format!("{name}-hide")
}

pub(crate) fn action<'a, M: Clone + 'a>(
    symbol: Icon,
    words: String,
    message: M,
    id: impl Into<Id>,
) -> Element<'a, M> {
    let control = button(icon(symbol).size(size::ICON_SMALL))
        .padding(gap::XXS)
        .style(style::ghost)
        .on_press(message);
    with_tip(control, words, id)
}

/// A button that copies. It shows a check mark after a press.
pub(crate) fn copy<'a, M: Clone + 'a>(
    words: String,
    message: M,
    id: impl Into<Id>,
) -> Element<'a, M> {
    let control = button(icon(Icon::Copy).size(size::ICON_SMALL))
        .padding(gap::XXS)
        .style(style::ghost)
        .on_press(message);
    with_tip(confirms(control), words, id)
}

fn with_tip<'a, M: 'a>(
    control: impl Into<Element<'a, M>>,
    words: String,
    id: impl Into<Id>,
) -> Element<'a, M> {
    container(chrome::tip(control, words, tooltip::Position::Bottom))
        .id(id)
        .into()
}

pub(crate) fn view<'a, M: Clone + 'a>(
    localizer: &Localizer,
    name: &str,
    title: String,
    actions: Vec<Element<'a, M>>,
    hide: M,
) -> Element<'a, M> {
    let hide = action(
        Icon::Minus,
        localizer.text("tool-hide"),
        hide,
        Id::from(hide_id(name)),
    );
    row![text(title).font(font::UI_SEMIBOLD), space::horizontal()]
        .extend(actions)
        .push(hide)
        .spacing(gap::XXS)
        .align_y(Vertical::Center)
        .into()
}

/// The text of each panel starts 12 pixels from its edge. The rows of a list have their own
/// padding, so a list is wider than the title: then only its highlight is nearer to the edge.
pub(crate) const AROUND_LISTS: [f32; 2] = [gap::S, gap::XS];

pub(crate) fn inset<'a, M: 'a>(content: impl Into<Element<'a, M>>) -> Element<'a, M> {
    container(content)
        .padding([0.0, gap::M - gap::XS])
        .width(Fill)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;

    #[derive(Debug, Clone, PartialEq)]
    enum Message {
        Hide,
        Add,
    }

    fn header() -> Element<'static, Message> {
        view(
            &Localizer::english(),
            "files",
            "Files".to_owned(),
            vec![action(
                Icon::FilePlus,
                "New file".to_owned(),
                Message::Add,
                "files-new",
            )],
            Message::Hide,
        )
    }

    #[test]
    fn each_text_of_the_header_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_click_on_hide_sends_the_hide_message() {
        let mut ui = simulator(header());

        ui.click(id(hide_id("files"))).unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Hide]);
    }

    #[test]
    fn a_click_on_an_action_sends_its_message() {
        let mut ui = simulator(header());

        ui.click(id("files-new")).unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Add]);
    }

    #[test]
    fn the_title_is_at_the_left_and_hide_is_the_last_button() {
        let mut ui = simulator(header());

        let title = ui.find("Files").unwrap().bounds();
        let new = ui.find(id("files-new")).unwrap().bounds();
        let hide = ui.find(id(hide_id("files"))).unwrap().bounds();

        assert!(title.x < new.x, "{title:?} {new:?}");
        assert!(new.x + new.width <= hide.x, "{new:?} {hide:?}");
        assert!(ui.find(Icon::Minus.unicode().to_string()).is_ok());
    }
}
