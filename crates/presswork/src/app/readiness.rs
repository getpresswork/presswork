use std::path::Path;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill, Task};
use presswork_typst::{COVER_FILE, Severity, SourceProblem, SourceRange};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::page::{Section, rows};
use presswork_ui::status::mark;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{small_button, text};
use presswork_ui::{font_size, size, space as gap};

use super::{App, Message, Positions};
use crate::files::display_path;
use crate::i18n::FluentArgs;
#[cfg(test)]
use crate::i18n::Localizer;
use crate::library_view::{self, Part};
use crate::problem_groups::Group;
use crate::problems::profile_text;
use crate::proofreading::source_sentence;
use crate::publish_view;
use crate::right_click;
use crate::workspace::Workspace;

const MOST_SHOWN: usize = 10;
const MOST_PAGES: usize = 400;

#[cfg(test)]
const TEXT_IDS: [&str; 17] = [
    "readiness-tests",
    "readiness-all-pages",
    "readiness-more",
    "readiness-fewer",
    "readiness-pages",
    "readiness-tickets",
    "readiness-title",
    "readiness-none",
    "readiness-errors",
    "readiness-print",
    "readiness-layout",
    "readiness-words",
    "readiness-source",
    "readiness-quotations",
    "readiness-isbn",
    "readiness-cover",
    "readiness-python-cover",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Errors,
    Print,
    Layout,
    Words,
    Source,
    Tests,
    Quotations,
    Tickets,
    Isbn,
    Cover,
    PythonCover,
}

