use iced::alignment::Vertical;
use iced::widget::text_editor::{self, Content};
use iced::widget::{Id, button, column, container, operation, row, rule, space, tooltip};
use iced::{Element, Fill, Point, Task};
use presswork_api::{Annotation, AnnotationChange, NewAnnotation, PageArea};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{scrollable, small_button};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::confirm::{self, Asked};
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem, problem_text};

pub(crate) const PANEL_WIDTH: f32 = 300.0;
const FIELD_HEIGHT: f32 = 96.0;
const SHOWN_QUOTE: usize = 160;
pub(crate) const NOTE_FIELD: &str = "reader-note-field";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 13] = [
    "reader-highlight",
    "reader-notes",
    "notes-empty",
    "notes-page",
    "notes-private",
    "notes-edit",
    "notes-share",
    "notes-unshare",
    "notes-delete",
    "notes-cite",
    "notes-save",
    "notes-cancel",
    "notes-placeholder",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Result<Vec<Annotation>, Problem>),
    Added(Result<Annotation, Problem>),
    Changed(Result<Annotation, Problem>),
    Deleted(Uuid, Result<(), Problem>),
    Toggle,
    Select(Uuid),
    Edit(Uuid),
    Text(text_editor::Action),
    Save,
    Cancel,
    Share(Uuid, bool),
    Delete(Uuid),
    Keep,
    Cite(Uuid),
}

#[derive(Debug, Default)]
pub(crate) struct Notes {
    connection: Option<Connection>,
    list: Vec<Annotation>,
    open: bool,
    selected: Option<Uuid>,
    editing: Option<(Uuid, Content)>,
    problem: Option<Problem>,
    asked: Asked,
}

impl Notes {
    pub(crate) fn load(&mut self, edition: Uuid, connection: &Connection) -> Task<Message> {
        self.connection = Some(connection.clone());
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move { api.annotations(&token, edition).await.map_err(problem) },
            Message::Loaded,
        )
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn find(&self, id: Uuid) -> Option<&Annotation> {
        self.list.iter().find(|note| note.id == id)
    }

    pub(crate) fn count(&self) -> usize {
        self.list.len()
    }

    pub(crate) fn on_page(&self, page: usize) -> impl Iterator<Item = (&PageArea, bool)> {
        self.list
            .iter()
            .filter(move |note| place_of(note) == page)
            .flat_map(|note| {
                note.areas
                    .iter()
                    .map(|area| (area, self.selected == Some(note.id)))
            })
    }

    pub(crate) fn select_at(&mut self, page: usize, place: Point) {
        let found = self
            .list
            .iter()
            .filter(|note| place_of(note) == page)
            .find(|note| note.areas.iter().any(|area| contains(area, place)))
            .map(|note| note.id);
        if self.editing.is_none() {
            self.selected = found;
        }
    }

