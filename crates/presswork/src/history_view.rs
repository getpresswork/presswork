use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, rich_text, row, slider, span};
use iced::{Background, Color, Element, Fill, Font, Task};
use jiff::tz::TimeZone;
use presswork_api::{EditStep, EditText, Revision, RevisionText};
use presswork_editor::Editor;
use presswork_i18n::dates;
use presswork_text::{ComparedLine, LineChange, SuggestionKind, compare_lines};
use presswork_ui::color::{Colors, mix};
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::scrollable;
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::newest::Newest;
use crate::page_compare_view::{self, MarkRequest, PageCompare};
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::{right_click, tool_header};
use presswork_typst::PagedDocument;

const CONTEXT: usize = 2;
const CHANGE_TINT: f32 = 0.16;
const WORD_TINT: f32 = 0.42;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 14] = [
    "history-placeholder",
    "history-save",
    "history-empty",
    "history-changes",
    "history-no-changes",
    "history-counts",
    "history-back",
    "history-edits",
    "history-edits-empty",
    "history-step",
    "history-earlier",
    "history-later",
    "history-restore",
    "history-step-no-changes",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<Revision>, Problem>),
    Draft(String),
    Save,
    Saved(Result<Revision, Problem>),
    Select(Uuid),
    Copy(String),
    TextLoaded(Result<RevisionText, Problem>),
    Back,
    OpenEdits,
    EditsLoaded(Result<Vec<EditStep>, Problem>),
    Slide(u32),
    Fetch,
    Earlier,
    Later,
    EditTextLoaded(Result<EditText, Problem>),
    Restore,
    ShowPages(bool),
    Pages(page_compare_view::Message),
}

#[derive(Debug)]
pub(crate) enum PageWork {
    Start { revision: Uuid, text: String },
    Mark(MarkRequest),
}

#[derive(Debug, Default)]
struct Edits {
    steps: Option<Vec<EditStep>>,
    at: usize,
    texts: HashMap<i64, String>,
    asked: HashSet<i64>,
    lines: Vec<ComparedLine>,
    lines_for: Option<usize>,
}

impl Edits {
    fn step(&self) -> Option<&EditStep> {
        self.steps.as_ref()?.get(self.at)
    }

    fn texts(&self) -> Option<(&str, &str)> {
        let step = self.step()?;
        let before = self.texts.get(&(step.first - 1))?;
        let after = self.texts.get(&step.last)?;
        Some((before, after))
    }

    fn compare(&mut self) {
        if self.lines_for == Some(self.at) {
            return;
        }
        if let Some((before, after)) = self.texts() {
            self.lines = compare_lines(before, after);
            self.lines_for = Some(self.at);
        }
    }

    fn fetch(&mut self, document: Uuid, connection: &Connection) -> Task<Message> {
        let Some(step) = self.step() else {
            return Task::none();
        };
        let wanted = [step.first - 1, step.last];
        let tasks: Vec<Task<Message>> = wanted
            .into_iter()
            .filter(|sequence| self.asked.insert(*sequence))
            .map(|sequence| {
                let Connection { api, token, .. } = connection.clone();
                Task::perform(
                    async move {
                        api.edit_text(&token, document, sequence)
                            .await
                            .map_err(problem)
                    },
                    Message::EditTextLoaded,
                )
            })
            .collect();
        Task::batch(tasks)
    }

    fn go(&mut self, at: usize) {
        let last = self
            .steps
            .as_ref()
            .map_or(0, |steps| steps.len().saturating_sub(1));
        self.at = at.min(last);
        self.compare();
    }
}

#[derive(Debug)]
struct Compared {
    revision: Uuid,
    old: Option<String>,
    lines: Vec<ComparedLine>,
    editor: Option<(u64, u64)>,
    pages: Option<PageCompare>,
}

#[derive(Debug)]
pub(crate) struct HistoryView {
    project: Uuid,
    document: Uuid,
    zone: TimeZone,
    revisions: Option<Vec<Revision>>,
    loads: Newest,
    draft: String,
    compared: Option<Compared>,
    edits: Option<Edits>,
    problem: Option<Problem>,
}

