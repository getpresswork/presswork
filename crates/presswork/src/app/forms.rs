use iced::advanced::widget::operate;
use iced::advanced::widget::operation::focusable::unfocus;
use iced::keyboard::{Key, Modifiers, key::Named};
use iced::widget::operation;
use iced::{Element, Subscription, Task, event, keyboard, window};
use presswork_ui::focus::{self, Step};

use super::{App, EDITOR, Message, escape_key};
use crate::table_builder::TableBuilder;
use crate::{
    archive, book_details, cover_dialog, design_dialog, draft_view, errata_dialog, export_form,
    file_panel, files, home_view, image_dialog, lift_dialog, lock_dialog, math_builder, menu,
    new_project, publish_view, rename_dialog, search_everywhere, server_dialog, support_bundle,
    table_builder, unsaved, wiki,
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
    Lift,
    Errata,
    News,
    Archive,
    Removal,
    DraftBooks,
    WikiPlace,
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
            Self::Lift => Message::Lift(lift_dialog::Message::Cancel),
            Self::Errata => Message::Errata(errata_dialog::Message::Close),
            Self::News => Message::Home(home_view::Action::CloseNews),
            Self::Archive => Message::Archive(archive::Message::Close),
            Self::Removal => Message::Archive(archive::Message::Cancel),
            Self::DraftBooks => Message::Draft(draft_view::Message::CloseBooks),
            Self::WikiPlace => Message::Wiki(wiki::Message::CancelMove),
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
            (self.publish.has_form(), Form::Export),
            (self.new_project.is_some(), Form::NewProject),
            (dialogs.math.is_some(), Form::Math),
            (dialogs.details.is_some(), Form::Details),
            (dialogs.image.is_some(), Form::Image),
            (dialogs.cover.is_some(), Form::Cover),
            (dialogs.rename.is_some(), Form::Rename),
            (dialogs.lock.is_some(), Form::Lock),
            (dialogs.lift.is_some(), Form::Lift),
            (dialogs.errata.is_some(), Form::Errata),
            (self.home.news.is_some(), Form::News),
            (self.beside.archiving.archive.is_some(), Form::Archive),
            (self.beside.archiving.question.is_some(), Form::Removal),
            (self.beside.drafting.books.is_some(), Form::DraftBooks),
            (self.wiki.asks_place(), Form::WikiPlace),
        ]
        .into_iter()
        .rfind(|(open, _)| *open)
        .map(|(_, form)| form)
    }

    fn form_view(&self) -> Option<Element<'_, Message>> {
        let localizer = &self.localizer;
        let dialogs = &self.dialogs;
        match self.open_form()? {
            Form::Server(..) => Some(self.server_dialog.view(localizer).map(Message::Server)),
            Form::Settings => Some(self.settings.view(
                localizer,
                &self.appearance,
                self.toolchains.installed_dictionaries(),
            )),
            Form::Support => {
                let support = self.support.as_ref()?;
                Some(support.view(localizer).map(Message::Support))
            }
            Form::Table => Some(dialogs.table.as_ref()?.view(localizer).map(Message::Table)),
            Form::Design => Some(
                dialogs
                    .design
                    .as_ref()?
                    .view(localizer)
                    .map(Message::Design),
            ),
            Form::Export => Some(self.publish.dialog(localizer)?.map(Message::Publish)),
            Form::NewProject => {
                let project = self.new_project.as_ref()?;
                Some(project.view(localizer).map(Message::NewProject))
            }
            Form::Math => Some(dialogs.math.as_ref()?.view(localizer).map(Message::Math)),
            Form::Details => {
                let details = dialogs.details.as_ref()?;
                Some(details.view(localizer).map(Message::Details))
            }
            Form::Image => Some(dialogs.image.as_ref()?.view(localizer).map(Message::Image)),
            Form::Cover => Some(dialogs.cover.as_ref()?.view(localizer).map(Message::Cover)),
            Form::Rename => Some(
                dialogs
                    .rename
                    .as_ref()?
                    .view(localizer)
                    .map(Message::Rename),
            ),
            Form::Lock => self.lock_view(),
            Form::Lift => Some(dialogs.lift.as_ref()?.view(localizer).map(Message::Lift)),
            Form::Errata => Some(
                dialogs
                    .errata
                    .as_ref()?
                    .view(localizer)
                    .map(Message::Errata),
            ),
            Form::News => self.news_view(),
            Form::Archive => self.archive_view(),
            Form::Removal => self.removal_view(),
            Form::DraftBooks => self.draft_books_view(),
            Form::WikiPlace => Some(self.wiki.place_view(localizer)?.map(Message::Wiki)),
        }
    }

    fn search_view(&self) -> Option<Element<'_, Message>> {
        let search = self.search.as_ref()?;
        let entries = self.search_entries();
        Some(search.view(&entries, &self.localizer).map(Message::Search))
    }

    fn asks_about_changes(&self) -> bool {
        self.project.is_some() && self.pending.is_some()
    }

    fn question(&self) -> Option<Element<'_, Message>> {
        if let Some(path) = self.file_panel.deleting() {
            let shared = self.server_project.is_some();
            let question = file_panel::delete_view(&self.localizer, path, shared);
            return Some(question.map(Message::Files));
        }
        self.asks_about_changes().then(|| {
            let changed = self.changed_files();
            let files: Vec<String> = changed
                .iter()
                .map(|path| files::display_path(path))
                .collect();
            unsaved::view(&self.localizer, &files.join(", "))
        })
    }

    /// The dialog on the screen. There is never more than one: a question or the
    /// search hides an open form, and the form comes back after it.
    pub(super) fn dialog(&self) -> Option<Element<'_, Message>> {
        self.question()
            .or_else(|| self.search_view())
            .or_else(|| self.form_view())
    }

    pub(super) fn has_dialog(&self) -> bool {
        self.has_question() || self.search.is_some() || self.open_form().is_some()
    }

    /// Returns `true` if a shortcut can work while a dialog is open. Each other shortcut
    /// would change something behind the dialog.
    pub(super) fn works_in_a_dialog(&self, letter: Option<char>, modifiers: Modifiers) -> bool {
        let Some(letter) = letter.filter(|_| modifiers.command()) else {
            return false;
        };
        match letter {
            '=' | '+' | '-' | '0' | 'q' => true,
            _ if self.has_question() => false,
            'e' | 'g' | 'k' => self.search.is_some(),
            ',' => self.search.is_none() && self.open_form() == Some(Form::Settings),
            _ => false,
        }
    }

    pub(super) fn covers_text(&self) -> bool {
        self.menu.is_some() || self.has_dialog()
    }

    /// A dialog, the search, or the menu took the keyboard from the text.
    pub(super) fn focus_text_again(&self, covered: bool) -> Task<Message> {
        if covered && !self.covers_text() && self.shows_write() {
            operation::focus(EDITOR)
        } else {
            Task::none()
        }
    }

    fn has_question(&self) -> bool {
        self.file_panel.deleting().is_some() || self.asks_about_changes()
    }

    pub(super) fn cancel_dialog(&self) -> Option<Message> {
        if self.file_panel.deleting().is_some() {
            return Some(Message::Files(file_panel::Message::Cancel));
        }
        if self.asks_about_changes() {
            return Some(Message::Unsaved(unsaved::Answer::Cancel));
        }
        if self.search.is_some() {
            return Some(Message::Search(search_everywhere::Message::Close));
        }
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

    /// The open form, and if a question hides it.
    pub(super) fn shown_form(&self) -> (bool, Option<Form>) {
        (self.has_question(), self.open_form())
    }

    pub(super) fn focus_new_form(&self, before: (bool, Option<Form>)) -> Task<Message> {
        let shown = self.shown_form();
        if shown == before {
            return Task::none();
        }
        let (has_question, form) = shown;
        match form {
            // A question has no text field. This takes the focus from the page.
            _ if has_question => operate(focus::step(Step::First)),
            Some(Form::Server(_, true)) => operation::focus(server_dialog::CODE_INPUT),
            Some(Form::Server(..)) => operate(unfocus()).chain(operate(focus::step(Step::First))),
            Some(_) => operate(focus::step(Step::First)),
            None => Task::none(),
        }
    }

    pub(super) fn tab_key(&self, key: &Key, modifiers: Modifiers) -> Option<Task<Message>> {
        // On macOS, Control is not the command key, but it also changes the tab.
        let changes_tab = modifiers.command() || modifiers.control();
        if *key != Key::Named(Named::Tab) || changes_tab || modifiers.alt() {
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

/// Scrolls the form to its first wrong value, after a Save that did nothing.
pub(super) fn show_problem() -> Task<Message> {
    operate(focus::step(Step::Problem))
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
    use crate::settings_dialog;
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
        // Tab selects the text of the field, so the new text replaces it.
        hands.press(Named::Tab, Modifiers::SHIFT);
        hands.types("ben@example.com");

        assert_eq!(
            hands.app.server_dialog.fields(),
            ["https://press.example.com", "ben@example.com", "secret"]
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
    fn a_notice_that_comes_and_goes_leaves_the_focus_in_the_open_dialog() {
        let mut hands = hands();
        hands.tell(Message::MenuItem(menu::Item::Math));

        hands.types("x");
        hands.app.notice = Some("The file did not open.".to_owned());
        hands.types("^");
        hands.app.notice = None;
        hands.types("2");

        assert_eq!(hands.app.dialogs.math.as_ref().unwrap().math(), "x^2");
    }

    fn book() -> (Hands, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        for (file, text) in [
            ("presswork.toml", "[project]\nname = \"Book\"\n"),
            ("main.typ", "= Book"),
            ("notes.typ", "Notes"),
        ] {
            std::fs::write(folder.path().join(file), text).unwrap();
        }
        let mut hands = hands();
        let root = folder.path().to_path_buf();
        hands.tell(Message::FolderPicked(Some(root)));
        (hands, folder)
    }

    fn enter(hands: &mut Hands) {
        hands.press(Named::Enter, Modifiers::empty());
    }

    #[test]
    fn a_person_answers_a_question_with_only_the_keyboard() {
        let (mut hands, folder) = book();
        let notes = folder.path().join("notes.typ");
        let delete = Message::Files(file_panel::Message::Delete("notes.typ".into()));

        hands.tell(delete.clone());
        tab(&mut hands);
        enter(&mut hands);
        assert!(!hands.app.has_dialog());
        assert!(notes.exists());

        hands.tell(delete);
        tab(&mut hands);
        tab(&mut hands);
        enter(&mut hands);
        assert!(!hands.app.has_dialog());
        assert!(!notes.exists());
    }

    #[test]
    fn enter_deletes_nothing_before_a_person_goes_to_the_button() {
        let (mut hands, folder) = book();
        let delete = file_panel::Message::Delete("notes.typ".into());

        hands.tell(Message::Files(delete));
        enter(&mut hands);

        assert!(hands.app.has_dialog());
        assert!(folder.path().join("notes.typ").exists());
    }

    #[test]
    fn the_space_key_changes_a_check_box_in_the_settings() {
        let mut hands = hands();
        let before = hands.app.appearance.vim();
        hands.tell(Message::MenuItem(menu::Item::Settings));
        let editor = settings_dialog::Message::Section(settings_dialog::Section::Editor);
        hands.tell(Message::Settings(editor));

        // The buttons of the three sections and the check box above come first.
        for _ in 0..5 {
            tab(&mut hands);
        }
        hands.press(Named::Space, Modifiers::empty());

        assert_eq!(hands.app.appearance.vim(), !before);
    }

    #[test]
    fn save_goes_to_the_wrong_field_in_each_form() {
        let set = |field, words: &str| export_form::Message::Set(field, words.to_owned());
        let export = |message| Message::Publish(publish_view::Message::Form(message));
        let isbn = |words: &str| {
            let field = book_details::Field::Isbn;
            Message::Details(book_details::Message::Set(field, words.to_owned()))
        };
        let indent = |words: &str| {
            let field = presswork_typst::DesignField::ItemIndent;
            Message::Design(design_dialog::Message::Set(field, words.to_owned()))
        };
        let text = |message| Message::Cover(message);
        let forms: [(Message, Message, Message); 4] = [
            (
                Message::Publish(publish_view::Message::Add),
                export(set(export_form::Field::Bleed, "wide")),
                export(export_form::Message::Save),
            ),
            (
                Message::Publish(publish_view::Message::Details),
                isbn("12"),
                Message::Details(book_details::Message::Save),
            ),
            (
                Message::MenuItem(menu::Item::Design),
                indent("wide"),
                Message::Design(design_dialog::Message::Save),
            ),
            (
                Message::Publish(publish_view::Message::Cover),
                text(cover_dialog::Message::Set(
                    presswork_typst::CoverField::Price,
                    "12".to_owned(),
                )),
                text(cover_dialog::Message::Save),
            ),
        ];
        for (open, wrong, save) in forms {
            let (mut hands, _folder) = book();
            hands.tell(open);
            let form = hands.app.open_form().unwrap();
            hands.tell(wrong);

            hands.tell(save);

            assert_eq!(hands.app.open_form(), Some(form));
            assert!(hands.visible_part(focus::PROBLEM) > 0.99, "{form:?}");
        }
    }

    #[test]
    fn escape_closes_the_form_of_an_export_profile() {
        let (mut hands, _folder) = book();
        hands.tell(Message::Publish(publish_view::Message::Add));
        assert_eq!(hands.app.open_form(), Some(Form::Export));
        assert!(hands.app.form_keys().is_some());

        hands.tell(Message::Escape);

        assert_eq!(hands.app.open_form(), None);
        assert!(hands.app.form_keys().is_none());
    }

    #[test]
    fn a_shortcut_opens_no_second_dialog() {
        let mut hands = hands();
        hands.tell(Message::MenuItem(menu::Item::NewProject));

        for letter in ["k", "e", "g", ","] {
            hands.press_letter(letter, Modifiers::COMMAND);
        }
        hands.press(Named::F1, Modifiers::empty());
        hands.tell(Message::DoubleShift);

        assert!(hands.app.search.is_none());
        assert_eq!(hands.app.open_form(), Some(Form::NewProject));
    }

    #[test]
    fn control_comma_closes_the_open_settings() {
        let mut hands = hands();
        hands.tell(Message::MenuItem(menu::Item::Settings));

        hands.press_letter(",", Modifiers::COMMAND);

        assert!(!hands.app.has_dialog());
    }

    #[test]
    fn the_size_of_the_interface_changes_over_a_dialog() {
        let mut hands = hands();
        let before = hands.app.appearance.scale().percent();
        hands.tell(Message::MenuItem(menu::Item::Settings));

        hands.press_letter("=", Modifiers::COMMAND);

        assert!(hands.app.appearance.scale().percent() > before);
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
