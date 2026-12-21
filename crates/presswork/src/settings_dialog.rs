use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{button, checkbox, column, container, row, space, text};
use presswork_ui::theme::Scheme;
use presswork_ui::widget::dialog_button;
use presswork_ui::{font, font_size, size, space as gap, style};

use crate::app::Message;
use crate::appearance::{Appearance, Brightness};
use crate::i18n::Localizer;
use crate::menu::Item;

const LABEL_WIDTH: f32 = 120.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 6] = [
    "settings-title",
    "settings-colors",
    "settings-brightness",
    "settings-editor",
    "settings-windows",
    "settings-close",
];

#[derive(Debug, Default)]
pub(crate) struct SettingsDialog {
    open: bool,
}

impl SettingsDialog {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(crate) fn view<'a>(localizer: &Localizer, appearance: &Appearance) -> Element<'a, Message> {
        let choice = |item: Item, selected: bool| -> Element<'a, Message> {
            button(text(localizer.text(item.text_id())).size(font_size::SMALL))
                .padding([gap::XS, gap::S])
                .style(style::tab(selected))
                .on_press(Message::MenuItem(item))
                .into()
        };
        let schemes =
            row(Scheme::ALL
                .map(|scheme| choice(Item::Scheme(scheme), scheme == appearance.scheme())))
            .spacing(gap::XS);
        let brightness = row(Brightness::ALL.map(|brightness| {
            choice(
                Item::Brightness(brightness),
                brightness == appearance.brightness(),
            )
        }))
        .spacing(gap::XS);
        let vim = checkbox(appearance.vim())
            .label(localizer.text(Item::Vim.text_id()))
            .text_size(font_size::SMALL)
            .on_toggle(|_| Message::MenuItem(Item::Vim));
        let motion = checkbox(appearance.motion())
            .label(localizer.text(Item::Motion.text_id()))
            .text_size(font_size::SMALL)
            .on_toggle(|_| Message::MenuItem(Item::Motion));
        let autosave = checkbox(appearance.autosave())
            .label(localizer.text(Item::Autosave.text_id()))
            .text_size(font_size::SMALL)
            .on_toggle(|_| Message::MenuItem(Item::Autosave));
        let words =
            button(text(localizer.text(Item::PersonalWords.text_id())).size(font_size::SMALL))
                .padding([gap::XS, gap::S])
                .style(style::secondary)
                .on_press(Message::MenuItem(Item::PersonalWords));
        let content = column![
            text(localizer.text("settings-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE),
            line(localizer.text("settings-colors"), schemes),
            line(localizer.text("settings-brightness"), brightness),
            line(localizer.text("settings-windows"), motion),
            line(localizer.text("settings-editor"), autosave),
            line(String::new(), vim),
            line(String::new(), words),
            row![
                space::horizontal(),
                dialog_button(localizer.text("settings-close"), style::secondary)
                    .on_press(Message::MenuItem(Item::Settings)),
            ],
        ]
        .spacing(gap::M);
        let card = container(content)
            .padding(gap::L)
            .width(size::DIALOG)
            .style(style::popup);
        presswork_ui::widget::dialog(card)
    }
}

fn line<'a>(label: String, control: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![
        text(label)
            .size(font_size::SMALL)
            .style(style::muted)
            .width(LABEL_WIDTH),
        control.into(),
    ]
    .align_y(Vertical::Center)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    #[test]
    fn each_control_sends_its_command() {
        let localizer = Localizer::english();
        for (label, item) in [
            ("Adwaita", Item::Scheme(Scheme::Adwaita)),
            ("Dark", Item::Brightness(Brightness::Dark)),
            ("Open personal dictionary", Item::PersonalWords),
            ("Close", Item::Settings),
        ] {
            let mut ui = simulator(SettingsDialog::view(&localizer, &Appearance::default()));

            ui.click(label).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::MenuItem(sent)] if *sent == item),
                "{label}: {messages:?}"
            );
        }
    }

    #[test]
    fn each_text_of_the_settings_is_in_english() {
        let localizer = Localizer::english();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id);
        }
        for item in [
            Item::Settings,
            Item::Vim,
            Item::Motion,
            Item::Autosave,
            Item::PersonalWords,
        ]
        .into_iter()
        .chain(Scheme::ALL.map(Item::Scheme))
        .chain(Brightness::ALL.map(Item::Brightness))
        {
            assert_ne!(localizer.text(item.text_id()), item.text_id());
        }
    }
}
