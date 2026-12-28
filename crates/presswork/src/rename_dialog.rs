use std::collections::BTreeSet;

use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{column, container, row, space};
use presswork_typst::is_label_name;
use presswork_ui::control::WithKeys as _;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog, dialog_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};

use crate::i18n::{FluentArgs, Localizer};

pub(crate) const NAME_INPUT: &str = "rename-name";
const DIALOG_WIDTH: f32 = 420.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 10] = [
    "rename-end",
    "menu-rename-label",
    "rename-title",
    "rename-places",
    "rename-not-valid",
    "rename-taken",
    "rename-save",
    "rename-cancel",
    "rename-needs-label",
    "rename-citation",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Name(String),
    Save,
    Cancel,
}

#[derive(Debug)]
pub(crate) struct RenameDialog {
    old: String,
    name: String,
    places: usize,
    files: usize,
    taken: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Fault {
    NotValid,
    End,
    Taken,
}

impl RenameDialog {
    pub(crate) fn new(
        old: String,
        places: usize,
        files: usize,
        mut taken: BTreeSet<String>,
    ) -> Self {
        taken.remove(&old);
        Self {
            name: old.clone(),
            old,
            places,
            files,
            taken,
        }
    }

    pub(crate) fn set_name(&mut self, name: String) {
        self.name = name;
    }

    fn fault(&self) -> Option<Fault> {
        let name = self.name.trim();
        if self.taken.contains(name) {
            Some(Fault::Taken)
        } else if !name.is_empty() && !is_label_name(name) {
            let start = name.trim_end_matches([':', '.']);
            Some(if is_label_name(start) {
                Fault::End
            } else {
                Fault::NotValid
            })
        } else {
            None
        }
    }

    pub(crate) fn names(&self) -> Option<(String, String)> {
        let name = self.name.trim();
        let ready = !name.is_empty() && name != self.old && self.fault().is_none();
        ready.then(|| (self.old.clone(), name.to_owned()))
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut args = FluentArgs::new();
        args.set("name", self.old.clone());
        args.set("places", self.places);
        args.set("files", self.files);
        let title = text(localizer.format("rename-title", &args))
            .font(font::UI_SEMIBOLD)
            .size(font_size::LARGE)
            .line_height(line_height::LARGE);
        let field = text_input("", &self.name)
            .id(NAME_INPUT)
            .on_input(Message::Name)
            .on_submit(Message::Save)
            .font(font::MONO)
            .padding([gap::XS + gap::XXS, gap::S])
            .style(style::field);
        let (note, tone) = match self.fault() {
            None => (localizer.format("rename-places", &args), Tone::Neutral),
            Some(Fault::NotValid) => (localizer.text("rename-not-valid"), Tone::Danger),
            Some(Fault::End) => (localizer.text("rename-end"), Tone::Danger),
            Some(Fault::Taken) => {
                args.set("name", self.name.trim().to_owned());
                (localizer.format("rename-taken", &args), Tone::Danger)
            }
        };
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("rename-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text("rename-save"), style::primary)
                .on_press_maybe(self.names().map(|_| Message::Save))
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let content = column![
            title,
            field,
            text(note).size(font_size::SMALL).style(style::tone(tone)),
            buttons,
        ]
        .spacing(gap::M);
        dialog(
            container(content)
                .padding(gap::L)
                .width(DIALOG_WIDTH)
                .style(style::popup),
        )
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn dialog_of(name: &str) -> RenameDialog {
        let taken = ["paper", "ink"].into_iter().map(str::to_owned).collect();
        let mut dialog = RenameDialog::new("paper".to_owned(), 3, 2, taken);
        dialog.set_name(name.to_owned());
        dialog
    }

    fn shows(dialog: &RenameDialog, words: &str) -> bool {
        simulator(dialog.view(&Localizer::english()))
            .find(words)
            .is_ok()
    }

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_new_name_must_be_valid_and_free() {
        assert_eq!(dialog_of("paper").names(), None);
        assert_eq!(dialog_of(" ").names(), None);
        assert_eq!(dialog_of("two words").names(), None);
        assert_eq!(dialog_of("ink").names(), None);
        assert_eq!(
            dialog_of(" stock ").names(),
            Some(("paper".to_owned(), "stock".to_owned()))
        );
    }

    #[test]
    fn the_dialog_tells_the_places_and_the_faults() {
        assert!(shows(&dialog_of("paper"), "Rename the label paper"));
        assert!(shows(&dialog_of("stock"), "Places: 3. Files: 2."));
        assert!(shows(
            &dialog_of("ink"),
            "The document already has the label ink."
        ));
        assert!(!shows(&dialog_of("two words"), "Places: 3. Files: 2."));
    }

    #[test]
    fn the_dialog_keeps_its_height_with_a_fault() {
        let localizer = Localizer::english();
        let save = |name: &str| {
            let dialog = dialog_of(name);
            let mut ui = simulator(dialog.view(&localizer));
            ui.find("Rename").unwrap().bounds().y
        };

        for name in ["ink", "two words", "stock:"] {
            assert_eq!(save(name), save("stock"), "{name}");
        }
    }

    #[test]
    fn the_button_saves_a_good_name() {
        let localizer = Localizer::english();
        let good = dialog_of("stock");
        let mut ui = simulator(good.view(&localizer));
        ui.click("Rename").unwrap();
        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Save]);

        let same = dialog_of("paper");
        let mut ui = simulator(same.view(&localizer));
        ui.click("Rename").unwrap();
        assert_eq!(ui.into_messages().count(), 0);
    }
}
