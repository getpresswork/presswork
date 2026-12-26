use std::path::Path;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, text};
use iced::{Element, Fill, Task};
use presswork_typst::{COVER_FILE, Severity, SourceRange};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::{font, font_size, size, space as gap};

use super::{App, Message, Positions};
use crate::i18n::FluentArgs;
use crate::library_view::{self, Part};
use crate::problems::profile_text;
use crate::workspace::Workspace;

const MOST_SHOWN: usize = 10;

#[cfg(test)]
const TEXT_IDS: [&str; 11] = [
    "readiness-more",
    "readiness-tickets",
    "readiness-title",
    "readiness-none",
    "readiness-errors",
    "readiness-print",
    "readiness-layout",
    "readiness-words",
    "readiness-quotations",
    "readiness-isbn",
    "readiness-cover",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Errors,
    Print,
    Layout,
    Words,
    Quotations,
    Tickets,
    Isbn,
    Cover,
}

impl Check {
    fn text_id(self) -> &'static str {
        match self {
            Self::Errors => "readiness-errors",
            Self::Print => "readiness-print",
            Self::Layout => "readiness-layout",
            Self::Words => "readiness-words",
            Self::Quotations => "readiness-quotations",
            Self::Tickets => "readiness-tickets",
            Self::Isbn => "readiness-isbn",
            Self::Cover => "readiness-cover",
        }
    }

    fn look(self) -> (Icon, Tone) {
        match self {
            Self::Errors => (Icon::CircleX, Tone::Danger),
            Self::Isbn | Self::Cover => (Icon::Info, Tone::Neutral),
            Self::Print | Self::Layout | Self::Words | Self::Quotations | Self::Tickets => {
                (Icon::TriangleAlert, Tone::Warning)
            }
        }
    }
}

impl App {
    fn error_sources(&self) -> Vec<Option<SourceRange>> {
        self.compiled.as_ref().map_or_else(Vec::new, |output| {
            output
                .diagnostics
                .iter()
                .filter(|diagnostic| diagnostic.severity == Severity::Error)
                .map(|diagnostic| diagnostic.source.clone())
                .collect()
        })
    }

    pub(super) fn open_checks(&self) -> Vec<(Check, usize)> {
        let quotations = self
            .library
            .as_ref()
            .map_or(0, |library| library.quotes().count());
        let mut checks = vec![
            (Check::Errors, self.error_sources().len()),
            (Check::Print, self.publish.found().len()),
            (Check::Layout, self.quality.len()),
            (Check::Words, self.proofreader.sources().count()),
            (Check::Quotations, quotations),
            (Check::Tickets, self.project_tickets().len()),
        ];
        if let Some(project) = &self.project {
            let manifest = project.manifest();
            let publication = &manifest.publication;
            let has_isbn = !publication.isbn.is_empty() || !publication.ebook_isbn.is_empty();
            let has_cover = manifest.exports.iter().any(|profile| {
                profile
                    .main
                    .as_deref()
                    .and_then(Path::file_name)
                    .is_some_and(|name| name == COVER_FILE)
            });
            checks.push((Check::Isbn, usize::from(has_cover && !has_isbn)));
            checks.push((Check::Cover, usize::from(has_isbn && !has_cover)));
        }
        checks.retain(|(_, count)| *count > 0);
        checks
    }

    pub(super) fn show_check(&mut self, check: Check) -> Task<Message> {
        let source = match check {
            Check::Errors => self.error_sources().into_iter().flatten().next(),
            Check::Print => self
                .publish
                .found()
                .iter()
                .find_map(|(_, problem)| problem.source.clone()),
            Check::Words => self.proofreader.sources().next().cloned(),
            Check::Layout => return self.select_workspace(Workspace::Typeset),
            Check::Quotations => {
                let shown = self.select_workspace(Workspace::Research);
                let list = Message::Library(library_view::Message::Show(Part::Quotations));
                return Task::batch([shown, self.update(list)]);
            }
            Check::Tickets => return self.open_first_ticket(),
            Check::Isbn => return self.open_details(),
            Check::Cover => return self.open_cover(),
        };
        if source.is_none() {
            return self.select_workspace(Workspace::Write);
        }
        self.show_source(source, Positions::Preview)
    }

    pub(super) fn show_found(&mut self, index: usize) -> Task<Message> {
        let source = self
            .publish
            .found()
            .get(index)
            .and_then(|(_, problem)| problem.source.clone());
        self.show_source(source, Positions::Preview)
    }