impl HistoryView {
    pub(crate) fn new(project: Uuid, document: Uuid, zone: TimeZone) -> Self {
        Self {
            project,
            document,
            zone,
            revisions: None,
            loads: Newest::default(),
            draft: String::new(),
            compared: None,
            edits: None,
            problem: None,
        }
    }

    pub(crate) fn restored_text(&self) -> Option<&str> {
        self.edits
            .as_ref()
            .and_then(Edits::texts)
            .map(|(_, after)| after)
    }

    pub(crate) fn page_work(&mut self) -> Option<PageWork> {
        let compared = self.compared.as_mut()?;
        let old = compared.old.as_ref()?;
        let pages = compared.pages.as_mut()?;
        if pages.start() {
            return Some(PageWork::Start {
                revision: compared.revision,
                text: old.clone(),
            });
        }
        pages.mark_request().map(PageWork::Mark)
    }

    pub(crate) fn revision_pages(&self) -> Option<(Uuid, Arc<PagedDocument>, usize)> {
        self.compared.as_ref()?.pages.as_ref()?.revision_pages()
    }

    pub(crate) fn load(&mut self, connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        let project = self.project;
        self.loads.only(Task::perform(
            async move { api.revisions(&token, project).await.map_err(problem) },
            Message::Loaded,
        ))
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Loaded(Ok(revisions)) => self.revisions = Some(revisions),
            Message::Loaded(Err(problem))
            | Message::Saved(Err(problem))
            | Message::TextLoaded(Err(problem)) => self.problem = Some(problem),
            Message::Copy(words) => return iced::clipboard::write(words),
            Message::Draft(draft) => self.draft = draft,
            Message::Save => return self.save(connection),
            Message::Saved(Ok(revision)) => {
                self.draft.clear();
                self.revisions
                    .get_or_insert_with(Vec::new)
                    .insert(0, revision);
            }
            Message::Select(revision) => return self.select(revision, connection),
            Message::TextLoaded(Ok(loaded)) => {
                if let Some(compared) = self
                    .compared
                    .as_mut()
                    .filter(|compared| compared.revision == loaded.revision_id)
                {
                    compared.old = Some(loaded.text);
                    compared.editor = None;
                }
            }
            Message::Back => {
                self.compared = None;
                self.edits = None;
            }
            Message::ShowPages(show) => {
                if let Some(compared) = &mut self.compared {
                    compared.pages = show.then(|| {
                        compared
                            .pages
                            .take()
                            .unwrap_or_else(|| PageCompare::new(compared.revision))
                    });
                }
            }
            Message::Pages(message) => {
                if let Some(pages) = self
                    .compared
                    .as_mut()
                    .and_then(|compared| compared.pages.as_mut())
                {
                    pages.update(message);
                }
            }
            message => return self.edits_update(message, connection),
        }
        Task::none()
    }

    fn edits_update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        if let Message::OpenEdits = message {
            return self.open_edits(connection);
        }
        let document = self.document;
        let Some(edits) = &mut self.edits else {
            return Task::none();
        };
        match message {
            Message::EditsLoaded(Ok(steps)) => {
                edits.at = steps.len().saturating_sub(1);
                edits.steps = Some(steps);
                return edits.fetch(document, connection);
            }
            Message::EditsLoaded(Err(problem)) | Message::EditTextLoaded(Err(problem)) => {
                self.problem = Some(problem);
            }
            Message::EditTextLoaded(Ok(loaded)) => {
                edits.texts.insert(loaded.sequence, loaded.text);
                edits.compare();
            }
            Message::Slide(at) => edits.go(usize::try_from(at).unwrap_or(usize::MAX)),
            Message::Fetch => return edits.fetch(document, connection),
            Message::Earlier => {
                edits.go(edits.at.saturating_sub(1));
                return edits.fetch(document, connection);
            }
            Message::Later => {
                edits.go(edits.at + 1);
                return edits.fetch(document, connection);
            }
            _ => {}
        }
        Task::none()
    }

    fn open_edits(&mut self, connection: &Connection) -> Task<Message> {
        self.problem = None;
        self.compared = None;
        self.edits = Some(Edits::default());
        let Connection { api, token, .. } = connection.clone();
        let document = self.document;
        Task::perform(
            async move { api.edits(&token, document).await.map_err(problem) },
            Message::EditsLoaded,
        )
    }

    pub(crate) fn refresh(&mut self, editor: &Editor) {
        let Some(compared) = &mut self.compared else {
            return;
        };
        let Some(old) = &compared.old else {
            return;
        };
        let version = Some((editor.id(), editor.revision()));
        if compared.editor != version {
            compared.lines = compared_with_editor(old, editor);
            compared.editor = version;
        }
    }

    fn save(&mut self, connection: &Connection) -> Task<Message> {
        let message = self.draft.trim().to_owned();
        if message.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let Connection { api, token, .. } = connection.clone();
        let project = self.project;
        Task::perform(
            async move {
                api.create_revision(&token, project, &message)
                    .await
                    .map_err(problem)
            },
            Message::Saved,
        )
    }

    fn select(&mut self, revision: Uuid, connection: &Connection) -> Task<Message> {
        self.problem = None;
        self.compared = Some(Compared {
            revision,
            old: None,
            lines: Vec::new(),
            editor: None,
            pages: None,
        });
        let Connection { api, token, .. } = connection.clone();
        let document = self.document;
        Task::perform(
            async move {
                api.revision_text(&token, revision, document)
                    .await
                    .map_err(problem)
            },
            Message::TextLoaded,
        )
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Element<'a, Message> {
        let mut content = column![].spacing(gap::M);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let body = if let Some(compared) = &self.compared {
            self.comparison(compared, localizer, colors)
        } else if let Some(edits) = &self.edits {
            self.edit_history(edits, localizer, colors)
        } else {
            content = content.push(self.save_row(localizer)).push(
                button(text(localizer.text("history-edits")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::secondary)
                    .on_press(Message::OpenEdits),
            );
            let [vertical, horizontal] = tool_header::AROUND_LISTS;
            return container(
                column![tool_header::inset(content), self.list(localizer)].spacing(gap::M),
            )
            .padding([vertical + gap::XS, horizontal])
            .width(Fill)
            .height(Fill)
            .style(style::panel)
            .into();
        };
        container(content.push(body))
            .padding(gap::M)
            .width(Fill)
            .height(Fill)
            .style(style::panel)
            .into()
    }

    fn save_row(&self, localizer: &Localizer) -> Element<'_, Message> {
        let ready = !self.draft.trim().is_empty();
        row![
            text_input(&localizer.text("history-placeholder"), &self.draft)
                .on_input(Message::Draft)
                .on_submit(Message::Save)
                .padding([gap::XS + gap::XXS, gap::S])
                .style(style::field),
            button(text(localizer.text("history-save")))
                .padding([gap::XS + gap::XXS, gap::M])
                .style(style::primary)
                .on_press_maybe(ready.then_some(Message::Save)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }

    fn list<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        match &self.revisions {
            None if self.problem.is_some() => column![].into(),
            None => skeleton(6)
                .lines(2)
                .padding([gap::XS, gap::S])
                .gap(gap::XXS)
                .view(),
            Some(revisions) if revisions.is_empty() => {
                tool_header::inset(text(localizer.text("history-empty")).style(style::muted))
            }
            Some(revisions) => scrollable(
                column(revisions.iter().map(|revision| {
                    let when = self.time(revision.created_at, localizer);
                    let row = button(
                        column![
                            text(revision.message.as_str()).font(font::UI_SEMIBOLD),
                            text(format!("{} · {when}", revision.author_name))
                                .size(font_size::SMALL)
                                .style(style::muted),
                        ]
                        .spacing(gap::XXS),
                    )
                    .padding([gap::XS, gap::S])
                    .width(Fill)
                    .style(style::list_item(false))
                    .on_press(Message::Select(revision.id));
                    right_click::row_menu(row, revision.id, localizer, move |localizer| {
                        let words = revision.message.clone();
                        vec![
                            right_click::open(localizer, Message::Select(revision.id)),
                            right_click::copy(localizer, Message::Copy(words)),
                        ]
                    })
                }))
                .spacing(gap::XXS),
            )
            .height(Fill)
            .into(),
        }
    }

    fn comparison<'a>(
        &'a self,
        compared: &'a Compared,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Element<'a, Message> {
        let message = self
            .revisions
            .iter()
            .flatten()
            .find(|revision| revision.id == compared.revision)
            .map_or("", |revision| revision.message.as_str());
        let mut args = FluentArgs::new();
        args.set("message", message.to_owned());
        let header = row![
            text(localizer.format("history-changes", &args))
                .font(font::UI_SEMIBOLD)
                .width(Fill),
            button(text(localizer.text("history-back")).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::link)
                .on_press(Message::Back),
        ]
        .align_y(Vertical::Center);
        if compared.old.is_none() {
            return column![header, skeleton(8).view()].spacing(gap::S).into();
        }
        let pages_shown = compared.pages.is_some();
        let switch = row![
            button(text(localizer.text("history-show-text")).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::tab(!pages_shown))
                .on_press(Message::ShowPages(false)),
            button(text(localizer.text("history-show-pages")).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::tab(pages_shown))
                .on_press(Message::ShowPages(true)),
        ]
        .spacing(gap::XS);
        let header = column![header, switch].spacing(gap::S);
        if let Some(pages) = &compared.pages {
            return column![header, pages.view(localizer).map(Message::Pages)]
                .spacing(gap::S)
                .into();
        }
        if !has_changes(&compared.lines) {
            return column![
                header,
                text(localizer.text("history-no-changes")).style(style::muted)
            ]
            .spacing(gap::S)
            .into();
        }
        column![header, changed_lines(&compared.lines, localizer, colors)]
            .spacing(gap::S)
            .into()
    }

    fn edit_history<'a>(
        &'a self,
        edits: &'a Edits,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Element<'a, Message> {
        let header = || {
            row![
                text(localizer.text("history-edits"))
                    .font(font::UI_SEMIBOLD)
                    .width(Fill),
                button(text(localizer.text("history-back")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::link)
                    .on_press(Message::Back),
            ]
            .align_y(Vertical::Center)
        };
        let (Some(steps), Some(step)) = (&edits.steps, edits.step()) else {
            let body: Element<'_, Message> = if edits.steps.is_some() {
                text(localizer.text("history-edits-empty"))
                    .style(style::muted)
                    .into()
            } else {
                skeleton(8).view()
            };
            return column![header(), body].spacing(gap::S).into();
        };
        let mut args = FluentArgs::new();
        args.set("step", edits.at + 1);
        args.set("count", steps.len());
        let last = u32::try_from(steps.len() - 1).unwrap_or(u32::MAX);
        let at = u32::try_from(edits.at).unwrap_or(u32::MAX);
        let mut content = column![
            header(),
            slider(0..=last, at, Message::Slide)
                .on_release(Message::Fetch)
                .style(style::slider),
            row![
                button(text(localizer.text("history-earlier")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::secondary)
                    .on_press_maybe((edits.at > 0).then_some(Message::Earlier)),
                text(localizer.format("history-step", &args))
                    .size(font_size::SMALL)
                    .width(Fill)
                    .align_x(Horizontal::Center),
                button(text(localizer.text("history-later")).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::secondary)
                    .on_press_maybe((edits.at + 1 < steps.len()).then_some(Message::Later)),
            ]
            .align_y(Vertical::Center),
            text(format!(
                "{} · {}",
                step.author_name,
                self.time(step.ended_at, localizer)
            ))
            .size(font_size::SMALL)
            .style(style::muted),
        ]
        .spacing(gap::S);
        if edits.lines_for != Some(edits.at) {
            return content.push(skeleton(8).view()).into();
        }
        content = content.push(
            button(text(localizer.text("history-restore")).size(font_size::SMALL))
                .padding([gap::XXS, gap::S])
                .style(style::secondary)
                .on_press(Message::Restore),
        );
        if !has_changes(&edits.lines) {
            return content
                .push(text(localizer.text("history-step-no-changes")).style(style::muted))
                .into();
        }
        content
            .push(changed_lines(&edits.lines, localizer, colors))
            .into()
    }

    fn time(&self, at: jiff::Timestamp, localizer: &Localizer) -> String {
        dates::day_and_time(localizer, at, jiff::Timestamp::now(), &self.zone)
    }
}

pub(crate) fn compared_with_editor(old: &str, editor: &Editor) -> Vec<ComparedLine> {
    compare_lines(old, &text_now(editor))
}

pub(crate) fn text_now(editor: &Editor) -> Arc<str> {
    let kept = crate::app::removed(editor, SuggestionKind::Deletion);
    kept.text(editor.document().buffer().text())
}

pub(crate) fn has_changes(lines: &[ComparedLine]) -> bool {
    lines.iter().any(|line| line.change != LineChange::Same)
}

pub(crate) fn changed_lines<'a, M: 'a>(
    lines: &'a [ComparedLine],
    localizer: &Localizer,
    colors: &Colors,
) -> Element<'a, M> {
    let mut args = FluentArgs::new();
    args.set("added", count(lines, LineChange::Added));
    args.set("removed", count(lines, LineChange::Removed));
    let rows = shown(lines).into_iter().map(|line| match line {
        Some(line) => line_row(line, colors),
        None => text("⋯").font(font::MONO).style(style::muted).into(),
    });
    column![
        text(localizer.format("history-counts", &args))
            .size(font_size::SMALL)
            .style(style::muted),
        scrollable(column(rows)).height(Fill),
    ]
    .spacing(gap::S)
    .into()
}

