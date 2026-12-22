use std::collections::HashMap;
use std::ops::Range;
use std::path::Path;
use std::time::Duration;

use iced::Task;
use presswork_api::{Quotation, QuotationCheck, QuotationState};
use presswork_library::page_citation;
use presswork_typst::{QuotedText, SourceRange};
use uuid::Uuid;

use crate::i18n::Localizer;
use crate::proofreading::{Correction, Revisions};
use crate::quotation_view::problem_sentence;
use crate::server_dialog::{Connection, Problem, problem};

const PAUSE: Duration = Duration::from_millis(1500);
const MOST_ASKED: usize = 500;
const LONGEST: usize = 10_000;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Quoted {
    key: String,
    citation: Option<String>,
    text: String,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Ask(u64),
    Checked(Vec<Quoted>, Result<Vec<QuotationCheck>, Problem>),
}

#[derive(Debug)]
struct Place {
    source: SourceRange,
    quoted: Quoted,
    citation: SourceRange,
    can_change: bool,
}

#[derive(Debug, Default)]
pub(crate) struct QuoteMarks {
    places: Vec<Place>,
    revisions: Revisions,
    known: HashMap<Quoted, QuotationCheck>,
    run: u64,
}

impl QuoteMarks {
    pub(crate) fn forget(&mut self) {
        self.known.clear();
    }

    pub(crate) fn follow(
        &mut self,
        quotations: Vec<QuotedText>,
        revisions: Revisions,
    ) -> Task<Message> {
        self.places = quotations
            .into_iter()
            .map(|quotation| Place {
                source: quotation.source,
                can_change: quotation.citation_text.starts_with('@'),
                citation: quotation.citation_source,
                quoted: Quoted {
                    key: quotation.key,
                    citation: quotation.citation,
                    text: quotation.text,
                },
            })
            .collect();
        self.revisions = revisions;
        self.run += 1;
        if self.unknown().is_empty() {
            return Task::none();
        }
        let run = self.run;
        Task::perform(async { tokio::time::sleep(PAUSE).await }, move |()| {
            Message::Ask(run)
        })
    }

    pub(crate) fn unknown(&self) -> Vec<Quoted> {
        let mut unknown: Vec<Quoted> = Vec::new();
        for Place { quoted, .. } in &self.places {
            let is_new = !self.known.contains_key(quoted) && !unknown.contains(quoted);
            if is_new && quoted.text.chars().count() <= LONGEST {
                unknown.push(quoted.clone());
            }
            if unknown.len() == MOST_ASKED {
                break;
            }
        }
        unknown
    }

    pub(crate) fn update(
        &mut self,
        message: Message,
        organization: Uuid,
        connection: &Connection,
    ) -> Task<Message> {
        match message {
            Message::Ask(run) if run == self.run => self.ask(organization, connection),
            Message::Ask(_) => Task::none(),
            Message::Checked(asked, Ok(checks)) => {
                let places = &self.places;
                self.known
                    .retain(|quoted, _| places.iter().any(|place| place.quoted == *quoted));
                self.known.extend(asked.into_iter().zip(checks));
                Task::none()
            }
            Message::Checked(_, Err(problem)) => {
                tracing::debug!(?problem, "The server did not check the quotations");
                Task::none()
            }
        }
    }