impl Check {
    fn text_id(self) -> &'static str {
        match self {
            Self::Errors => "readiness-errors",
            Self::Print => "readiness-print",
            Self::Layout => "readiness-layout",
            Self::Words => "readiness-words",
            Self::Source => "readiness-source",
            Self::Tests => "readiness-tests",
            Self::Quotations => "readiness-quotations",
            Self::Tickets => "readiness-tickets",
            Self::Isbn => "readiness-isbn",
            Self::Cover => "readiness-cover",
            Self::PythonCover => "readiness-python-cover",
        }
    }

    fn look(self) -> (Icon, Tone) {
        match self {
            Self::Errors => (Icon::CircleX, Tone::Danger),
            Self::Isbn | Self::Cover => (Icon::Info, Tone::Neutral),
            Self::Print
            | Self::Layout
            | Self::Words
            | Self::Source
            | Self::Tests
            | Self::Quotations
            | Self::PythonCover
            | Self::Tickets => (Icon::TriangleAlert, Tone::Warning),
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
            (Check::Source, self.proofreader.source_problems().len()),
            (Check::Tests, self.beside.tests.failed()),
            (Check::Quotations, quotations),
            (Check::Tickets, self.project_tickets().len()),
            (Check::PythonCover, self.beside.cover.open_count().min(1)),
        ];
        if let Some(project) = &self.project {
            let manifest = project.manifest();
            let publication = &manifest.publication;
            let has_isbn = !publication.isbn.is_empty() || !publication.ebook_isbn.is_empty();
            let has_script = self.beside.cover.has_cover();
            let has_cover = has_script
                || manifest.exports.iter().any(|profile| {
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
            Check::Source => self
                .proofreader
                .source_problems()
                .first()
                .map(|problem| problem.source.clone()),
            Check::Layout => return self.select_workspace(Workspace::Typeset),
            Check::Quotations => {
                let shown = self.select_workspace(Workspace::Research);
                let list = Message::Library(library_view::Message::Show(Part::Quotations));
                return Task::batch([shown, self.update(list)]);
            }
            Check::Tests => return self.show_tests(),
            Check::Tickets => return self.open_first_ticket(),
            Check::Isbn => return self.open_details(),
            Check::Cover => return self.open_cover(),
            Check::PythonCover => {
                return self.python_cover_message(crate::cover_panel::Message::Edit);
            }
        };
        if source.is_none() {
            return self.select_workspace(Workspace::Write);
        }
        self.show_source(source, Positions::Preview)
    }

    /// Goes to the place in the source, or to the page if the source is not known.
    pub(super) fn show_found(&mut self, index: usize) -> Task<Message> {
        let Some((_, problem)) = self.publish.found().get(index) else {
            return Task::none();
        };
        let (source, page) = (problem.source.clone(), problem.page);
        let source = self.show_source(source, Positions::Preview);
        let workspace = self.select_workspace(Workspace::Write);
        // The text of a running head comes from a heading on a different page.
        let page = page.map_or_else(Task::none, |page| self.preview.go_to_page(page));
        Task::batch([source, workspace, page])
    }

    pub(super) fn show_source_problem(&mut self, index: usize) -> Task<Message> {
        let problem = self.proofreader.source_problems().get(index);
        let source = problem.map(|problem| problem.source.clone());
        self.show_source(source, Positions::Preview)
    }

    /// The rows of a check, with a button for the rows that do not show.
    fn found_rows<'a>(
        &self,
        check: Check,
        rows: impl ExactSizeIterator<Item = Element<'a, Message>>,
    ) -> Element<'a, Message> {
        let hidden = rows.len().saturating_sub(MOST_SHOWN);
        let part = check.text_id();
        let shows_all = self.publish.is_unfolded(part);
        let shown = if shows_all { rows.len() } else { MOST_SHOWN };
        let more = (hidden > 0).then(|| {
            let id = if shows_all {
                "readiness-fewer"
            } else {
                "readiness-more"
            };
            let mut args = FluentArgs::new();
            args.set("count", hidden);
            small_button(self.localizer.format(id, &args), style::link).on_press(unfold(part))
        });
        container(column(rows.take(shown)).push(more))
            .padding(iced::padding::left(size::ICON + gap::S))
            .into()
    }

    fn found_list(&self, check: Check) -> Option<Element<'_, Message>> {
        match check {
            Check::Print => {
                let groups = self.publish.groups().iter();
                Some(self.found_rows(check, groups.map(|group| self.found_row(group))))
            }
            Check::Source => {
                let problems = self.proofreader.source_problems().iter().enumerate();
                let rows = problems.map(|(index, problem)| self.source_row(index, problem));
                Some(self.found_rows(check, rows))
            }
            _ => None,
        }
    }

    fn source_row(&self, index: usize, problem: &SourceProblem) -> Element<'_, Message> {
        let file = match &problem.source {
            SourceRange::File(path, _) => display_path(path),
            SourceRange::Main(_) => self.project.as_ref().map_or_else(String::new, |project| {
                display_path(&project.manifest().main)
            }),
        };
        let words = source_sentence(problem, &self.localizer);
        let row = found_button(
            (Icon::SquarePen, Tone::Accent),
            words.clone(),
            file,
            Message::ShowSourceProblem(index),
        );
        self.with_menu(
            row,
            ("source", index),
            words,
            Some(Message::ShowSourceProblem(index)),
        )
    }

    /// A row of a problem, with the commands to go to its place and to copy its words.
    fn with_menu<'a>(
        &self,
        row: Element<'a, Message>,
        name: (&'static str, usize),
        words: String,
        go: Option<Message>,
    ) -> Element<'a, Message> {
        right_click::row_menu(row, name, &self.localizer, move |localizer| {
            let copy = Message::Publish(publish_view::Message::Copy(words.clone()));
            let go = go.clone().map(|go| right_click::go(localizer, go));
            go.into_iter()
                .chain([right_click::copy(localizer, copy)])
                .collect()
        })
    }

    fn found_row<'a>(&'a self, group: &'a Group) -> Element<'a, Message> {
        let found = self.publish.found();
        let is_everywhere = group.places.len() == self.approved.locks.page_count();
        if let [index] = group.places[..] {
            let (profile, problem) = &found[index];
            let words = profile_text(profile, problem, &self.localizer);
            let has_place = problem.source.is_some() || problem.page.is_some();
            let go = has_place.then_some(Message::ShowFound(index));
            let line = publish_view::problem_line(words.clone(), problem.source.is_some());
            let row = button(line)
                .width(Fill)
                .padding([gap::XXS, gap::S])
                .style(style::list_item(false))
                .on_press_maybe(go.clone());
            return self.with_menu(row.into(), ("found", index), words, go);
        }
        let is_open = self.publish.is_unfolded(&group.sentence);
        let mut args = FluentArgs::new();
        args.set("count", group.places.len());
        let line = found_button(
            (
                if is_open {
                    Icon::ChevronDown
                } else {
                    Icon::ChevronRight
                },
                Tone::Neutral,
            ),
            group.sentence.clone(),
            if is_everywhere {
                self.localizer.text("readiness-all-pages")
            } else {
                self.localizer.format("readiness-pages", &args)
            },
            unfold(&group.sentence),
        );
        column![line]
            .push(is_open.then(|| self.page_links(&group.places)))
            .into()
    }

    fn page_links(&self, places: &[usize]) -> Element<'_, Message> {
        let found = self.publish.found();
        let pages = places.iter().take(MOST_PAGES).map(|index| {
            let page = found[*index].1.page_name.clone().unwrap_or_default();
            button(text(page).size(font_size::SMALL))
                .padding([0.0, gap::XS])
                .style(style::link)
                .on_press(Message::ShowFound(*index))
                .into()
        });
        let others = places.len().saturating_sub(MOST_PAGES);
        let others = (others > 0).then(|| {
            text(format!("+{others}"))
                .size(font_size::SMALL)
                .style(style::muted)
        });
        container(row(pages).push(others).align_y(Vertical::Center).wrap())
            .padding(iced::padding::left(size::ICON_SMALL + gap::M))
            .into()
    }

    pub(super) fn readiness_area(&self) -> Option<Element<'_, Message>> {
        self.compiled.as_ref()?;
        let checks = self.open_checks();
        let none = checks.is_empty().then(|| {
            row![
                icon(Icon::CircleCheck).style(style::tone(Tone::Success)),
                text(self.localizer.text("readiness-none")),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
        });
        let found = checks.into_iter().map(|(check, count)| {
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
            column![line].push(self.found_list(check)).into()
        });
        let section = Section::new(self.localizer.text("readiness-title"))
            .push_maybe(none)
            .push(rows(found));
        Some(section.into())
    }
}