    pub(crate) fn add(
        &mut self,
        edition: Uuid,
        page: usize,
        areas: Vec<PageArea>,
        quote: String,
    ) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        if areas.is_empty() {
            return Task::none();
        }
        self.problem = None;
        let new = private_note(page, areas, quote);
        Task::perform(
            async move {
                api.add_annotation(&token, edition, &new)
                    .await
                    .map_err(problem)
            },
            Message::Added,
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(Ok(list)) => {
                self.list = list;
                self.arrange();
            }
            Message::Added(Ok(note)) => {
                let id = note.id;
                self.list.push(note);
                self.arrange();
                self.open = true;
                return self.edit(id);
            }
            Message::Changed(Ok(note)) => {
                if let Some(known) = self.list.iter_mut().find(|known| known.id == note.id) {
                    *known = note;
                }
            }
            Message::Deleted(id, Ok(())) => self.list.retain(|note| note.id != id),
            Message::Loaded(Err(problem))
            | Message::Added(Err(problem))
            | Message::Changed(Err(problem))
            | Message::Deleted(_, Err(problem)) => self.problem = Some(problem),
            Message::Toggle => self.open = !self.open,
            Message::Select(id) => {
                self.selected = Some(id);
                self.editing = None;
            }
            Message::Edit(id) => return self.edit(id),
            Message::Text(action) => {
                if let Some((_, content)) = &mut self.editing {
                    content.perform(action);
                }
            }
            Message::Save => {
                let Some((id, content)) = self.editing.take() else {
                    return Task::none();
                };
                let note = content.text().trim().to_owned();
                if self.find(id).is_some_and(|known| known.note == note) {
                    return Task::none();
                }
                return self.change(
                    id,
                    AnnotationChange {
                        note: Some(note),
                        shared: None,
                    },
                );
            }
            Message::Cancel => self.editing = None,
            Message::Cite(_) => {}
            Message::Share(id, shared) => {
                return self.change(
                    id,
                    AnnotationChange {
                        note: None,
                        shared: Some(shared),
                    },
                );
            }
            Message::Delete(id) => {
                if self.asked.confirms(id) {
                    return self.delete(id);
                }
            }
            Message::Keep => self.asked.cancel(),
        }
        Task::none()
    }

    fn arrange(&mut self) {
        self.list.sort_by(|one, other| {
            let top = |note: &Annotation| note.areas.first().map_or(0.0, |area| area.y);
            one.page
                .cmp(&other.page)
                .then(top(one).total_cmp(&top(other)))
        });
    }

    fn edit(&mut self, id: Uuid) -> Task<Message> {
        let Some(note) = self.find(id).filter(|note| note.own) else {
            return Task::none();
        };
        let content = Content::with_text(&note.note);
        self.editing = Some((id, content));
        self.selected = Some(id);
        operation::focus(NOTE_FIELD)
    }

    fn change(&mut self, id: Uuid, change: AnnotationChange) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        self.problem = None;
        Task::perform(
            async move {
                api.change_annotation(&token, id, &change)
                    .await
                    .map_err(problem)
            },
            Message::Changed,
        )
    }

    fn delete(&mut self, id: Uuid) -> Task<Message> {
        let Some(Connection { api, token, .. }) = self.connection.clone() else {
            return Task::none();
        };
        self.problem = None;
        self.editing = None;
        Task::perform(
            async move { api.delete_annotation(&token, id).await.map_err(problem) },
            move |result| Message::Deleted(id, result),
        )
    }

    pub(crate) fn view<'a>(
        &'a self,
        label: impl Fn(usize) -> String,
        can_cite: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut content = column![].spacing(gap::XS);
        if let Some(problem) = &self.problem {
            content = content.push(
                text(problem_text(problem, localizer))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        if self.list.is_empty() {
            content = content.push(
                text(localizer.text("notes-empty"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        for note in &self.list {
            content = content
                .push(self.note_view(note, &label(place_of(note)), can_cite, localizer))
                .push(rule::horizontal(1).style(style::hairline));
        }
        container(scrollable(content.padding(gap::S).width(Fill)))
            .width(Fill)
            .height(Fill)
            .into()
    }

    fn note_view<'a>(
        &'a self,
        note: &'a Annotation,
        page: &str,
        can_cite: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let selected = self.selected == Some(note.id);
        let mut args = FluentArgs::new();
        args.set("page", page.to_owned());
        let small = |words: String| text(words).size(font_size::SMALL).style(style::muted);
        let about = row![
            small(localizer.format("notes-page", &args)).width(Fill),
            small(note.author_name.clone()),
        ]
        .push((!note.shared).then(|| {
            chrome::tip(
                icon(Icon::Lock).size(size::ICON_SMALL).style(style::muted),
                localizer.text("notes-private"),
                tooltip::Position::Left,
            )
        }))
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let mut words =
            column![about, text(shortened(&note.quote)).size(font_size::SMALL)].spacing(gap::XXS);
        let editing = self
            .editing
            .as_ref()
            .filter(|(edited, _)| *edited == note.id)
            .map(|(_, content)| content);
        if editing.is_none() && !note.note.is_empty() {
            words = words.push(text(note.note.as_str()).font(font::UI_MEDIUM));
        }
        let entry = button(words)
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(selected))
            .on_press(Message::Select(note.id));
        let mut view = column![entry].spacing(gap::XS);
        if let Some(content) = editing {
            view = view.push(field(content, localizer));
        } else if selected && (note.own || can_cite) {
            view = view.push(if self.asked.is(note.id) {
                confirm::question(
                    localizer,
                    localizer.text("notes-delete-confirm"),
                    Message::Delete(note.id),
                    Message::Keep,
                )
            } else {
                actions(note, can_cite, localizer)
            });
        }
        view.into()
    }
}

fn field<'a>(content: &'a Content, localizer: &Localizer) -> Element<'a, Message> {
    let buttons = row![
        space::horizontal(),
        small_button(localizer.text("notes-cancel"), style::ghost).on_press(Message::Cancel),
        small_button(localizer.text("notes-save"), style::primary).on_press(Message::Save),
    ]
    .spacing(gap::XS);
    column![
        iced::widget::text_editor(content)
            .id(Id::new(NOTE_FIELD))
            .placeholder(localizer.text("notes-placeholder"))
            .on_action(Message::Text)
            .height(FIELD_HEIGHT)
            .padding(gap::S)
            .style(style::area_or_error(true)),
        buttons,
    ]
    .spacing(gap::XS)
    .into()
}

