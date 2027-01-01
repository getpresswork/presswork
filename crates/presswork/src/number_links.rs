use std::collections::{HashMap, HashSet};
use std::ops::Range;

use iced::Task;
use jiff::civil::Date;
use presswork_api::{Reference, ReferenceTarget, TaskState, TicketState, numbers_in};
use presswork_client::ClientError;
use presswork_editor::{Editor, Mark, MarkKind};
use presswork_i18n::dates;
use presswork_text::Position;
use presswork_typst::Comments;
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 12] = [
    "reference-page",
    "reference-ticket",
    "reference-task",
    "reference-open",
    "reference-resolved",
    "reference-to-do",
    "reference-in-progress",
    "reference-done",
    "reference-assigned",
    "reference-due",
    "reference-mentioned",
    "reference-missing",
];

#[derive(Debug, Clone)]
pub(crate) enum Card {
    Found(Box<Reference>),
    Missing,
}

#[derive(Debug, Default)]
pub(crate) struct NumberLinks {
    version: Option<(u64, u64)>,
    found: Vec<(Range<Position>, i64)>,
    comments: Comments,
    organization: Option<Uuid>,
    cards: HashMap<i64, Card>,
    asked: HashSet<i64>,
}

/// Finds the numbers in the comments. A text without a number is not parsed.
fn comment_numbers(comments: &mut Comments, text: &str) -> Vec<(Range<usize>, i64)> {
    let mut numbers = numbers_in(text);
    if !numbers.is_empty() {
        comments.read(text);
        numbers.retain(|(range, _)| comments.contains(range.start));
    }
    numbers
}

impl NumberLinks {
    pub(crate) fn organization(&self) -> Option<Uuid> {
        self.organization
    }

    pub(crate) fn set_organization(&mut self, organization: Option<Uuid>) {
        if self.organization != organization {
            self.organization = organization;
            self.cards.clear();
            self.asked.clear();
        }
    }

    /// The wiki changed, so a page can have a new title, or it can be there again.
    pub(crate) fn forget_pages(&mut self) {
        let is_other = |card: &Card| match card {
            Card::Found(reference) => !matches!(reference.target, ReferenceTarget::Page { .. }),
            Card::Missing => false,
        };
        self.cards.retain(|_, card| is_other(card));
    }

    pub(crate) fn refresh(&mut self, editor: &Editor) {
        if self.organization.is_none() {
            self.found.clear();
            self.version = None;
            return;
        }
        let version = Some((editor.id(), editor.revision()));
        if self.version == version {
            return;
        }
        self.version = version;
        let text = editor.document().buffer().text();
        self.found = comment_numbers(&mut self.comments, &text)
            .into_iter()
            .map(|(range, number)| (Position::new(range.start)..Position::new(range.end), number))
            .collect();
    }

    pub(crate) fn marks(&self) -> impl Iterator<Item = Mark> + '_ {
        self.found.iter().map(|(range, _)| Mark {
            range: range.clone(),
            kind: MarkKind::Reference,
        })
    }

    pub(crate) fn at(&self, position: Position) -> Option<i64> {
        self.found
            .iter()
            .find(|(range, _)| range.start <= position && position < range.end)
            .map(|(_, number)| *number)
    }

    pub(crate) fn in_range(&self, range: &Range<usize>) -> Vec<i64> {
        let mut numbers = Vec::new();
        for (found, number) in &self.found {
            if range.contains(&found.start.offset()) && !numbers.contains(number) {
                numbers.push(*number);
            }
        }
        numbers
    }

    pub(crate) fn card(&self, number: i64) -> Option<&Card> {
        self.cards.get(&number)
    }

    pub(crate) fn fetch<M: Send + 'static>(
        &mut self,
        number: i64,
        organization: Option<Uuid>,
        connection: &Connection,
        done: impl Fn(i64, Result<Option<Reference>, Problem>) -> M + Send + 'static,
    ) -> Task<M> {
        let Some(organization) = organization else {
            return Task::none();
        };
        if self.cards.contains_key(&number) || !self.asked.insert(number) {
            return Task::none();
        }
        let found = look_up(connection.clone(), organization, number);
        Task::perform(found, move |result| done(number, result))
    }

    pub(crate) fn found(&mut self, number: i64, result: Result<Option<Reference>, Problem>) {
        self.asked.remove(&number);
        let card = match result {
            Ok(Some(reference)) => Card::Found(Box::new(reference)),
            Ok(None) => Card::Missing,
            Err(_) => return,
        };
        self.cards.insert(number, card);
    }
}

