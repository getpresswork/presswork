use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, scrollable, text, text_input};
use iced::{Background, Element, Fill, Task};
use jiff::tz::TimeZone;
use presswork_api::{Revision, RevisionText};
use presswork_editor::Editor;
use presswork_text::{ComparedLine, LineChange, compare_lines};
use presswork_ui::color::{Colors, mix};
use presswork_ui::style::{self, Tone};
use presswork_ui::{font, font_size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

const CONTEXT: usize = 2;
const CHANGE_TINT: f32 = 0.16;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "history-title",
    "history-placeholder",
    "history-save",
    "history-loading",
    "history-empty",
    "history-changes",
    "history-no-changes",
    "history-counts",
    "history-back",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<Revision>, Problem>),
    Draft(String),
    Save,
    Saved(Result<Revision, Problem>),
    Select(Uuid),
    TextLoaded(Result<RevisionText, Problem>),
    Back,
}

#[derive(Debug)]
struct Compared {
    revision: Uuid,
    old: Option<String>,
    lines: Vec<ComparedLine>,
    editor: Option<(u64, u64)>,
}

#[derive(Debug)]
pub(crate) struct HistoryView {
    project: Uuid,
    document: Uuid,
    zone: TimeZone,
    revisions: Option<Vec<Revision>>,
    draft: String,
    compared: Option<Compared>,
    problem: Option<Problem>,
}

impl HistoryView {
    pub(crate) fn new(project: Uuid, document: Uuid, zone: TimeZone) -> Self {
        Self {
            project,
            document,
            zone,
            revisions: None,
            draft: String::new(),
            compared: None,
            problem: None,
        }
    }

    pub(crate) fn load(&self, connection: &Connection) -> Task<Message> {
        let Connection { api, token, .. } = connection.clone();
        let project = self.project;
        Task::perform(
            async move { api.revisions(&token, project).await.map_err(problem) },
            Message::Loaded,
        )
    }

    pub(crate) fn update(&mut self, message: Message, connection: &Connection) -> Task<Message> {
        match message {
            Message::Loaded(Ok(revisions)) => self.revisions = Some(revisions),
            Message::Loaded(Err(problem))
            | Message::Saved(Err(problem))
            | Message::TextLoaded(Err(problem)) => self.problem = Some(problem),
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
            Message::Back => self.compared = None,
        }
        Task::none()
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
            compared.lines = compare_lines(old, &editor.document().buffer().to_string());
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
        let mut content = column![
            text(localizer.text("history-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
        ]
        .spacing(gap::M);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        let body = if let Some(compared) = &self.compared {
            self.comparison(compared, localizer, colors)
        } else {
            content = content.push(self.save_row(localizer));
            self.list(localizer)
        };
        container(content.push(body))
            .padding(gap::L)
            .width(Fill)
            .height(Fill)
            .style(style::page)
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
            None => text(localizer.text("history-loading"))
                .style(style::muted)
                .into(),
            Some(revisions) if revisions.is_empty() => text(localizer.text("history-empty"))
                .style(style::muted)
                .into(),
            Some(revisions) => scrollable(
                column(revisions.iter().map(|revision| {
                    let when = revision
                        .created_at
                        .to_zoned_datetime(self.zone.clone())
                        .strftime("%-d %B %Y, %H:%M")
                        .to_string();
                    button(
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
                    .on_press(Message::Select(revision.id))
                    .into()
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
                .style(style::ghost)
                .on_press(Message::Back),
        ]
        .align_y(Vertical::Center);
        if compared.old.is_none() {
            return column![
                header,
                text(localizer.text("history-loading")).style(style::muted)
            ]
            .spacing(gap::S)
            .into();
        }
        let added = count(&compared.lines, LineChange::Added);
        let removed = count(&compared.lines, LineChange::Removed);
        if added == 0 && removed == 0 {
            return column![
                header,
                text(localizer.text("history-no-changes")).style(style::muted)
            ]
            .spacing(gap::S)
            .into();
        }
        args.set("added", added);
        args.set("removed", removed);
        let rows = shown(&compared.lines).into_iter().map(|line| match line {
            Some(line) => line_row(line, colors),
            None => text("⋯").font(font::MONO).style(style::muted).into(),
        });
        column![
            header,
            text(localizer.format("history-counts", &args))
                .size(font_size::SMALL)
                .style(style::muted),
            scrollable(column(rows)).height(Fill),
        ]
        .spacing(gap::S)
        .into()
    }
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

fn line_row<'a>(line: &'a ComparedLine, colors: &Colors) -> Element<'a, Message> {
    let (sign, number, tint) = match line.change {
        LineChange::Same => (' ', line.new, None),
        LineChange::Removed => ('-', line.old, Some(colors.danger)),
        LineChange::Added => ('+', line.new, Some(colors.success)),
    };
    let number = number.map_or_else(String::new, |number| (number + 1).to_string());
    let background = tint.map(|tint| Background::Color(mix(colors.page, tint, CHANGE_TINT)));
    container(
        row![
            text(format!("{number:>5} {sign} "))
                .font(font::MONO)
                .size(font_size::SMALL)
                .style(style::muted),
            text(line.text.as_str())
                .font(font::MONO)
                .size(font_size::SMALL),
        ]
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .style(move |_| container::Style {
        background,
        ..container::Style::default()
    })
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use jiff::Timestamp;
    use presswork_client::Api;
    use presswork_ui::color::LIGHT;

    use super::*;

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
        view.refresh(&Editor::new(now));
        view
    }

    #[test]
    fn each_text_of_the_history_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_history_lists_the_revisions_with_their_author_and_time() {
        let view = loaded();

        assert!(shows(&view, "First proofs"));
        assert!(shows(&view, "Ann · 22 November 2026, 09:33"));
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
        let now = "= Paper\n\nThe press prints twelve sheets.\nEach proof goes to the author.";

        let view = compared(old, now);

        assert!(shows(&view, "Changes since First proofs"));
        assert!(shows(&view, "1 line added, 1 line removed"));
        assert!(shows(&view, "The press prints four sheets."));
        assert!(shows(&view, "The press prints twelve sheets."));
        assert!(matches!(clicks(&view, "Back").as_slice(), [Message::Back]));
    }

    #[test]
    fn the_same_text_shows_no_changes() {
        let view = compared("Proof", "Proof");

        assert!(shows(
            &view,
            "The document has no changes since this revision."
        ));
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
}