fn actions<'a>(note: &Annotation, can_cite: bool, localizer: &Localizer) -> Element<'a, Message> {
    let mut actions = row![].spacing(gap::XXS);
    if can_cite {
        actions = actions.push(
            small_button(localizer.text("notes-cite"), style::link)
                .on_press(Message::Cite(note.id)),
        );
    }
    if !note.own {
        return actions.into();
    }
    let share = if note.shared {
        "notes-unshare"
    } else {
        "notes-share"
    };
    actions
        .push(
            small_button(localizer.text("notes-edit"), style::link)
                .on_press(Message::Edit(note.id)),
        )
        .push(
            small_button(localizer.text(share), style::link)
                .on_press(Message::Share(note.id, !note.shared)),
        )
        .push(
            small_button(localizer.text("notes-delete"), style::link)
                .on_press(Message::Delete(note.id)),
        )
        .wrap()
        .into()
}

pub(crate) fn place_of(note: &Annotation) -> usize {
    usize::try_from(note.page).map_or(0, |page| page.saturating_sub(1))
}

fn contains(area: &PageArea, place: Point) -> bool {
    (area.x..=area.x + area.width).contains(&place.x)
        && (area.y..=area.y + area.height).contains(&place.y)
}

fn shortened(quote: &str) -> String {
    let mut short: String = quote.chars().take(SHOWN_QUOTE).collect();
    if quote.chars().count() > SHOWN_QUOTE {
        short.push('…');
    }
    short
}