/// Nothing if the number does not exist for this person.
pub(crate) async fn look_up(
    connection: Connection,
    organization: Uuid,
    number: i64,
) -> Result<Option<Reference>, Problem> {
    let Connection { api, token, .. } = connection;
    match api.reference(&token, organization, number).await {
        Ok(reference) => Ok(Some(reference)),
        Err(ClientError::Refused { code, .. }) if code == "not_found" => Ok(None),
        Err(error) => Err(problem(error)),
    }
}

pub(crate) fn card_text(number: i64, card: &Card, today: Date, localizer: &Localizer) -> String {
    let Card::Found(reference) = card else {
        let mut args = FluentArgs::new();
        args.set("number", number);
        return localizer.format("reference-missing", &args);
    };
    let mut args = FluentArgs::new();
    args.set("number", number);
    let mut lines = Vec::new();
    match &reference.target {
        ReferenceTarget::Page { title, .. } => {
            lines.push(localizer.format("reference-page", &args));
            lines.push(title.clone());
        }
        ReferenceTarget::Ticket { ticket, path, .. } => {
            let state = match ticket.state {
                TicketState::Open => "reference-open",
                TicketState::Resolved => "reference-resolved",
            };
            args.set("state", localizer.text(state));
            lines.push(localizer.format("reference-ticket", &args));
            lines.push(format!("“{}” · {path}", short(&ticket.anchor.quote)));
            if let Some(first) = ticket.comments.first() {
                lines.push(format!("{}: {}", first.author_name, short(&first.text)));
            }
            if let Some(assignee) = &ticket.assignee {
                let mut args = FluentArgs::new();
                args.set("name", assignee.name.clone());
                lines.push(localizer.format("reference-assigned", &args));
            }
        }
        ReferenceTarget::Task { task, .. } => {
            let state = match task.state {
                TaskState::ToDo => "reference-to-do",
                TaskState::InProgress => "reference-in-progress",
                TaskState::Done => "reference-done",
            };
            args.set("state", localizer.text(state));
            lines.push(localizer.format("reference-task", &args));
            lines.push(task.title.clone());
            if let Some(due) = task.due_date {
                let mut args = FluentArgs::new();
                args.set("date", dates::day(localizer, due, today));
                lines.push(localizer.format("reference-due", &args));
            }
        }
    }
    if !reference.backlinks.is_empty() {
        let mut numbers: Vec<i64> = reference
            .backlinks
            .iter()
            .map(|link| link.ticket_number)
            .collect();
        numbers.dedup();
        let list = numbers
            .iter()
            .map(|number| format!("#{number}"))
            .collect::<Vec<_>>()
            .join(", ");
        let mut args = FluentArgs::new();
        args.set("tickets", list);
        lines.push(localizer.format("reference-mentioned", &args));
    }
    lines.join("\n")
}

