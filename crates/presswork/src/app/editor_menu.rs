//! The menu that opens with a right-click in the text.

use iced::{Element, Task};
use presswork_editor::{Action, CompletionList, Deletion};
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::icon::Icon;

use super::{App, EDITOR, ListCommand, Message};
use crate::app::rename::label_at;
use crate::menu::Item;
use crate::right_click::entry;
use crate::{chrome, corrections_panel, index_panel, ticket_panel};

/// A longer list hides the other commands. Ctrl+Period shows all corrections.
const MOST_CORRECTIONS: usize = 5;

#[derive(Debug, Clone)]
pub(crate) enum TextMenuMessage {
    /// The menu opens for the selection or for the text at the cursor.
    Open,
    Correct(usize),
    Cut,
    Copy,
    Paste,
    Pasted(Option<String>),
}

/// What the text at the cursor permits. The app finds this one time for each menu,
/// because the menu is made again for each frame.
#[derive(Debug, Default)]
pub(super) struct TextMenu {
    waits: bool,
    corrections: Option<CompletionList>,
    commands: Vec<ListCommand>,
    on_label: bool,
    on_words: bool,
}

impl App {
    pub(super) fn text_menu_message(&mut self, message: TextMenuMessage) -> Task<Message> {
        match message {
            TextMenuMessage::Open => self.open_text_menu(),
            TextMenuMessage::Correct(index) => {
                let menu = std::mem::take(&mut self.beside.text_menu);
                self.help.completions = menu.corrections;
                self.commands = menu.commands;
                self.apply_completion(index)
            }
            TextMenuMessage::Cut => {
                let copied = iced::clipboard::write(self.editor.selected_text());
                Task::batch([copied, self.edit(Action::Delete(Deletion::Backward))])
            }
            TextMenuMessage::Copy => iced::clipboard::write(self.editor.selected_text()),
            TextMenuMessage::Paste => {
                iced::clipboard::read().map(|text| Message::TextMenu(TextMenuMessage::Pasted(text)))
            }
            TextMenuMessage::Pasted(text) => match text.filter(|text| !text.is_empty()) {
                Some(text) => self.edit(Action::Paste(text)),
                None => self.paste_other(),
            },
        }
    }

    fn open_text_menu(&mut self) -> Task<Message> {
        let on_label = self.edits_typst() && self.is_on_label();
        self.beside.text_menu = TextMenu {
            waits: true,
            on_label,
            on_words: self.has_words_for_index(),
            ..TextMenu::default()
        };
        self.help.completions = None;
        self.commands = Vec::new();
        let search = self.request_corrections();
        if search.units() == 0 {
            self.fill_text_menu();
        }
        search
    }

    /// Moves the corrections from the list at the cursor to the menu that waits for them.
    pub(super) fn fill_text_menu(&mut self) {
        if self.beside.text_menu.waits {
            self.help.tooltip = None;
            self.beside.text_menu.waits = false;
            self.beside.text_menu.corrections = self.help.completions.take();
            self.beside.text_menu.commands = std::mem::take(&mut self.commands);
        }
    }

    fn is_on_label(&self) -> bool {
        let buffer = self.editor.document().buffer();
        let cursor = self.cursor();
        let line = buffer.line_of(cursor);
        let column = cursor.offset() - buffer.line_start(line).offset();
        buffer
            .line(line)
            .is_some_and(|text| label_at(&text, column).is_some())
    }

    pub(super) fn with_text_menu<'a>(
        &'a self,
        editor: Element<'a, Message>,
    ) -> Element<'a, Message> {
        context_menu(editor, EDITOR, || self.text_entries())
            .without_mark()
            .ready(!self.beside.text_menu.waits)
            .into()
    }

    pub(super) fn text_entries(&self) -> Vec<Entry<Message>> {
        let words = &self.localizer;
        let menu = &self.beside.text_menu;
        let mut entries = self.correction_entries();
        let has_selection = !self.editor.selected_text().is_empty();
        let own = |icon, id, letter, message| {
            entry(words, icon, id, Message::TextMenu(message)).keys(chrome::shortcut(words, letter))
        };
        entries.extend([
            own(Icon::Scissors, "text-menu-cut", 'X', TextMenuMessage::Cut)
                .enabled(has_selection)
                .group(),
            own(Icon::Copy, "text-menu-copy", 'C', TextMenuMessage::Copy).enabled(has_selection),
            own(
                Icon::ClipboardPaste,
                "text-menu-paste",
                'V',
                TextMenuMessage::Paste,
            ),
            entry(
                words,
                Icon::TextSelect,
                "text-menu-select-all",
                Message::Editor(Action::SelectAll),
            )
            .keys(chrome::shortcut(words, 'A')),
        ]);
        let comment = Message::MenuItem(Item::Comment);
        let comment = entry(words, Item::Comment.icon(), "text-menu-comment", comment);
        let comment = self.with_keys(Item::Comment, comment);
        if self.edits_typst() {
            entries.extend([
                self.command_entry(Item::Bold).group(),
                self.command_entry(Item::Italic),
                comment,
            ]);
        } else {
            entries.push(comment.group());
        }
        if self.edits_typst() || self.edits_python() {
            let definition = Message::Definition(self.cursor());
            entries.push(
                entry(
                    words,
                    Icon::CornerDownRight,
                    "text-menu-definition",
                    definition,
                )
                .group(),
            );
        }
        if menu.on_label {
            entries.push(self.command_entry(Item::RenameLabel));
        }
        if self.edits_typst() {
            let mark = Message::Index(index_panel::Message::Mark);
            entries.push(
                self.with_keys(
                    Item::Index,
                    entry(words, Icon::BookA, "text-menu-index", mark),
                )
                .enabled(menu.on_words)
                .group(),
            );
        }
        if self.project.is_some() {
            let correction = Message::Corrections(corrections_panel::Message::Start);
            entries.push(
                entry(words, Icon::BookCheck, "text-menu-correction", correction)
                    .enabled(has_selection),
            );
        }
        if self.server_project.is_some() {
            let ticket = Message::Tickets(ticket_panel::Message::Start);
            entries.push(
                entry(words, Icon::MessageSquarePlus, "text-menu-ticket", ticket)
                    .enabled(has_selection),
            );
        }
        entries
    }

    fn correction_entries(&self) -> Vec<Entry<Message>> {
        let menu = &self.beside.text_menu;
        let Some(list) = &menu.corrections else {
            return Vec::new();
        };
        let commands_start = list.items.len() - menu.commands.len();
        let shown =
            (0..commands_start.min(MOST_CORRECTIONS)).chain(commands_start..list.items.len());
        shown
            .map(|index| {
                let icon = if index < commands_start {
                    Icon::SpellCheck
                } else {
                    Icon::Check
                };
                let message = Message::TextMenu(TextMenuMessage::Correct(index));
                Entry::new(icon, list.items[index].label.clone(), message)
            })
            .collect()
    }

    fn command_entry(&self, item: Item) -> Entry<Message> {
        let command = entry(
            &self.localizer,
            item.icon(),
            item.text_id(),
            Message::MenuItem(item),
        );
        self.with_keys(item, command)
    }

    fn with_keys(&self, item: Item, entry: Entry<Message>) -> Entry<Message> {
        match item.keys(&self.localizer) {
            Some(keys) => entry.keys(keys),
            None => entry,
        }
    }
}