fn private_note(page: usize, areas: Vec<PageArea>, quote: String) -> NewAnnotation {
    NewAnnotation {
        page: u32::try_from(page + 1).unwrap_or(u32::MAX),
        areas,
        quote,
        note: String::new(),
        shared: false,
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_client::Api;

    use super::*;
    use crate::testing::{Route, run_task, serve};

    const EDITION: Uuid = Uuid::from_u128(9);
    const MINE: Uuid = Uuid::from_u128(1);
    const THEIRS: Uuid = Uuid::from_u128(2);

    fn note(id: Uuid, page: u32, own: bool) -> Annotation {
        Annotation {
            id,
            edition_id: EDITION,
            page,
            areas: vec![PageArea {
                x: 10.0,
                y: 20.0,
                width: 80.0,
                height: 12.0,
            }],
            quote: "Good paper".to_owned(),
            note: "Check this.".to_owned(),
            shared: !own,
            own,
            author_id: None,
            author_name: if own { "Ann" } else { "Bob" }.to_owned(),
            created_at: "2026-12-21T14:03:00Z".parse().unwrap(),
        }
    }

    fn connection(server: &str) -> Connection {
        Connection {
            api: Api::new(server).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn loaded(server: &str) -> Notes {
        let mut notes = Notes::default();
        let _ = notes.load(EDITION, &connection(server));
        let _ = notes.update(Message::Loaded(Ok(vec![
            note(THEIRS, 3, false),
            note(MINE, 1, true),
        ])));
        notes
    }

    fn view<'a>(notes: &'a Notes, localizer: &Localizer) -> Element<'a, Message> {
        notes.view(|page| (page + 1).to_string(), true, localizer)
    }

    fn shows(notes: &Notes, words: &str) -> bool {
        simulator(view(notes, &Localizer::english()))
            .find(words)
            .is_ok()
    }

    #[test]
    fn each_text_of_the_notes_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_notes_show_in_the_sequence_of_the_pages() {
        let notes = loaded("http://127.0.0.1:1");

        let pages: Vec<u32> = notes.list.iter().map(|note| note.page).collect();
        assert_eq!(pages, [1, 3]);
        for words in ["Page 1", "Page 3", "Bob", "Good paper", "Check this."] {
            assert!(shows(&notes, words), "{words}");
        }
        assert_eq!(notes.on_page(0).count(), 1);
        assert_eq!(notes.on_page(1).count(), 0);
        assert!(shows(
            &Notes::default(),
            "Select text on a page, then click Highlight. The notes that your team shares show here too."
        ));
    }

    #[test]
    fn a_click_on_a_highlight_selects_its_note() {
        let mut notes = loaded("http://127.0.0.1:1");

        notes.select_at(0, Point::new(50.0, 25.0));
        assert_eq!(notes.selected, Some(MINE));
        assert!(shows(&notes, "Delete"));

        notes.select_at(2, Point::new(50.0, 25.0));
        assert_eq!(notes.selected, Some(THEIRS));
        assert!(!shows(&notes, "Delete"));
        assert!(shows(&notes, "Cite"));

        notes.select_at(2, Point::new(5.0, 5.0));
        assert_eq!(notes.selected, None);
    }

    #[test]
    fn a_new_highlight_goes_to_the_server_and_asks_for_a_note() {
        let added = note(Uuid::from_u128(7), 2, true);
        let base = serve(vec![Route::json(
            &format!("POST /api/v1/editions/{EDITION}/annotations"),
            &serde_json::to_value(&added).unwrap(),
        )]);
        let mut notes = loaded(&base);

        let task = notes.add(EDITION, 1, added.areas.clone(), added.quote.clone());
        for message in run_task(task) {
            let _ = notes.update(message);
        }

        assert!(notes.is_open());
        assert_eq!(notes.count(), 3);
        assert_eq!(notes.selected, Some(added.id));
        assert!(notes.editing.is_some());
        assert!(shows(&notes, "Save"));
        let _ = notes.update(Message::Cancel);
        assert!(notes.editing.is_none());
    }

    #[test]
    fn a_changed_note_goes_to_the_server() {
        let mut changed = note(MINE, 1, true);
        changed.shared = true;
        let route = format!("/api/v1/annotations/{MINE}");
        let base = serve(vec![
            Route::json(
                &format!("PATCH {route}"),
                &serde_json::to_value(&changed).unwrap(),
            ),
            Route::new(&format!("DELETE {route}"), "").status(204),
        ]);
        let mut notes = loaded(&base);

        let _ = notes.update(Message::Edit(MINE));
        assert_eq!(run_task(notes.update(Message::Save)).len(), 0);

        let share = notes.update(Message::Share(MINE, true));
        for message in run_task(share) {
            let _ = notes.update(message);
        }
        assert!(notes.find(MINE).is_some_and(|note| note.shared));
        let next = private_note(1, Vec::new(), "Good".to_owned());
        assert_eq!((next.page, next.shared), (2, false));

        assert_eq!(run_task(notes.update(Message::Delete(MINE))).len(), 0);
        let delete = notes.update(Message::Delete(MINE));
        for message in run_task(delete) {
            let _ = notes.update(message);
        }
        assert!(notes.find(MINE).is_none());
        assert!(notes.problem.is_none());
    }

    #[test]
    fn a_note_of_a_different_person_cannot_change() {
        let mut notes = loaded("http://127.0.0.1:1");

        let _ = notes.update(Message::Edit(THEIRS));

        assert!(notes.editing.is_none());
    }

    #[test]
    fn a_long_quotation_is_cut_in_the_list() {
        let long = "a".repeat(200);

        assert_eq!(shortened("Good paper"), "Good paper");
        assert_eq!(shortened(&long).chars().count(), 161);
    }
}