    fn ask(&self, organization: Uuid, connection: &Connection) -> Task<Message> {
        let asked = self.unknown();
        if asked.is_empty() {
            return Task::none();
        }
        let quotations: Vec<Quotation> = asked
            .iter()
            .map(|quoted| Quotation {
                key: quoted.key.clone(),
                citation: quoted.citation.clone(),
                text: quoted.text.clone(),
            })
            .collect();
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                api.check_quotations(&token, organization, &quotations)
                    .await
                    .map_err(problem)
            },
            move |result| Message::Checked(asked.clone(), result),
        )
    }

    fn wrong(
        &self,
        file: Option<&Path>,
        revision: u64,
    ) -> impl Iterator<Item = (Range<usize>, &Place, &QuotationCheck)> {
        let is_current = self.revisions.of(file) == Some(revision);
        self.places
            .iter()
            .filter(move |_| is_current)
            .filter_map(move |place| {
                let range = range_in(&place.source, file)?;
                Some((range, place, self.problem(place)?))
            })
    }

    fn problem(&self, place: &Place) -> Option<&QuotationCheck> {
        self.known.get(&place.quoted).filter(|check| {
            !matches!(
                check.state,
                QuotationState::Correct | QuotationState::NoText
            )
        })
    }

    pub(crate) fn count(&self) -> usize {
        self.places
            .iter()
            .filter(|place| self.problem(place).is_some())
            .count()
    }

    pub(crate) fn ranges(&self, file: Option<&Path>, revision: u64) -> Vec<Range<usize>> {
        self.wrong(file, revision)
            .map(|(range, ..)| range)
            .collect()
    }

    pub(crate) fn tooltip(
        &self,
        localizer: &Localizer,
        file: Option<&Path>,
        revision: u64,
        offset: usize,
    ) -> Option<String> {
        self.wrong(file, revision)
            .find(|(range, ..)| range.contains(&offset))
            .map(|(.., check)| problem_sentence(check, localizer))
    }

    pub(crate) fn correction(
        &self,
        file: Option<&Path>,
        revision: u64,
        offset: usize,
    ) -> Option<Correction> {
        self.wrong(file, revision)
            .find_map(|(range, place, check)| {
                let citation = range_in(&place.citation, file)?;
                let is_here = |range: &Range<usize>| range.start <= offset && offset <= range.end;
                let can_change = place.can_change && check.state == QuotationState::OtherPage;
                if !can_change || !(is_here(&range) || is_here(&citation)) {
                    return None;
                }
                let page = page_citation(place.quoted.citation.as_deref(), check.label.as_deref()?);
                Some(Correction::Replacement {
                    range: citation,
                    text: format!("@{}[{page}]", place.quoted.key),
                })
            })
    }
}

