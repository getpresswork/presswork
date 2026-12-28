use std::fmt;
use std::path::{Path, PathBuf};

use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill};
use presswork_project::Template;
use presswork_ui::control::WithKeys as _;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::dialog_button;
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap};
use uuid::Uuid;

use crate::files::folder_text;
use crate::i18n::{FluentArgs, Localizer};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 14] = [
    "new-project-heading",
    "new-project-hint",
    "new-project-hint-here",
    "new-project-hint-server",
    "new-project-cancel",
    "new-project-folder",
    "new-project-make",
    "new-project-busy",
    "new-project-name",
    "new-project-place",
    "new-project-computer",
    "share-heading",
    "share-hint",
    "share-put",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Place {
    pub(crate) organization: Option<Uuid>,
    label: String,
}

impl fmt::Display for Place {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.label)
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Choose(Template),
    Place(Place),
    Name(String),
    SelectFolder,
    Make,
    Cancel,
    Enter,
    Previous,
    Next,
}

#[derive(Debug, Default)]
pub(crate) struct NewProject {
    pub(crate) template: Template,
    source: Option<PathBuf>,
    /// The folder for the files, if a person selected it before the form.
    folder: Option<PathBuf>,
    name: String,
    organizations: Vec<(Uuid, String)>,
    organization: Option<Uuid>,
    busy: bool,
    problem: Option<String>,
}

impl NewProject {
    pub(crate) fn new(organizations: Vec<(Uuid, String)>) -> Self {
        Self {
            organizations,
            ..Self::default()
        }
    }

    pub(crate) fn in_folder(folder: PathBuf) -> Self {
        Self {
            folder: Some(folder),
            ..Self::default()
        }
    }

    pub(crate) fn folder(&self) -> Option<&Path> {
        self.folder.as_deref()
    }

    pub(crate) fn share(source: PathBuf, name: String, organizations: Vec<(Uuid, String)>) -> Self {
        Self {
            source: Some(source),
            name,
            organization: organizations.first().map(|(id, _)| *id),
            organizations,
            ..Self::default()
        }
    }

    pub(crate) fn source(&self) -> Option<&Path> {
        self.source.as_deref()
    }

    pub(crate) fn name(&self) -> &str {
        self.name.trim()
    }

    pub(crate) fn organization(&self) -> Option<(Uuid, String)> {
        let chosen = self.organization?;
        self.organizations
            .iter()
            .find(|(id, _)| *id == chosen)
            .cloned()
    }

    pub(crate) fn is_ready(&self) -> bool {
        !self.busy && self.organization().is_some() && !self.name().is_empty()
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.busy
    }

    pub(crate) fn start(&mut self) {
        self.busy = true;
        self.problem = None;
    }

    pub(crate) fn refuse(&mut self, problem: String) {
        self.busy = false;
        self.problem = Some(problem);
    }

    pub(crate) fn update(&mut self, message: &Message) {
        match message {
            Message::Choose(template) => self.template = *template,
            Message::Place(place) => self.organization = place.organization,
            Message::Name(name) => self.name.clone_from(name),
            Message::Previous => self.step(Template::ALL.len() - 1),
            Message::Next => self.step(1),
            Message::SelectFolder | Message::Make | Message::Cancel | Message::Enter => {}
        }
    }

    fn step(&mut self, by: usize) {
        if self.source.is_some() {
            return;
        }
        let place = Template::ALL
            .iter()
            .position(|template| *template == self.template)
            .unwrap_or(0);
        self.template = Template::ALL[(place + by) % Template::ALL.len()];
    }

    pub(crate) fn main_action(&self) -> Option<Message> {
        if self.folder.is_some() {
            return Some(Message::Make);
        }
        if self.organization.is_none() {
            return Some(Message::SelectFolder);
        }
        self.is_ready().then_some(Message::Make)
    }

