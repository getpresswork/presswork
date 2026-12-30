//! The commands of the menus that open with a right-click.

use std::hash::Hash;
use std::path::Path;

use iced::Element;
use iced::widget::text_editor::Content;
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::field::{self, CommandWords, FieldWords, field_menu};
use presswork_ui::icon::Icon;

use crate::chrome;
use crate::i18n::Localizer;

const OPEN: &str = "right-click-open";
const GO: &str = "right-click-go";
const COPY: &str = "right-click-copy";
pub(crate) const COPY_PATH: &str = "right-click-copy-path";
pub(crate) const SHOW_FOLDER: &str = "right-click-show-folder";

pub(crate) fn entry<Message>(
    localizer: &Localizer,
    icon: Icon,
    id: &str,
    message: Message,
) -> Entry<Message> {
    Entry::new(icon, localizer.text(id), message)
}

/// The command that a click on the row does too.
pub(crate) fn open<Message>(localizer: &Localizer, message: Message) -> Entry<Message> {
    entry(localizer, Icon::SquareArrowOutUpRight, OPEN, message)
}

pub(crate) fn go<Message>(localizer: &Localizer, message: Message) -> Entry<Message> {
    entry(localizer, Icon::CornerDownRight, GO, message)
}

pub(crate) fn copy<Message>(localizer: &Localizer, message: Message) -> Entry<Message> {
    entry(localizer, Icon::Copy, COPY, message)
}

/// A row of a list with a menu.
pub(crate) fn row_menu<'a, Message: 'a>(
    row: impl Into<Element<'a, Message>>,
    name: impl Hash,
    localizer: &Localizer,
    entries: impl Fn(&Localizer) -> Vec<Entry<Message>> + 'a,
) -> Element<'a, Message> {
    let localizer = localizer.clone();
    context_menu(row, name, move || entries(&localizer)).into()
}

/// A field with more than one line, and the menu of the other fields.
pub(crate) fn text_area<'a, Message: 'a>(
    field: impl Into<Element<'a, Message>>,
    content: &Content,
) -> Element<'a, Message> {
    field_menu(field, content.selection().is_some())
}

/// Gives the text fields their words in the language of the person.
pub(crate) fn name_field_commands(localizer: &Localizer) {
    let command = |id, key| CommandWords {
        words: localizer.text(id),
        keys: chrome::shortcut(localizer, key),
    };
    field::set_words(FieldWords {
        cut: command("text-menu-cut", 'X'),
        copy: command("text-menu-copy", 'C'),
        paste: command("text-menu-paste", 'V'),
        select_all: command("text-menu-select-all", 'A'),
    });
}

/// The commands for each file that has a place on this computer or in a project.
pub(crate) fn path_entries<Message>(
    localizer: &Localizer,
    path: &Path,
    on_this_computer: bool,
    copy: fn(std::path::PathBuf) -> Message,
    show: fn(std::path::PathBuf) -> Message,
) -> Vec<Entry<Message>> {
    let mut entries =
        vec![entry(localizer, Icon::Copy, COPY_PATH, copy(path.to_path_buf())).group()];
    if on_this_computer {
        let show = show(path.to_path_buf());
        entries.push(entry(localizer, Icon::FolderOpen, SHOW_FOLDER, show));
    }
    entries
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_ui::widget::text_input;

    use super::*;
    use crate::i18n::Language;

    fn shows(words: &str) -> bool {
        let field = text_input("", "Ink").on_input(|text| text);
        let mut ui = simulator(field);
        assert!(crate::testing::right_click(&mut ui, "Ink"));
        ui.find(words).is_ok()
    }

    #[test]
    fn the_text_fields_have_their_commands_in_the_language_of_the_person() {
        name_field_commands(&Localizer::english());
        assert!(shows("Select all"));
        assert!(shows(&chrome::shortcut(&Localizer::english(), 'A')));

        name_field_commands(&Localizer::new(Language::Spanish));
        assert!(shows("Seleccionar todo"));
        assert!(!shows("Select all"));
    }

    #[test]
    fn a_field_with_lines_has_the_menu() {
        name_field_commands(&Localizer::english());
        let content = Content::with_text("Ink");
        let editor = iced::widget::text_editor(&content)
            .placeholder("Notes")
            .on_action(|action| action);
        let mut ui = simulator(text_area(editor, &content));

        ui.point_at(iced::Point::new(40.0, 10.0));
        let press = iced::mouse::Event::ButtonPressed(iced::mouse::Button::Right);
        ui.simulate([iced::Event::Mouse(press)]);

        assert!(ui.find("Paste").is_ok());
    }
}
