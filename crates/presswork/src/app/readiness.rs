use std::collections::HashMap;
use std::path::Path;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill, Task};
use presswork_typst::{COVER_FILE, Problem, Severity, SourceRange};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::small_button;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, size, space as gap};

use super::{App, Message, Positions};
use crate::i18n::{FluentArgs, Localizer};
use crate::library_view::{self, Part};
use crate::problems::{profile_sentence, profile_text};
use crate::publish_view;
use crate::workspace::Workspace;

const MOST_SHOWN: usize = 10;
const MOST_PAGES: usize = 20;

/// Problems with the same sentence.
#[derive(Debug, PartialEq, Eq)]
struct Group {
    sentence: String,
    places: Vec<usize>,
}

fn groups(found: &[(String, Problem)], localizer: &Localizer) -> Vec<Group> {
    let mut groups: Vec<Group> = Vec::new();
    let mut known = HashMap::new();
    for (index, (profile, problem)) in found.iter().enumerate() {
        let sentence = profile_sentence(profile, problem, localizer);
        // A problem without a page has no link, so it needs its own row.
        if problem.page.is_none() {
            groups.push(Group {
                sentence,
                places: vec![index],
            });
            continue;
        }
        let place = *known.entry(sentence.clone()).or_insert(groups.len());
        match groups.get_mut(place) {
            Some(group) => group.places.push(index),
            None => groups.push(Group {
                sentence,
                places: vec![index],
            }),
        }
    }
    groups
}

#[cfg(test)]
const TEXT_IDS: [&str; 14] = [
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
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Check {
    Errors,
    Print,
    Layout,
    Words,
    Source,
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
            Self::Source => "readiness-source",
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
            Self::Print
            | Self::Layout
            | Self::Words
            | Self::Source
            | Self::Quotations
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
        let groups = groups(self.publish.found(), &self.localizer);
        let hidden = groups.len().saturating_sub(MOST_SHOWN);
        let shown = if self.publish.shows_all() {
            groups.len()
        } else {
            MOST_SHOWN
        };
        let rows = groups
            .into_iter()
            .take(shown)
            .map(|group| self.found_row(group));
        let more = (hidden > 0).then(|| {
            let id = if self.publish.shows_all() {
                "readiness-fewer"
            } else {
                "readiness-more"
            };
            let mut args = FluentArgs::new();
            args.set("count", hidden);
            small_button(self.localizer.format(id, &args), style::link)
                .on_press(Message::Publish(publish_view::Message::ShowAll))
        });
        container(column(rows).push(more))
            .padding(iced::padding::left(size::ICON + gap::S))
            .into()
    }

    fn found_row(&self, group: Group) -> Element<'_, Message> {
        let found = self.publish.found();
        let link = |index: usize| {
            let (_, problem) = &found[index];
            problem
                .source
                .is_some()
                .then_some(Message::ShowFound(index))
        };
        let words = |text: String| {
            presswork_ui::widget::text(text)
                .size(font_size::SMALL)
                .style(style::tone(Tone::Warning))
        };
        if let [index] = group.places[..] {
            let (profile, problem) = &found[index];
            let text = profile_text(profile, problem, &self.localizer);
            return button(publish_view::problem_line(
                words(text),
                problem.source.is_some(),
            ))
            .width(Fill)
            .padding([gap::XXS, gap::S])
            .style(style::list_item(false))
            .on_press_maybe(link(index))
            .into();
        }
        let count = group.places.len();
        let shown = if self.publish.shows_all() {
            count
        } else {
            MOST_PAGES
        };
        let pages = group.places.into_iter().take(shown).map(|index| {
            let page = found[index].1.page.map_or(0, |page| page + 1);
            button(text(page.to_string()).size(font_size::SMALL))
                .padding([0.0, gap::XS])
                .style(style::link)
                .on_press_maybe(link(index))
                .into()
        });
        let others = count.saturating_sub(shown);
        let others = (others > 0).then(|| {
            button(text(format!("+{others}")).size(font_size::SMALL))
                .padding([0.0, gap::XS])
                .style(style::link)
                .on_press(Message::Publish(publish_view::Message::ShowAll))
        });
        let label = text(self.localizer.text("readiness-pages"))
            .size(font_size::SMALL)
            .style(style::muted);
        column![
            words(format!("{} · {count}", group.sentence)),
            row![label].extend(pages).push(others).wrap(),
        ]
        .padding([gap::XXS, gap::S])
        .into()
    }

    pub(super) fn readiness_area(&self) -> Option<Element<'_, Message>> {
        self.compiled.as_ref()?;
        let checks = self.open_checks();
        let title = text(self.localizer.text("readiness-title"))
            .font(font::UI_SEMIBOLD)
            .size(font_size::TITLE)
            .line_height(line_height::TITLE);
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

    #[test]
    fn equal_problems_are_one_row_with_a_link_for_each_page() {
        let chapter = "= One\n=== Deep\n\n";
        let text = format!("{chapter}#pagebreak()\n{chapter}#pagebreak()\n{chapter}");
        let (mut app, _folder) = opened("\n[[export]]\nname = \"print\"\n", &text);
        assert_eq!(app.open_checks(), [(Check::Print, 3)]);
        assert_eq!(
            groups(app.publish.found(), &app.localizer)
                .into_iter()
                .map(|group| group.places)
                .collect::<Vec<_>>(),
            [[0, 1, 2]]
        );

        let mut ui = simulator(app.readiness_area().unwrap());
        ui.click("3").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(&mut app, message);
        }

        assert_eq!(app.workspace, Workspace::Write);
        assert!(app.cursor().offset() > 2 * chapter.len());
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