fn unfold(part: &str) -> Message {
    Message::Publish(publish_view::Message::Unfold(part.to_owned()))
}

/// A row with one problem, and at its end the pages or the file.
fn found_button<'a>(
    (symbol, tone): (Icon, Tone),
    words: String,
    place: String,
    message: Message,
) -> Element<'a, Message> {
    button(
        row![
            mark(symbol, tone),
            text(words).size(font_size::SMALL).width(Fill),
            text(place).size(font_size::SMALL).style(style::muted),
        ]
        .spacing(gap::S),
    )
    .width(Fill)
    .padding([gap::XXS, gap::S])
    .style(style::list_item(false))
    .on_press(message)
    .into()
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::simulator;

    use super::super::send;
    use super::*;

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
        let (mut app, _folder) =
            opened("\n[[export]]\nname = \"print\"\ncolors = \"cmyk\"\n", &text);

        assert_eq!(app.open_checks(), [(Check::Print, 12)]);
        let mut ui = simulator(app.readiness_area().unwrap());
        ui.click("2 more problems").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }

        assert!(!shows(&app, "2 more problems"));
        assert!(shows(&app, "Show fewer problems"));
    }

    fn click(app: &mut App, words: &str) {
        let mut ui = simulator(app.readiness_area().unwrap());
        ui.click(words).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(app, message);
        }
    }

    const DEEP: &str = "A heading of level 3 comes after a heading of level 1. \
                        Screen readers use the levels to move through the document.";
    const PDF: &str = "\n[[export]]\nname = \"print\"\n";

    #[test]
    fn a_row_opens_the_numbers_of_its_pages_and_closes_them() {
        let chapter = "= One\n=== Deep\n\n#pagebreak()\n";
        let (mut app, _folder) = opened(PDF, &format!("{chapter}{chapter}{chapter}Last."));
        assert_eq!(app.open_checks(), [(Check::Print, 3)]);
        assert!(shows(&app, "3 pages"));
        assert!(!shows(&app, "3"));

        click(&mut app, DEEP);
        assert!(shows(&app, "3"));
        click(&mut app, DEEP);
        assert!(!shows(&app, "3"));

        click(&mut app, DEEP);
        click(&mut app, "3");
        assert_eq!(app.workspace, Workspace::Write);
        assert!(app.cursor().offset() > 2 * chapter.len());
    }

    #[test]
    fn a_problem_on_each_page_says_so() {
        let chapter = "= One\n=== Deep\n\n#pagebreak(weak: true)\n";
        let (app, _folder) = opened(PDF, &format!("{chapter}{chapter}{chapter}"));

        assert!(shows(&app, "All pages"));
        assert!(!shows(&app, "3 pages"));
    }

    #[test]
    fn a_problem_without_a_source_leads_to_its_page() {
        let bleed = format!("{PDF}bleed = \"3mm\"\n");
        let (mut app, _folder) = opened(&bleed, "One.");
        let line = "Page 1: Export profile “print”: \
                    The page has a bleed of 0 mm. The profile needs 3 mm.";
        assert_eq!(app.publish.found()[0].1.source, None);

        click(&mut app, line);

        assert_eq!(app.workspace, Workspace::Write);
    }

    #[test]
    fn the_menu_of_a_problem_for_the_printer_copies_its_words() {
        let bleed = format!("{PDF}bleed = \"3mm\"\n");
        let (app, _folder) = opened(&bleed, "One.");
        let line = "Page 1: Export profile “print”: \
                    The page has a bleed of 0 mm. The profile needs 3 mm.";
        let ui = simulator(app.readiness_area().unwrap());

        let copied = crate::testing::from_menu(ui, line, "Copy the text");

        let [Message::Publish(publish_view::Message::Copy(words))] = &copied[..] else {
            panic!("{copied:?}");
        };
        assert_eq!(words, line);
    }

    #[test]
    fn the_menu_of_a_problem_in_the_source_goes_to_its_place() {
        let (mut app, _folder) = opened("", "#let ink = 1\n#let paper = 2\nText.");
        app.proofread_now();
        let ui = simulator(app.readiness_area().unwrap());

        let messages = crate::testing::from_menu(ui, "Nothing uses “paper”.", "Go to this place");

        assert!(matches!(messages[..], [Message::ShowSourceProblem(1)]));
    }

    #[test]
    fn the_problems_in_the_source_are_a_list() {
        let (mut app, _folder) = opened("", "#let ink = 1\n#let paper = 2\nText.");
        app.proofread_now();
        assert_eq!(app.open_checks(), [(Check::Source, 2)]);

        assert!(shows(&app, "Nothing uses “ink”."));
        assert!(shows(&app, "main.typ"));
        click(&mut app, "Nothing uses “paper”.");

        assert_eq!(app.workspace, Workspace::Write);
        let selected = app.editor.document().selection().primary();
        assert_eq!(selected.start().offset(), 18);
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
    #[test]
    fn a_problem_with_a_running_head_leads_to_its_page() {
        let manifest = format!("{PDF}safe-margin = \"20mm\"\n");
        let text = "#set page(margin: 30mm, header: context { \
                    query(heading).first().body })\n\
                    = Ink\n#pagebreak()\nTwo.\n#pagebreak()\nThree.";
        let (app, _folder) = opened(&manifest, text);
        let last = app
            .publish
            .found()
            .iter()
            .position(|(_, problem)| problem.page == Some(2) && problem.source.is_some());

        let mut hands = crate::testing::Hands::on(app);
        for workspace in [Workspace::Write, Workspace::Publish] {
            hands.tell(Message::SelectWorkspace(workspace));
            hands.redraw();
        }

        hands.tell(Message::ShowFound(last.unwrap()));
        hands.redraw();
        hands.redraw();

        assert_eq!(hands.app.workspace, Workspace::Write);
        assert_eq!(hands.app.preview.current_page(), Some(2));
    }
}