    pub(crate) fn places(&self, localizer: &Localizer) -> Vec<Place> {
        let computer = self.source.is_none().then(|| Place {
            organization: None,
            label: localizer.text("new-project-computer"),
        });
        let organizations = self.organizations.iter().map(|(id, name)| Place {
            organization: Some(*id),
            label: name.clone(),
        });
        computer.into_iter().chain(organizations).collect()
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let shares = self.source.is_some();
        let on_server = self.organization.is_some();
        let heading = if shares {
            "share-heading"
        } else {
            "new-project-heading"
        };
        let hint = if let Some(folder) = &self.folder {
            let mut args = FluentArgs::new();
            args.set("folder", folder_text(folder));
            note(localizer.format("new-project-hint-here", &args))
        } else if shares {
            label(localizer, "share-hint")
        } else if on_server {
            label(localizer, "new-project-hint-server")
        } else {
            label(localizer, "new-project-hint")
        };
        let templates = (!shares).then(|| self.templates_view(localizer));
        let places = self.places(localizer);
        let place = (places.len() > 1).then(|| {
            let current = places
                .iter()
                .find(|place| place.organization == self.organization)
                .cloned();
            column![
                label(localizer, "new-project-place"),
                pick_list(places, current, Message::Place)
                    .width(Fill)
                    .padding([gap::XS + gap::XXS, gap::S])
                    .style(style::choice)
                    .menu_style(style::choices)
                    .with_keys(),
            ]
            .spacing(gap::XS)
        });
        let name = on_server.then(|| {
            column![
                label(localizer, "new-project-name"),
                text_input("", &self.name)
                    .on_input(Message::Name)
                    .on_submit(Message::Make)
                    .padding([gap::XS + gap::XXS, gap::S])
                    .style(style::field),
            ]
            .spacing(gap::XS)
        });
        let problem = self.problem.as_ref().map(|problem| {
            text(problem)
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger))
        });
        let card = container(
            column![
                text(localizer.text(heading))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::LARGE)
                    .line_height(line_height::LARGE)
            ]
            .push(templates)
            .push(place)
            .push(name)
            .push(hint)
            .push(problem)
            .push(self.buttons_view(localizer))
            .spacing(gap::M),
        )
        .padding(gap::L)
        .width(size::DIALOG)
        .style(style::popup);
        presswork_ui::widget::dialog(card)
    }

    fn templates_view<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut templates = column![].spacing(gap::XXS);
        for template in Template::ALL {
            let (name, description) = text_ids(template);
            let label = column![
                text(localizer.text(name)).font(font::UI_SEMIBOLD),
                text(localizer.text(description))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .spacing(gap::XXS);
            templates = templates.push(
                button(label)
                    .width(Fill)
                    .padding([gap::S, gap::M])
                    .style(style::list_item(template == self.template))
                    .on_press(Message::Choose(template))
                    .with_keys(),
            );
        }
        templates.into()
    }

    fn buttons_view<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let id = if self.folder.is_some() {
            "new-project-make"
        } else if self.organization.is_none() {
            "new-project-folder"
        } else if self.busy {
            "new-project-busy"
        } else if self.source.is_some() {
            "share-put"
        } else {
            "new-project-make"
        };
        let make = dialog_button(localizer.text(id), style::primary)
            .on_press_maybe(self.main_action())
            .with_keys();
        row![
            space::horizontal(),
            dialog_button(localizer.text("new-project-cancel"), style::secondary)
                .on_press_maybe((!self.busy).then_some(Message::Cancel))
                .with_keys(),
            make,
        ]
        .spacing(gap::S)
        .into()
    }
}

fn label<'a>(localizer: &Localizer, id: &str) -> Element<'a, Message> {
    note(localizer.text(id))
}

