use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable::unfocus;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::operation;
use iced::{Subscription, Task, event, keyboard, window};
use presswork_ui::focus::{self, Step};

use super::{App, Message, escape_key};
use crate::table_builder::TableBuilder;
use crate::{
    book_details, cover_dialog, design_dialog, export_form, image_dialog, lock_dialog,
    math_builder, menu, new_project, publish_view, rename_dialog, server_dialog, support_bundle,
    table_builder,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Form {
    Server(Option<server_dialog::Mode>, bool),
    Settings,
    Support,
    Table,
    Design,
    Details,
    Image,
    Cover,
    Export,
    NewProject,
    Math,
    Rename,
    Lock,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FormKey {
    Enter,
    Up,
    Down,
}

impl Form {
    fn cancel(self) -> Message {
        match self {
            Self::Server(..) => Message::Server(server_dialog::Message::Close),
            Self::Settings => Message::MenuItem(menu::Item::Settings),
            Self::Support => Message::Support(support_bundle::Message::Cancel),
            Self::Table => Message::Table(table_builder::Message::Cancel),
            Self::Design => Message::Design(design_dialog::Message::Cancel),
            Self::Details => Message::Details(book_details::Message::Cancel),
            Self::Image => Message::Image(image_dialog::Message::Cancel),
            Self::Cover => Message::Cover(cover_dialog::Message::Cancel),
            Self::Export => {
                Message::Publish(publish_view::Message::Form(export_form::Message::Cancel))
            }
            Self::NewProject => Message::NewProject(new_project::Message::Cancel),
            Self::Math => Message::Math(math_builder::Message::Cancel),
            Self::Rename => Message::Rename(rename_dialog::Message::Cancel),
            Self::Lock => Message::Lock(lock_dialog::Message::Close),
        }
    }
}

impl App {
    pub(super) fn open_form(&self) -> Option<Form> {
        let dialogs = &self.dialogs;
        [
            (
                self.server_dialog.is_open(),
                Form::Server(self.server_dialog.form(), self.server_dialog.needs_code()),
            ),
            (self.settings.is_open(), Form::Settings),
            (self.support.is_some(), Form::Support),
            (dialogs.table.is_some(), Form::Table),
            (dialogs.design.is_some(), Form::Design),
            (dialogs.details.is_some(), Form::Details),
            (dialogs.image.is_some(), Form::Image),
            (dialogs.cover.is_some(), Form::Cover),
            (self.publish.has_form(), Form::Export),
            (self.new_project.is_some(), Form::NewProject),
            (dialogs.math.is_some(), Form::Math),
            (dialogs.rename.is_some(), Form::Rename),
            (dialogs.lock.is_some(), Form::Lock),
        ]
        .into_iter()
        .find_map(|(open, form)| open.then_some(form))
    }

    pub(super) fn cancel_form(&self) -> Option<Message> {
        self.open_form().map(Form::cancel)
    }

    pub(super) fn form_keys(&self) -> Option<Subscription<Message>> {
        (self.open_form().is_some() || self.admin.is_some()).then(|| event::listen_with(dialog_key))
    }

    pub(super) fn form_key(&mut self, key: FormKey) -> Task<Message> {
        match self.open_form() {
            Some(Form::NewProject) => {
                let message = match key {
                    FormKey::Enter => new_project::Message::Enter,
                    FormKey::Up => new_project::Message::Previous,
                    FormKey::Down => new_project::Message::Next,
                };
                self.update(Message::NewProject(message))
            }
            Some(Form::Support) if key == FormKey::Enter => {
                self.update(Message::Support(support_bundle::Message::Save))
            }
            _ => Task::none(),
        }
    }

    pub(super) fn focus_new_form(&self, before: Option<Form>) -> Task<Message> {
        match self.open_form() {
            form if form == before => Task::none(),
            Some(Form::Server(_, true)) => operation::focus(server_dialog::CODE_INPUT),
            Some(Form::Server(..)) => operate(unfocus()).chain(operate(focus::step(Step::First))),
            Some(_) => operate(focus::step(Step::First)),
            None => Task::none(),
        }
    }

    pub(super) fn tab_key(&self, key: &Key, modifiers: Modifiers) -> Option<Task<Message>> {
        if *key != Key::Named(Named::Tab) || modifiers.command() || modifiers.alt() {
            return None;
        }
        let back = modifiers.shift();
        Some(if self.dialogs.table.is_some() {
            TableBuilder::step(back).map(Message::Table)
        } else {
            operate(focus::step(if back { Step::Previous } else { Step::Next }))
        })
    }
}

fn dialog_key(event: iced::Event, status: event::Status, window: window::Id) -> Option<Message> {
    if let iced::Event::Keyboard(keyboard::Event::KeyPressed {
        key: Key::Named(key),
        repeat: false,
        ..
    }) = &event
        && status == event::Status::Ignored
    {
        match key {
            Named::Enter => return Some(Message::FormKey(FormKey::Enter)),
            Named::ArrowUp => return Some(Message::FormKey(FormKey::Up)),
            Named::ArrowDown => return Some(Message::FormKey(FormKey::Down)),
            _ => {}
        }
    }
    escape_key(event, status, window)
}

#[cfg(test)]
mod tests {
    use super::super::send;
    use super::*;
    use crate::server_dialog::Mode;
    use crate::testing::Hands;

    fn hands() -> Hands {
        Hands::on(App::with_toolchains(
            presswork_log::LogStore::with_capacity(10),
            None,
        ))
    }

    #[test]
    fn the_keys_select_a_template_and_make_the_project() {
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(&mut app, Message::MenuItem(menu::Item::NewProject));
        let template = |app: &App| app.new_project.as_ref().unwrap().template;
        let first = template(&app);

        send(&mut app, Message::FormKey(FormKey::Down));
        assert_ne!(template(&app), first);

        send(&mut app, Message::FormKey(FormKey::Up));
        assert_eq!(template(&app), first);
    }

    #[test]
    fn the_keys_of_a_form_are_enter_and_the_vertical_arrows() {
        let of = |named| {
            dialog_key(
                crate::testing::key_press(named),
                event::Status::Ignored,
                window::Id::unique(),
            )
        };

        assert!(matches!(
            of(Named::Enter),
            Some(Message::FormKey(FormKey::Enter))
        ));
        assert!(matches!(
            of(Named::ArrowUp),
            Some(Message::FormKey(FormKey::Up))
        ));
        assert!(matches!(
            of(Named::ArrowDown),
            Some(Message::FormKey(FormKey::Down))
        ));
        assert!(matches!(of(Named::Escape), Some(Message::Escape)));
        assert!(of(Named::Tab).is_none());
    }

    fn tab(hands: &mut Hands) {
        hands.press(Named::Tab, Modifiers::empty());
    }

    #[test]
    fn a_person_signs_in_with_only_the_keyboard() {
        let mut hands = hands();
        hands.tell(Message::MenuItem(menu::Item::Connect));

        hands.types("https://press.example.com");
        tab(&mut hands);
        hands.types("ann@example.com");
        tab(&mut hands);
        hands.types("secret");
        hands.press(Named::Tab, Modifiers::SHIFT);
        hands.types("2");

        assert_eq!(
            hands.app.server_dialog.fields(),
            ["https://press.example.com", "ann@example.com2", "secret"]
        );
        assert!(!hands.app.text().contains("ann"));
        hands.press(Named::Enter, Modifiers::empty());
        assert!(hands.app.server_dialog.is_signing_in());
    }

    #[test]
    fn a_different_form_of_the_server_dialog_starts_in_its_first_field() {
        let mut hands = hands();
        hands.tell(Message::MenuItem(menu::Item::Connect));
        tab(&mut hands);
        hands.types("ann@example.com");

        let invite = server_dialog::Message::Mode(Mode::Invite);
        hands.tell(Message::Server(invite));
        tab(&mut hands);
        tab(&mut hands);
        tab(&mut hands);

        hands.types("long password");
        assert_eq!(hands.app.server_dialog.fields()[2], "long password");
    }

    #[test]
    fn the_equation_dialog_takes_the_text_at_once() {
        let mut hands = hands();
        let before = hands.app.text();
        hands.tell(Message::MenuItem(menu::Item::Math));

        hands.types("x^2");

        assert_eq!(hands.app.dialogs.math.as_ref().unwrap().math(), "x^2");
        assert_eq!(hands.app.text(), before);
    }

    #[test]
    fn escape_closes_the_form_of_an_export_profile() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(
            folder.path().join("presswork.toml"),
            "[project]\nname = \"Book\"\n",
        )
        .unwrap();
        std::fs::write(folder.path().join("main.typ"), "= Book").unwrap();
        let mut hands = hands();
        let root = folder.path().to_path_buf();
        hands.tell(Message::FolderPicked(Some(root)));
        hands.tell(Message::Publish(publish_view::Message::Add));
        assert_eq!(hands.app.open_form(), Some(Form::Export));
        assert!(hands.app.form_keys().is_some());

        hands.tell(Message::Escape);

        assert_eq!(hands.app.open_form(), None);
        assert!(hands.app.form_keys().is_none());
    }

    #[test]
    fn escape_closes_each_form() {
        for item in [
            menu::Item::Connect,
            menu::Item::Settings,
            menu::Item::NewProject,
            menu::Item::Math,
            menu::Item::Table,
            menu::Item::Design,
            menu::Item::SupportBundle,
        ] {
            let mut hands = hands();
            hands.tell(Message::MenuItem(item));
            assert!(hands.app.open_form().is_some(), "{item:?}");

            hands.tell(Message::Escape);

            assert_eq!(hands.app.open_form(), None, "{item:?}");
        }
    }
}