fn range_in(source: &SourceRange, file: Option<&Path>) -> Option<Range<usize>> {
    match (source, file) {
        (SourceRange::Main(range), None) => Some(range.clone()),
        (SourceRange::File(path, range), Some(file)) if path == file => Some(range.clone()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use presswork_client::Api;
    use serde_json::json;

    use super::*;
    use crate::testing::{Route, run_task, serve};

    const PRESS: Uuid = Uuid::from_u128(1);

    fn connection_to(address: &str) -> Connection {
        Connection {
            api: Api::new(address).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }
    }

    fn connection() -> Connection {
        connection_to("https://press.example.com")
    }

    fn quotation(text: &str, source: SourceRange) -> QuotedText {
        QuotedText {
            key: "field-notes".to_owned(),
            citation: Some("p. 1".to_owned()),
            text: text.to_owned(),
            source: source.clone(),
            citation_text: "@field-notes[p. 1]".to_owned(),
            citation_source: source,
        }
    }

    fn check(state: QuotationState, label: &str) -> QuotationCheck {
        QuotationCheck {
            state,
            edition_id: None,
            page: None,
            label: Some(label.to_owned()),
            text: None,
        }
    }

    fn starts(marks: &QuoteMarks, file: Option<&Path>, revision: u64) -> Vec<usize> {
        let ranges = marks.ranges(file, revision);
        ranges.iter().map(|range| range.start).collect()
    }

    fn revisions() -> Revisions {
        Revisions {
            main: 7,
            files: vec![(PathBuf::from("two.typ"), 3)],
        }
    }

    fn followed() -> QuoteMarks {
        let mut marks = QuoteMarks::default();
        let quotations = vec![
            quotation("Good", SourceRange::Main(0..4)),
            quotation("Bad", SourceRange::Main(10..13)),
            quotation("Bad", SourceRange::File(PathBuf::from("two.typ"), 5..8)),
        ];
        let _ = marks.follow(quotations, revisions());
        marks
    }

    fn answer(marks: &mut QuoteMarks) {
        let asked = marks.unknown();
        assert_eq!(asked.len(), 2);
        let checks = vec![
            check(QuotationState::Correct, "1"),
            check(QuotationState::OtherPage, "2"),
        ];
        let _ = marks.update(Message::Checked(asked, Ok(checks)), PRESS, &connection());
    }

    #[test]
    fn a_wrong_quotation_has_a_mark_in_each_file() {
        let mut marks = followed();
        assert_eq!(starts(&marks, None, 7), Vec::<usize>::new());

        answer(&mut marks);

        assert_eq!(starts(&marks, None, 7), vec![10_usize]);
        assert_eq!(marks.count(), 2);
        assert_eq!(starts(&marks, Some(Path::new("two.typ")), 3), vec![5_usize]);
        assert_eq!(
            starts(&marks, Some(Path::new("one.typ")), 3),
            Vec::<usize>::new()
        );
        let localizer = Localizer::english();
        assert_eq!(
            marks.tooltip(&localizer, None, 7, 11).as_deref(),
            Some("The words are on page 2, not on the cited page.")
        );
        assert_eq!(marks.tooltip(&localizer, None, 7, 1), None);
    }

    #[test]
    fn a_changed_text_has_no_marks_until_the_next_compilation() {
        let mut marks = followed();
        answer(&mut marks);

        assert_eq!(starts(&marks, None, 8), Vec::<usize>::new());
        let moved = vec![quotation("Bad", SourceRange::Main(20..23))];
        let _ = marks.follow(moved, Revisions::from(8));

        assert_eq!(starts(&marks, None, 8), vec![20_usize]);
        assert_eq!(marks.unknown(), []);
    }

    #[test]
    fn a_new_library_checks_all_quotations_again() {
        let mut marks = followed();
        answer(&mut marks);

        marks.forget();

        assert_eq!(starts(&marks, None, 7), Vec::<usize>::new());
        assert_eq!(marks.unknown().len(), 2);
    }

    #[test]
    fn an_old_question_and_a_failed_answer_change_nothing() {
        let mut marks = followed();
        let _ = marks.update(Message::Ask(0), PRESS, &connection());
        let failed = Message::Checked(marks.unknown(), Err(Problem::Unreachable));
        let _ = marks.update(failed, PRESS, &connection());

        assert_eq!(marks.unknown().len(), 2);
        let run = marks.run;
        let _ = marks.update(Message::Ask(run), PRESS, &connection());
        assert_eq!(starts(&marks, None, 7), Vec::<usize>::new());
    }

    #[test]
    fn the_server_compares_each_new_quotation_one_time() {
        let answer = json!([
            { "state": "correct", "edition_id": null, "page": 1, "label": "1", "text": null },
            { "state": "not_found", "edition_id": null, "page": null, "label": null, "text": null }
        ]);
        let request = format!("POST /api/v1/organizations/{PRESS}/library/quotations");
        let connection = connection_to(&serve(vec![Route::json(&request, &answer)]));
        let mut marks = followed();

        let mut waiting = run_task(marks.follow(
            vec![
                quotation("Good", SourceRange::Main(0..4)),
                quotation("Bad", SourceRange::Main(10..13)),
            ],
            revisions(),
        ));
        while let Some(message) = waiting.pop() {
            waiting.extend(run_task(marks.update(message, PRESS, &connection)));
        }

        assert_eq!(starts(&marks, None, 7), vec![10_usize]);
        assert_eq!(marks.unknown(), []);
    }

    #[test]
    fn a_very_long_quotation_does_not_go_to_the_server() {
        let mut marks = QuoteMarks::default();
        let long = "word ".repeat(LONGEST);

        let _ = marks.follow(
            vec![quotation(&long, SourceRange::Main(0..4))],
            Revisions::from(1),
        );

        assert_eq!(marks.unknown(), []);
    }
}