fn count(lines: &[ComparedLine], change: LineChange) -> usize {
    lines.iter().filter(|line| line.change == change).count()
}

fn shown(lines: &[ComparedLine]) -> Vec<Option<&ComparedLine>> {
    let near_change = |index: usize| {
        let start = index.saturating_sub(CONTEXT);
        let end = (index + CONTEXT + 1).min(lines.len());
        lines[start..end]
            .iter()
            .any(|line| line.change != LineChange::Same)
    };
    let mut shown = Vec::new();
    let mut gap_open = false;
    for (index, line) in lines.iter().enumerate() {
        if near_change(index) {
            shown.push(Some(line));
            gap_open = false;
        } else if !gap_open {
            shown.push(None);
            gap_open = true;
        }
    }
    shown
}

fn line_row<'a, M: 'a>(line: &'a ComparedLine, colors: &Colors) -> Element<'a, M> {
    let (sign, number, tint) = match line.change {
        LineChange::Same => (' ', line.new, None),
        LineChange::Removed => ('-', line.old, Some(colors.danger)),
        LineChange::Added => ('+', line.new, Some(colors.success)),
    };
    let number = number.map_or_else(String::new, |number| (number + 1).to_string());
    let background = tint.map(|tint| Background::Color(mix(colors.page, tint, CHANGE_TINT)));
    let words: Element<'a, M> = match tint {
        Some(tint) if !line.words.is_empty() => {
            rich_text(spans(line, mix(colors.page, tint, WORD_TINT)))
                .font(font::MONO)
                .size(font_size::SMALL)
                .width(Fill)
                .into()
        }
        _ => text(line.text.as_str())
            .font(font::MONO)
            .size(font_size::SMALL)
            .into(),
    };
    container(
        row![
            text(format!("{number:>5} {sign} "))
                .font(font::MONO)
                .size(font_size::SMALL)
                .style(style::muted),
            words,
        ]
        .align_y(Vertical::Top),
    )
    .width(Fill)
    .style(move |_| container::Style {
        background,
        ..container::Style::default()
    })
    .into()
}