fn note<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn text_ids(template: Template) -> (&'static str, &'static str) {
    match template {
        Template::Empty => ("template-empty", "template-empty-description"),
        Template::Book => ("template-book", "template-book-description"),
        Template::Article => ("template-article", "template-article-description"),
        Template::Report => ("template-report", "template-report-description"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced_test::simulator;
    use presswork_project::Project;
    use presswork_typst::{Fonts, World, compile, today};

    use super::*;

    const PRESS: Uuid = Uuid::from_u128(1);
    const NIGHT: Uuid = Uuid::from_u128(2);

    fn press() -> Vec<(Uuid, String)> {
        vec![(PRESS, "Field Press".to_owned())]
    }

    fn on_server(dialog: &mut NewProject, organization: Uuid) {
        let place = dialog
            .places(&Localizer::english())
            .into_iter()
            .find(|place| place.organization == Some(organization))
            .unwrap();
        dialog.update(&Message::Place(place));
    }

    fn clicks(dialog: &NewProject, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn shows(dialog: &NewProject, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_template_makes_a_project_that_compiles_without_a_problem() {
        let fonts = Arc::new(Fonts::embedded());
        for template in Template::ALL {
            let parent = tempfile::tempdir().unwrap();
            let root = parent.path().join("Field #Notes");
            std::fs::create_dir(&root).unwrap();
            let project = Project::create(&root, template).unwrap();
            let world = World::open(Arc::clone(&fonts), today(), root, &project.manifest().main);

            let compiled = compile(&world);

            assert!(compiled.document.is_some(), "{template:?}");
            assert!(
                compiled.diagnostics.is_empty(),
                "{template:?}: {:?}",
                compiled.diagnostics
            );
        }
    }

    #[test]
    fn a_click_on_a_template_selects_it() {
        let dialog = NewProject::default();

        assert!(matches!(
            clicks(&dialog, "Book").as_slice(),
            [Message::Choose(Template::Book)]
        ));
    }

    #[test]
    fn without_an_organization_the_dialog_asks_only_for_a_folder() {
        let dialog = NewProject::new(Vec::new());

        assert!(!shows(&dialog, "Place"));
        assert!(!shows(&dialog, "Name"));
        assert!(matches!(
            clicks(&dialog, "Select a folder…").as_slice(),
            [Message::SelectFolder]
        ));
        assert!(!dialog.is_ready());
    }

    #[test]
    fn a_project_on_the_server_needs_a_name() {
        let mut dialog = NewProject::new(press());
        assert!(shows(&dialog, "Place"));

        on_server(&mut dialog, PRESS);

        assert!(clicks(&dialog, "Make project").is_empty());
        dialog.update(&Message::Name(" Atlas ".to_owned()));
        assert!(matches!(
            clicks(&dialog, "Make project").as_slice(),
            [Message::Make]
        ));
        assert_eq!(dialog.name(), "Atlas");
        assert_eq!(
            dialog.organization(),
            Some((PRESS, "Field Press".to_owned()))
        );
    }

    #[test]
    fn a_local_project_goes_to_the_server_with_its_name() {
        let mut dialog = NewProject::share(
            PathBuf::from("books/notes"),
            "Field Notes".to_owned(),
            press(),
        );

        assert!(shows(&dialog, "Put the project on the server"));
        assert!(!shows(&dialog, "Book"));
        assert!(!shows(&dialog, "Place"));
        assert!(matches!(
            clicks(&dialog, "Put on the server").as_slice(),
            [Message::Make]
        ));
        assert_eq!(dialog.source(), Some(Path::new("books/notes")));

        dialog.start();
        assert!(!dialog.is_ready());
        assert!(clicks(&dialog, "Wait…").is_empty());
        assert!(clicks(&dialog, "Cancel").is_empty());
        dialog.refuse("The server answered with the status 502.".to_owned());
        assert!(shows(&dialog, "The server answered with the status 502."));
        assert!(dialog.is_ready());
    }

    #[test]
    fn a_local_project_can_go_to_each_organization() {
        let mut organizations = press();
        organizations.push((NIGHT, "Night Press".to_owned()));
        let mut dialog = NewProject::share(
            PathBuf::from("books/notes"),
            "Field Notes".to_owned(),
            organizations,
        );
        assert!(shows(&dialog, "Place"));

        on_server(&mut dialog, NIGHT);

        assert_eq!(
            dialog.organization(),
            Some((NIGHT, "Night Press".to_owned()))
        );
    }

    #[test]
    fn each_text_of_the_dialog_has_words() {
        let localizer = Localizer::english();
        let templates = Template::ALL
            .into_iter()
            .map(text_ids)
            .flat_map(|(name, description)| [name, description]);
        for id in TEXT_IDS.into_iter().chain(templates) {
            assert_ne!(localizer.text(id), id);
        }
    }
}