fn short(text: &str) -> String {
    const SHORT: usize = 80;
    let mut short: String = text.chars().take(SHORT).collect();
    if text.chars().count() > SHORT {
        short.push('…');
    }
    short
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use jiff::civil::date;
    use presswork_api::{Anchor, Backlink, Comment, Member, Ticket};

    use super::*;

    fn ticket_reference(backlinks: Vec<Backlink>) -> Reference {
        Reference {
            number: 12,
            target: ReferenceTarget::Ticket {
                ticket: Box::new(Ticket {
                    id: Uuid::from_u128(1),
                    document_id: Uuid::from_u128(2),
                    anchor: Anchor {
                        start: vec![1],
                        end: vec![2],
                        quote: "fourtwelve".to_owned(),
                    },
                    state: TicketState::Open,
                    created_by: None,
                    created_at: Timestamp::UNIX_EPOCH,
                    updated_at: Timestamp::UNIX_EPOCH,
                    comments: vec![Comment {
                        id: Uuid::nil(),
                        author_id: None,
                        author_name: "Ann".to_owned(),
                        text: "Which number?".to_owned(),
                        created_at: Timestamp::UNIX_EPOCH,
                    }],
                    assignee: Some(Member {
                        id: Uuid::from_u128(3),
                        name: "Bob".to_owned(),
                    }),
                    number: 12,
                }),
                project_id: Uuid::from_u128(4),
                path: "chapters/one.typ".to_owned(),
            },
            backlinks,
            mentions: Vec::new(),
        }
    }

    fn backlink(number: i64) -> Backlink {
        Backlink {
            ticket_id: Uuid::from_u128(9),
            ticket_number: number,
            document_id: Uuid::from_u128(2),
            project_id: Uuid::from_u128(4),
            path: "chapters/one.typ".to_owned(),
            author_name: "Cleo".to_owned(),
            excerpt: "See #12.".to_owned(),
            created_at: Timestamp::UNIX_EPOCH,
        }
    }

    #[test]
    fn each_text_of_the_cards_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn only_numbers_in_typst_comments_are_links() {
        let text = "#set page(width: 10cm) // #12\nText #4 and \"#5\"\n/* see #7 */";

        let found: Vec<(&str, i64)> = comment_numbers(&mut Comments::default(), text)
            .into_iter()
            .map(|(range, number)| (&text[range], number))
            .collect();

        assert_eq!(found, [("#12", 12), ("#7", 7)]);
    }

    #[test]
    fn the_links_follow_the_editor_and_need_an_organization() {
        let mut links = NumberLinks::default();
        let editor = Editor::new("Text // #12\n");
        links.refresh(&editor);
        assert_eq!(links.at(Position::new(9)), None);

        links.set_organization(Some(Uuid::from_u128(1)));
        links.refresh(&editor);

        assert_eq!(links.at(Position::new(8)), Some(12));
        assert_eq!(links.at(Position::new(10)), Some(12));
        assert_eq!(links.at(Position::new(11)), None);
        assert_eq!(links.marks().count(), 1);
    }

    #[test]
    fn a_ticket_card_tells_the_state_the_text_the_assignee_and_the_mentions() {
        let localizer = Localizer::english();
        let card = Card::Found(Box::new(ticket_reference(vec![
            backlink(14),
            backlink(14),
            backlink(20),
        ])));

        assert_eq!(
            card_text(12, &card, date(2026, 12, 21), &localizer),
            "#12 · Ticket · Open\n“fourtwelve” · chapters/one.typ\nAnn: Which number?\nAssigned to Bob\nMentioned in #14, #20"
        );
        assert_eq!(
            card_text(99, &Card::Missing, date(2026, 12, 21), &localizer),
            "#99 is not a ticket, a task, or a page of this organization."
        );
    }

    #[test]
    fn a_task_card_tells_the_state_the_title_and_the_due_date() {
        let localizer = Localizer::english();
        let card = Card::Found(Box::new(Reference {
            number: 7,
            target: ReferenceTarget::Task {
                task: Box::new(presswork_api::Task {
                    id: Uuid::from_u128(5),
                    project_id: Uuid::from_u128(4),
                    title: "Proof the cover".to_owned(),
                    description: String::new(),
                    state: TaskState::InProgress,
                    assignee_id: None,
                    due_date: Some(date(2026, 12, 1)),
                    created_by: None,
                    created_at: Timestamp::UNIX_EPOCH,
                    updated_at: Timestamp::UNIX_EPOCH,
                    number: 7,
                    comment_count: 0,
                    checklist: Some(Vec::new()),
                }),
                project_name: "Field Notes".to_owned(),
            },
            backlinks: Vec::new(),
            mentions: Vec::new(),
        }));

        assert_eq!(
            card_text(7, &card, date(2026, 12, 21), &localizer),
            "#7 · Task · In progress\nProof the cover\nDue December 1"
        );
    }

    #[test]
    fn a_change_of_the_wiki_forgets_the_pages_and_the_missing_numbers() {
        let mut links = NumberLinks::default();
        links.set_organization(Some(Uuid::from_u128(1)));
        let page = Reference {
            number: 7,
            target: ReferenceTarget::Page {
                page: Uuid::from_u128(7),
                title: "House style".to_owned(),
            },
            backlinks: Vec::new(),
            mentions: Vec::new(),
        };
        links.found(7, Ok(Some(page)));
        links.found(8, Ok(None));
        links.found(12, Ok(Some(ticket_reference(Vec::new()))));

        links.forget_pages();

        assert!(links.card(7).is_none());
        assert!(links.card(8).is_none());
        assert!(links.card(12).is_some());
    }

    #[test]
    fn a_missing_number_is_kept_and_a_failed_lookup_is_asked_again() {
        let mut links = NumberLinks::default();
        links.set_organization(Some(Uuid::from_u128(1)));

        links.found(5, Ok(None));
        links.found(6, Err(Problem::Refused("No.".to_owned())));

        assert!(matches!(links.card(5), Some(Card::Missing)));
        assert!(links.card(6).is_none());
        links.found(12, Ok(Some(ticket_reference(Vec::new()))));
        assert!(matches!(links.card(12), Some(Card::Found(_))));
        links.set_organization(Some(Uuid::from_u128(2)));
        assert!(links.card(12).is_none());
    }
}