fn spans(line: &ComparedLine, mark: Color) -> Vec<iced::widget::text::Span<'_, (), Font>> {
    let mut spans = Vec::new();
    let mut end = 0;
    for word in &line.words {
        spans.push(span(&line.text[end..word.start]));
        spans.push(span(&line.text[word.clone()]).background(mark));
        end = word.end;
    }
    spans.push(span(&line.text[end..]));
    spans
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_client::Api;
    use presswork_ui::color::LIGHT;

    use super::*;
    use crate::testing::from_menu;

    const NOTES: Uuid = Uuid::from_u128(2);
    const MAIN: Uuid = Uuid::from_u128(3);
    const PROOFS: Uuid = Uuid::from_u128(20);

    fn connection() -> Connection {
        Connection {
            api: Api::new("https://press.example.com").unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn revision(id: Uuid, message: &str) -> Revision {
        Revision {
            id,
            project_id: NOTES,
            message: message.to_owned(),
            created_by: None,
            author_name: "Ann".to_owned(),
            created_at: Timestamp::from_second(1_795_340_000).unwrap(),
        }
    }

    fn loaded() -> HistoryView {
        let mut view = HistoryView::new(NOTES, MAIN, TimeZone::UTC);
        let _ = view.update(
            Message::Loaded(Ok(vec![revision(PROOFS, "First proofs")])),
            &connection(),
        );
        view
    }

    impl HistoryView {
        fn asked(&self) -> Vec<i64> {
            let mut asked: Vec<i64> = self
                .edits
                .iter()
                .flat_map(|edits| edits.asked.iter().copied())
                .collect();
            asked.sort_unstable();
            asked
        }
    }

    fn shows(view: &HistoryView, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(view.view(&localizer, &LIGHT)).find(words).is_ok()
    }

    fn clicks(view: &HistoryView, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer, &LIGHT));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    fn compared(old: &str, now: &str) -> HistoryView {
        compared_with(old, &Editor::new(now))
    }

    fn compared_with(old: &str, now: &Editor) -> HistoryView {
        let mut view = loaded();
        let _ = view.update(Message::Select(PROOFS), &connection());
        let _ = view.update(
            Message::TextLoaded(Ok(RevisionText {
                revision_id: PROOFS,
                document_id: MAIN,
                text: old.to_owned(),
            })),
            &connection(),
        );
        view.refresh(now);
        view
    }

    #[test]
    fn the_history_does_not_repeat_the_title_of_its_pane() {
        let view = loaded();

        assert!(shows(&view, "First proofs"));
        assert!(!shows(&view, "History"));
    }

    #[test]
    fn each_text_of_the_history_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    fn written(author: &str, at: &str) -> String {
        let at = at.parse().unwrap();
        let time = dates::day_and_time(&Localizer::english(), at, Timestamp::now(), &TimeZone::UTC);
        format!("{author} · {time}")
    }

    #[test]
    fn the_history_lists_the_revisions_with_their_author_and_time() {
        let view = loaded();

        assert!(shows(&view, "First proofs"));
        assert!(shows(&view, &written("Ann", "2026-11-22T09:33:20Z")));
        assert!(matches!(
            clicks(&view, "First proofs").as_slice(),
            [Message::Select(PROOFS)]
        ));
    }

    #[test]
    fn save_waits_for_a_message_and_puts_the_new_revision_first() {
        let mut view = loaded();
        assert!(clicks(&view, "Save revision").is_empty());

        let _ = view.update(Message::Draft("Second proofs".to_owned()), &connection());
        assert!(matches!(
            clicks(&view, "Save revision").as_slice(),
            [Message::Save]
        ));
        let _ = view.update(
            Message::Saved(Ok(revision(Uuid::from_u128(21), "Second proofs"))),
            &connection(),
        );

        let first = view.revisions.as_ref().unwrap()[0].message.as_str();
        assert_eq!(first, "Second proofs");
        assert_eq!(view.draft, "");
    }

    #[test]
    fn the_comparison_shows_the_changed_lines_and_their_counts() {
        let old = "= Paper\n\nThe press prints four sheets.\nEach proof goes to the author.";
        let now = "= Paper\n\nInk dries in one night.\nEach proof goes to the author.";

        let view = compared(old, now);

        assert!(shows(&view, "Changes since First proofs"));
        assert!(shows(&view, "1 line added, 1 line removed"));
        assert!(shows(&view, "The press prints four sheets."));
        assert!(shows(&view, "Ink dries in one night."));
        assert!(matches!(clicks(&view, "Back").as_slice(), [Message::Back]));
    }

    #[test]
    fn the_comparison_leaves_out_the_text_of_a_suggested_deletion() {
        let deletion = presswork_text::Suggestion {
            kind: SuggestionKind::Deletion,
            range: presswork_text::Position::new(0)..presswork_text::Position::new(11),
            author: "Ann".to_owned(),
            time: 0,
        };
        let now = Editor::with_suggestions("four sheetsOne page", vec![deletion]);

        let view = compared_with("four sheets", &now);

        assert!(shows(&view, "One page"));
        assert!(!shows(&view, "four sheetsOne page"));
    }

    #[test]
    fn the_same_text_shows_no_changes() {
        let view = compared("Proof", "Proof");

        assert!(shows(
            &view,
            "The document has no changes since this revision."
        ));
    }

    fn step(first: i64, last: i64, author: &str, minute: i64) -> EditStep {
        let at = Timestamp::from_second(1_795_340_000 + minute * 60).unwrap();
        EditStep {
            first,
            last,
            created_by: None,
            author_name: author.to_owned(),
            started_at: at,
            ended_at: at,
        }
    }

    fn edit_text(sequence: i64, text: &str) -> Message {
        Message::EditTextLoaded(Ok(EditText {
            document_id: MAIN,
            sequence,
            text: text.to_owned(),
        }))
    }

    fn edits() -> HistoryView {
        let mut view = loaded();
        let _ = view.update(Message::OpenEdits, &connection());
        let _ = view.update(
            Message::EditsLoaded(Ok(vec![step(1, 3, "Ann", 0), step(4, 6, "Bob", 7)])),
            &connection(),
        );
        view
    }

    #[test]
    fn the_edit_history_opens_from_the_list_of_revisions() {
        let view = loaded();

        assert!(matches!(
            clicks(&view, "Edit history").as_slice(),
            [Message::OpenEdits]
        ));
    }

    #[test]
    fn the_slider_starts_at_the_newest_step_with_its_author_and_time() {
        let view = edits();

        assert!(shows(&view, "Step 2 of 2"));
        assert!(shows(&view, &written("Bob", "2026-11-22T09:40:20Z")));
        assert_eq!(view.asked(), [3, 6]);
        assert!(clicks(&view, "Later").is_empty());
        assert!(matches!(
            clicks(&view, "Earlier").as_slice(),
            [Message::Earlier]
        ));
    }

    #[test]
    fn a_step_shows_the_lines_that_it_changed() {
        let mut view = edits();

        let _ = view.update(edit_text(3, "= Paper\nfour sheets"), &connection());
        let _ = view.update(edit_text(6, "= Paper\nOne page"), &connection());

        assert!(shows(&view, "1 line added, 1 line removed"));
        assert!(shows(&view, "four sheets"));
        assert!(shows(&view, "One page"));
        assert_eq!(view.restored_text(), Some("= Paper\nOne page"));
    }

    #[test]
    fn earlier_goes_one_step_back_and_asks_for_its_texts() {
        let mut view = edits();

        let _ = view.update(Message::Earlier, &connection());

        assert!(shows(&view, "Step 1 of 2"));
        assert!(shows(&view, &written("Ann", "2026-11-22T09:33:20Z")));
        assert_eq!(view.asked(), [0, 3, 6]);
        assert_eq!(view.restored_text(), None);
    }

    #[test]
    fn the_slider_asks_for_texts_only_when_it_is_released() {
        let mut view = edits();

        let _ = view.update(Message::Slide(0), &connection());
        assert_eq!(view.asked(), [3, 6]);
        let _ = view.update(Message::Fetch, &connection());

        assert_eq!(view.asked(), [0, 3, 6]);
    }

    #[test]
    fn a_document_without_edits_says_so() {
        let mut view = loaded();
        let _ = view.update(Message::OpenEdits, &connection());
        let _ = view.update(Message::EditsLoaded(Ok(Vec::new())), &connection());

        assert!(shows(&view, "The document has no stored edits."));
        assert!(matches!(clicks(&view, "Back").as_slice(), [Message::Back]));
    }

    #[test]
    fn far_lines_without_changes_become_one_gap() {
        let old: Vec<String> = (0..20).map(|line| format!("line {line}")).collect();
        let mut new = old.clone();
        new[10] = "changed".to_owned();

        let lines = compare_lines(&old.join("\n"), &new.join("\n"));
        let rows = shown(&lines);

        let texts: Vec<&str> = rows
            .iter()
            .map(|row| row.map_or("⋯", |line| line.text.as_str()))
            .collect();
        assert_eq!(
            texts,
            [
                "⋯", "line 8", "line 9", "line 10", "changed", "line 11", "line 12", "⋯"
            ]
        );
    }

    #[test]
    fn the_menu_of_a_revision_opens_it_and_copies_its_words() {
        let view = loaded();
        let revision = revision(PROOFS, "First proofs");
        let localizer = Localizer::english();
        let chosen = |command| {
            let ui = simulator(view.view(&localizer, &LIGHT));
            from_menu(ui, &revision.message, command)
        };

        assert!(matches!(chosen("Open")[..], [Message::Select(id)] if id == revision.id));
        assert!(matches!(
            &chosen("Copy the text")[..],
            [Message::Copy(words)] if *words == revision.message
        ));
    }
}
