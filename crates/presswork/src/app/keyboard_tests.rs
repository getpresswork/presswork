use std::fs;

use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use presswork_editor::Editor;
use presswork_log::LogStore;

use super::{App, Message, find_bar, menu};
use crate::search_everywhere;
use crate::testing::Hands;

const BOOK: &str = "= First\n\nThe contents of the book.\n";

fn hands(text: &str) -> Hands {
    let mut app = App::with_toolchains(LogStore::with_capacity(10), None);
    app.editor = Editor::new(text);
    Hands::on(app)
}

fn text(hands: &Hands) -> String {
    hands.app.editor.document().buffer().to_string()
}

#[test]
fn the_find_bar_keeps_the_keyboard_when_the_path_of_headings_comes() {
    let mut hands = hands(&format!("No heading here.\n\n{BOOK}"));
    hands.app.compile_now();
    hands.press_letter("f", Modifiers::COMMAND);

    hands.types("contents");

    assert!(hands.app.find.is_open());
    assert_eq!(text(&hands), format!("No heading here.\n\n{BOOK}"));
    assert_eq!(hands.app.editor.selected_text(), "contents");
}

#[test]
fn a_closed_dialog_gives_the_keyboard_back_to_the_text() {
    let mut hands = hands("");
    let close = |hands: &mut Hands| hands.tell(Message::Escape);

    hands.press_letter(",", Modifiers::COMMAND);
    close(&mut hands);
    hands.types("a");
    hands.tell(Message::ToggleMenu);
    close(&mut hands);
    hands.types("b");
    hands.press_letter("k", Modifiers::COMMAND);
    close(&mut hands);
    hands.types("c");
    hands.press_letter("k", Modifiers::COMMAND);
    let words = "logs".to_owned();
    hands.tell(Message::Search(search_everywhere::Message::Query(words)));
    hands.tell(Message::Search(search_everywhere::Message::Submit));
    hands.types("d");

    assert_eq!(text(&hands), "abcd");
}

#[test]
fn a_dialog_from_the_menu_keeps_the_keyboard() {
    let mut hands = hands("");

    hands.tell(Message::ToggleMenu);
    hands.tell(Message::MenuItem(menu::Item::Settings));
    hands.types("a");

    assert!(hands.app.settings.is_open());
    assert_eq!(text(&hands), "");
}

#[test]
fn enter_in_the_search_of_vim_goes_back_to_the_text() {
    let mut hands = hands("one two one two\n");
    hands.tell(Message::ToggleMenu);
    hands.tell(Message::MenuItem(menu::Item::Vim));
    hands.types("/");
    assert!(hands.app.find.is_open());

    hands.types("two");
    hands.press(Named::Enter, Modifiers::empty());

    assert!(!hands.app.find.is_open());
    hands.types("n");
    assert_eq!(hands.app.cursor().offset(), 12);
    hands.types("n");
    assert_eq!(hands.app.cursor().offset(), 4);
}

#[test]
fn the_find_shortcut_keeps_a_pattern_that_found_the_selection() {
    let mut hands = hands("Table 1 and Table 2\n");
    hands.press_letter("f", Modifiers::COMMAND);
    hands.tell(Message::Find(find_bar::Message::Pattern));
    hands.types(r"Table \d");
    assert_eq!(hands.app.editor.selected_text(), "Table 1");

    hands.press_letter("h", Modifiers::COMMAND);
    hands.press_letter("f", Modifiers::COMMAND);
    hands.press(Named::Enter, Modifiers::empty());

    assert_eq!(hands.app.editor.selected_text(), "Table 2");
}

#[test]
fn a_wrong_file_name_keeps_the_keyboard_in_its_field() {
    let folder = tempfile::tempdir().unwrap();
    let manifest = "[project]\nname = \"The Book\"\n";
    fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
    fs::write(folder.path().join("main.typ"), BOOK).unwrap();
    let mut hands = hands("");
    hands.tell(Message::FolderPicked(Some(folder.path().to_path_buf())));
    hands.tell(Message::Files(super::file_panel::Message::New));

    hands.types("main.typ");
    hands.press(Named::Enter, Modifiers::empty());
    hands.types("2");

    assert_eq!(text(&hands), BOOK);
}

#[test]
fn the_menu_key_opens_the_commands_for_the_text() {
    let mut hands = hands("One line.");
    hands.tell(Message::ToggleMenu);
    hands.tell(Message::Escape);
    hands.redraw();

    hands.press(Named::ContextMenu, Modifiers::empty());

    assert!(hands.shows("Go to the definition"));
    hands.press(Named::ArrowDown, Modifiers::empty());
    hands.press(Named::ArrowDown, Modifiers::empty());
    hands.press(Named::Enter, Modifiers::empty());
    assert!(!hands.shows("Go to the definition"));
    assert_eq!(hands.app.editor.selected_text(), "One line.");
}