    fn found_list(&self) -> Element<'_, Message> {
        let found = self.publish.found();
        let words = |text: String, tone| {
            iced::widget::text(text)
                .size(font_size::SMALL)
                .style(style::tone(tone))
        };
        let shown = found.iter().take(MOST_SHOWN).enumerate();
        let mut list = column(shown.map(|(index, (profile, problem))| {
            let text = words(
                profile_text(profile, problem, &self.localizer),
                Tone::Warning,
            );
            button(text)
                .width(Fill)
                .padding([gap::XXS, gap::S])
                .style(style::list_item(false))
                .on_press_maybe(
                    problem
                        .source
                        .is_some()
                        .then_some(Message::ShowFound(index)),
                )
                .into()
        }));
        if let Some(more) = found.len().checked_sub(MOST_SHOWN).filter(|more| *more > 0) {
            let mut args = FluentArgs::new();
            args.set("count", more);
            let more = words(
                self.localizer.format("readiness-more", &args),
                Tone::Neutral,
            );
            list = list.push(container(more).padding([gap::XXS, gap::S]));
        }
        container(list)
            .padding(iced::padding::left(size::ICON + gap::S))
            .into()
    }

    pub(super) fn readiness_area(&self) -> Option<Element<'_, Message>> {
        self.compiled.as_ref()?;
        let checks = self.open_checks();
        let title = text(self.localizer.text("readiness-title"))
            .font(font::UI_SEMIBOLD)
            .size(font_size::TITLE);
        let mut lines = column![title].spacing(gap::S);
        if checks.is_empty() {
            lines = lines.push(
                row![
                    icon(Icon::CircleCheck).style(style::tone(Tone::Success)),
                    text(self.localizer.text("readiness-none")),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            );
        }
        let rows = checks.into_iter().map(|(check, count)| {
            let (symbol, tone) = check.look();
            let mut args = FluentArgs::new();
            args.set("count", count);
            let line = button(
                row![
                    icon(symbol).style(style::tone(tone)),
                    text(self.localizer.format(check.text_id(), &args)).width(Fill),
                    icon(Icon::ChevronRight)
                        .size(size::ICON_SMALL)
                        .style(style::muted),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            )
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(false))
            .on_press(Message::ShowCheck(check));
            let found = (check == Check::Print).then(|| self.found_list());
            column![line].push(found).into()
        });
        Some(lines.push(column(rows).spacing(gap::XXS)).into())
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::simulator;

    use super::super::send;
    use super::*;
    use crate::i18n::Localizer;

    fn opened(manifest: &str, text: &str) -> (App, tempfile::TempDir) {
        let folder = tempfile::tempdir().unwrap();
        fs::write(
            folder.path().join("presswork.toml"),
            format!("[project]\nname = \"The Book\"\n{manifest}"),
        )
        .unwrap();
        fs::write(folder.path().join("main.typ"), text).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_path_buf())),
        );
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Publish));
        (app, folder)
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.readiness_area().unwrap()).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_checks_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_document_without_problems_is_ready() {
        let (app, _folder) = opened("", "Text.");

        assert_eq!(app.open_checks(), []);
        assert!(shows(&app, "The checks found no problems."));
    }

    #[test]
    fn the_problems_for_the_printer_lead_to_their_source() {
        let (mut app, _folder) = opened(
            "\n[[export]]\nname = \"print\"\ncolors = \"cmyk\"\n",
            "Text.\n\n#text(fill: rgb(\"#ff0000\"))[Red]",
        );

        assert_eq!(app.open_checks(), [(Check::Print, 1)]);
        assert!(shows(&app, "1 problem for the export profiles"));
        send(&mut app, Message::ShowCheck(Check::Print));

        assert_eq!(app.workspace, Workspace::Write);
        assert!(app.cursor().offset() > 5);
    }

    #[test]
    fn each_problem_for_the_export_profiles_shows_before_the_export() {
        let red = "#text(fill: rgb(\"#ff0000\"))[Red]\n\n";
        let (mut app, _folder) = opened(
            "\n[[export]]\nname = \"print\"\ncolors = \"cmyk\"\n",
            &format!("= One\n\n=== Three\n\n{red}"),
        );

        assert_eq!(app.open_checks(), [(Check::Print, 2)]);
        let heading = "Page 1: A heading of level 3 comes after a heading of level 1. \
                       Screen readers use the levels to move through the document.";
        assert!(shows(&app, heading));
        let mut ui = simulator(app.readiness_area().unwrap());
        ui.click(heading).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }

        assert_eq!(app.workspace, Workspace::Write);
        let start = app.editor.document().selection().primary().start().offset();
        assert!((7..17).contains(&start), "{start}");
    }

    #[test]
    fn a_long_list_of_problems_tells_how_many_it_does_not_show() {
        let paragraphs: Vec<String> = (10..22)
            .map(|shade| format!("#text(fill: rgb(\"#ff00{shade}\"))[Red]"))
            .collect();
        let text = paragraphs.join("\n\n");
        let (app, _folder) = opened("\n[[export]]\nname = \"print\"\ncolors = \"cmyk\"\n", &text);

        assert_eq!(app.open_checks(), [(Check::Print, 12)]);
        assert!(shows(&app, "2 more problems"));
    }

    #[test]
    fn an_error_comes_first() {
        let (mut app, _folder) = opened("", "Text.\n#unknown");

        assert_eq!(app.open_checks().first(), Some(&(Check::Errors, 1)));
        send(&mut app, Message::ShowCheck(Check::Errors));

        assert_eq!(app.workspace, Workspace::Write);
        let selected = app.editor.document().selection().primary();
        assert_eq!(selected.start().offset(), 7);
    }

    #[test]
    fn a_book_with_an_isbn_needs_a_cover() {
        let isbn = "\n[publication]\nisbn = \"978-0-306-40615-7\"\n";
        let (mut app, _folder) = opened(isbn, "Text.");
        assert_eq!(app.open_checks(), [(Check::Cover, 1)]);

        send(&mut app, Message::ShowCheck(Check::Cover));
        assert!(app.dialogs.cover.is_some());
        send(&mut app, Message::Cover(crate::cover_dialog::Message::Save));

        assert_eq!(app.open_checks(), []);
    }

    #[test]
    fn a_cover_without_an_isbn_leads_to_the_details() {
        let cover = "\n[[export]]\nname = \"cover\"\nmain = \"cover.typ\"\n";
        let (mut app, _folder) = opened(cover, "Text.");
        assert_eq!(app.open_checks(), [(Check::Isbn, 1)]);

        send(&mut app, Message::ShowCheck(Check::Isbn));

        assert!(app.dialogs.details.is_some());
        send(&mut app, Message::ShowCheck(Check::Layout));
        assert_eq!(app.workspace, Workspace::Typeset);
        send(&mut app, Message::ShowCheck(Check::Words));
        assert_eq!(app.workspace, Workspace::Write);
        send(&mut app, Message::ShowCheck(Check::Quotations));
        assert_eq!(app.workspace, Workspace::Research);
    }
}
