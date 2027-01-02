//! The data of a book for shops: the part of the Publish page that writes the ONIX file (D537).

use std::path::{Path, PathBuf};

use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{container, row};
use presswork_ui::page::Section;
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{small_button, text};
use presswork_ui::{font, font_size, space as gap};

use crate::export_check::with_buttons;
use crate::i18n::{FluentArgs, Localizer};

pub(crate) const EXPORT: &str = "shop-data-export-button";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "shop-data-title",
    "shop-data-format",
    "shop-data-written",
    "shop-data-missing",
    "shop-data-gap-isbn",
    "shop-data-gap-title",
    "shop-data-gap-publisher",
    "shop-data-gap-published",
    "shop-data-no-pages",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Message {
    Export,
    ShowInFolder,
}

#[derive(Debug, Default)]
enum Look {
    #[default]
    Idle,
    Written(PathBuf),
    Failed(String),
}

#[derive(Debug, Default)]
pub(crate) struct ShopPanel {
    look: Look,
}

impl ShopPanel {
    pub(crate) fn written(&mut self, file: PathBuf) {
        self.look = Look::Written(file);
    }

    pub(crate) fn failed(&mut self, words: String) {
        self.look = Look::Failed(words);
    }

    /// The file of the last export.
    pub(crate) fn file(&self) -> Option<&Path> {
        match &self.look {
            Look::Written(file) => Some(file),
            Look::Idle | Look::Failed(_) => None,
        }
    }

    /// `file` is the name of the file that the export writes.
    pub(crate) fn view<'a>(&'a self, file: &str, localizer: &Localizer) -> Element<'a, Message> {
        let export = small_button(localizer.text("publish-export"), style::secondary);
        let format = text(localizer.text("shop-data-format"))
            .size(font_size::SMALL)
            .style(style::muted);
        let words = text(file.to_owned())
            .font(font::MONO)
            .size(font_size::SMALL)
            .style(style::muted);
        let name = row![words, format]
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let result = match &self.look {
            Look::Idle => None,
            Look::Failed(words) => Some(status(Tone::Danger, words.clone())),
            Look::Written(_) => {
                let mut args = FluentArgs::new();
                args.set("file", file.to_owned());
                let done = status(Tone::Success, localizer.format("shop-data-written", &args));
                let show = small_button(localizer.text("publish-show"), style::secondary);
                Some(with_buttons(
                    done,
                    show.on_press(Message::ShowInFolder).into(),
                ))
            }
        };
        Section::new(localizer.text("shop-data-title"))
            .control(container(export.on_press(Message::Export)).id(EXPORT))
            .push(name)
            .push_maybe(result)
            .into()
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn shows(panel: &ShopPanel, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(panel.view("9783161484100.xml", &localizer))
            .find(words)
            .is_ok()
    }

    #[test]
    fn each_text_of_the_panel_is_in_both_languages() {
        for localizer in [Localizer::english(), Localizer::spanish()] {
            for id in TEXT_IDS {
                assert_ne!(localizer.text(id), id, "{id}");
            }
        }
    }

    #[test]
    fn the_part_names_the_file_before_the_first_export() {
        let panel = ShopPanel::default();

        assert!(shows(&panel, "Data for shops"));
        assert!(shows(&panel, "9783161484100.xml"));
        assert!(shows(&panel, "ONIX 3.0"));
        assert!(!shows(&panel, "Show in folder"));
    }

    #[test]
    fn a_written_file_has_a_line_with_a_button_for_its_folder() {
        let mut panel = ShopPanel::default();

        panel.written(PathBuf::from("/book/9783161484100.xml"));

        assert!(shows(&panel, "Presswork wrote 9783161484100.xml."));
        assert!(shows(&panel, "Show in folder"));
        assert_eq!(panel.file(), Some(Path::new("/book/9783161484100.xml")));
    }

    #[test]
    fn a_refused_export_shows_its_reason() {
        let mut panel = ShopPanel::default();
        panel.written(PathBuf::from("/book/9783161484100.xml"));

        panel.failed("The disk is full.".to_owned());

        assert!(shows(&panel, "The disk is full."));
        assert_eq!(panel.file(), None);
    }
}
