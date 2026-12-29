use iced::alignment::Vertical;
use iced::widget::{button, column, container, rich_text, row, span};
use iced::{Element, Fill, Font, Task};
use presswork_api::{Quotation, QuotationCheck, QuotationState};
use presswork_library::{Piece, differences, page_citation};
use presswork_typst::{QuotedText, SourceRange};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{scrollable, small_button};
use presswork_ui::{font, font_size, line_height, size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::library_list::{hint, quiet_item};
use crate::server_dialog::{Connection, Problem, problem};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 22] = [
    "library-quotations",
    "quotations-check-again",
    "quotations-checking",
    "quotations-empty",
    "quotations-select",
    "quotations-count",
    "quotation-correct",
    "quotation-other-words",
    "quotation-other-page",
    "quotation-not-found",
    "quotation-no-text",
    "quotation-correct-detail",
    "quotation-other-words-detail",
    "quotation-other-page-detail",
    "quotation-not-found-detail",
    "quotation-no-text-detail",
    "quotation-in-document",
    "quotation-on-page",
    "quotation-go",
    "quotation-read",
    "quotation-use-page",
    "quotation-changed",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Check,
    Checked(u64, Result<Vec<QuotationCheck>, Problem>),
    Select(usize),
    Go(usize),
    Read(usize),
    UsePage(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NewCitation {
    pub(crate) source: SourceRange,
    pub(crate) old: String,
    pub(crate) new: String,
}

#[derive(Debug)]
struct Item {
    quotation: QuotedText,
    check: QuotationCheck,
    pieces: Vec<Piece>,
}

impl Item {
    fn new(quotation: QuotedText, check: QuotationCheck) -> Self {
        let pieces = check
            .text
            .as_deref()
            .map_or_else(Vec::new, |text| differences(&quotation.text, text));
        Self {
            quotation,
            check,
            pieces,
        }
    }

    fn citation_text(&self) -> String {
        let key = &self.quotation.key;
        self.quotation
            .citation
            .as_ref()
            .map_or_else(|| format!("@{key}"), |page| format!("@{key}[{page}]"))
    }

    fn can_change(&self) -> bool {
        self.check.state == QuotationState::OtherPage
            && self.quotation.citation_text.starts_with('@')
    }
}

#[derive(Debug, Default)]
pub(crate) struct Quotations {
    run: u64,
    sent: Option<Vec<QuotedText>>,
    items: Option<Vec<Item>>,
    asked: Vec<QuotedText>,
    selected: Option<usize>,
}

impl Quotations {
    pub(crate) fn check(
        &mut self,
        quotations: Vec<QuotedText>,
        organization: Uuid,
        connection: &Connection,
    ) -> Task<Message> {
        self.run += 1;
        self.asked.clone_from(&quotations);
        if quotations.is_empty() {
            self.sent = None;
            self.items = Some(Vec::new());
            return Task::none();
        }
        let asked: Vec<Quotation> = quotations
            .iter()
            .map(|quotation| Quotation {
                key: quotation.key.clone(),
                citation: quotation.citation.clone(),
                text: quotation.text.clone(),
            })
            .collect();
        self.sent = Some(quotations);
        let run = self.run;
        let Connection { api, token, .. } = connection.clone();
        Task::perform(
            async move {
                api.check_quotations(&token, organization, &asked)
                    .await
                    .map_err(problem)
            },
            move |result| Message::Checked(run, result),
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Option<Problem> {
        match message {
            Message::Checked(run, result) if run == self.run => {
                let sent = self.sent.take().unwrap_or_default();
                match result {
                    Ok(checks) => {
                        let mut items: Vec<Item> = sent
                            .into_iter()
                            .zip(checks)
                            .map(|(quotation, check)| Item::new(quotation, check))
                            .collect();
                        items.sort_by_key(|item| item.check.state == QuotationState::Correct);
                        self.items = Some(items);
                    }
                    Err(problem) => {
                        self.asked.clear();
                        return Some(problem);
                    }
                }
            }
            Message::Select(place) => self.selected = Some(place),
            Message::Checked(..)
            | Message::Check
            | Message::Go(_)
            | Message::Read(_)
            | Message::UsePage(_) => {}
        }
        None
    }

    pub(crate) fn has(&self, quotations: &[QuotedText]) -> bool {
        (self.items.is_some() || self.is_checking()) && self.asked == quotations
    }

    #[cfg(test)]
    pub(crate) fn run(&self) -> u64 {
        self.run
    }

    pub(crate) fn step(&self, by: isize) -> Option<usize> {
        let last = self.items.as_ref()?.len().checked_sub(1)?;
        Some(match self.selected() {
            Some(place) => place.saturating_add_signed(by).min(last),
            None => 0,
        })
    }

    pub(crate) fn is_checking(&self) -> bool {
        self.sent.is_some()
    }

    fn item(&self, place: usize) -> Option<&Item> {
        self.items.as_ref()?.get(place)
    }

    pub(crate) fn selected(&self) -> Option<usize> {
        self.selected.filter(|place| self.item(*place).is_some())
    }

    pub(crate) fn source(&self, place: usize) -> Option<SourceRange> {
        Some(self.item(place)?.quotation.source.clone())
    }

    pub(crate) fn page(&self, place: usize) -> Option<(Uuid, u32)> {
        let check = &self.item(place)?.check;
        check.edition_id.zip(check.page)
    }

    pub(crate) fn new_citation(&self, place: usize) -> Option<NewCitation> {
        let item = self.item(place).filter(|item| item.can_change())?;
        let label = item.check.label.as_deref()?;
        let key = &item.quotation.key;
        let page = page_citation(item.quotation.citation.as_deref(), label);
        Some(NewCitation {
            source: item.quotation.citation_source.clone(),
            old: item.quotation.citation_text.clone(),
            new: format!("@{key}[{page}]"),
        })
    }

    pub(crate) fn count_text(&self, localizer: &Localizer) -> Option<String> {
        let items = self.items.as_ref().filter(|items| !items.is_empty())?;
        let problems = items
            .iter()
            .filter(|item| item.check.state != QuotationState::Correct)
            .count();
        let mut args = FluentArgs::new();
        args.set("problems", problems);
        args.set("all", items.len());
        Some(localizer.format("quotations-count", &args))
    }

    pub(crate) fn list<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let words = match &self.items {
            None if self.is_checking() => "quotations-checking",
            Some(items) if !items.is_empty() => {
                let rows = items.iter().enumerate().map(|(place, item)| {
                    item_row(place, item, self.selected == Some(place), localizer)
                });
                return scrollable(column(rows).spacing(gap::XXS).width(Fill))
                    .height(Fill)
                    .into();
            }
            _ => "quotations-empty",
        };
        hint(Icon::TextQuote, localizer.text(words), Tone::Neutral, None)
    }

    pub(crate) fn details<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let Some((place, item)) = self
            .selected
            .and_then(|place| Some((place, self.item(place)?)))
        else {
            let words = localizer.text("quotations-select");
            return hint(Icon::TextQuote, words, Tone::Neutral, None);
        };
        let page = item.check.label.clone();
        let mut args = FluentArgs::new();
        args.set("page", page.clone().unwrap_or_default());
        let look = look(item.check.state);
        let mut content = column![
            row![
                icon(look.symbol).style(style::tone(look.tone)),
                text(localizer.text(look.title))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::LARGE)
                    .line_height(line_height::LARGE),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center),
            text(localizer.format(look.detail, &args)),
            passage(
                localizer.text("quotation-in-document"),
                words_of(item, true)
            ),
        ]
        .spacing(gap::M);
        if !item.pieces.is_empty() {
            content = content.push(passage(
                localizer.format("quotation-on-page", &args),
                words_of(item, false),
            ));
        }
        let read = self.page(place).map(|_| {
            small_button(localizer.format("quotation-read", &args), style::secondary)
                .on_press(Message::Read(place))
        });
        let change = self.new_citation(place).map(|_| {
            small_button(
                localizer.format("quotation-use-page", &args),
                style::primary,
            )
            .on_press(Message::UsePage(place))
        });
        let actions = row![
            small_button(localizer.text("quotation-go"), style::secondary)
                .on_press(Message::Go(place)),
        ]
        .push(read)
        .push(change)
        .spacing(gap::S);
        scrollable(container(content.push(actions)).padding(gap::M).width(Fill))
            .height(Fill)
            .into()
    }
}

pub(crate) fn problem_sentence(check: &QuotationCheck, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("page", check.label.clone().unwrap_or_default());
    localizer.format(look(check.state).detail, &args)
}

struct Look {
    symbol: Icon,
    tone: Tone,
    title: &'static str,
    detail: &'static str,
}

fn look(state: QuotationState) -> Look {
    let (symbol, tone, title, detail) = match state {
        QuotationState::Correct => (
            Icon::CircleCheck,
            Tone::Success,
            "quotation-correct",
            "quotation-correct-detail",
        ),
        QuotationState::OtherWords => (
            Icon::TriangleAlert,
            Tone::Warning,
            "quotation-other-words",
            "quotation-other-words-detail",
        ),
        QuotationState::OtherPage => (
            Icon::TriangleAlert,
            Tone::Warning,
            "quotation-other-page",
            "quotation-other-page-detail",
        ),
        QuotationState::NotFound => (
            Icon::CircleX,
            Tone::Danger,
            "quotation-not-found",
            "quotation-not-found-detail",
        ),
        QuotationState::NoText => (
            Icon::FileX,
            Tone::Neutral,
            "quotation-no-text",
            "quotation-no-text-detail",
        ),
    };
    Look {
        symbol,
        tone,
        title,
        detail,
    }
}

fn item_row<'a>(
    place: usize,
    item: &'a Item,
    selected: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let look = look(item.check.state);
    let about = format!("{} · {}", localizer.text(look.title), item.citation_text());
    let words = column![
        line(item.quotation.text.as_str()).width(Fill),
        line(about)
            .size(font_size::SMALL)
            .style(style::muted)
            .width(Fill),
    ]
    .spacing(gap::XXS);
    button(
        row![
            icon(look.symbol)
                .size(size::ICON_SMALL)
                .style(style::tone(look.tone)),
            words,
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
    )
    .width(Fill)
    .padding([gap::XS, gap::S])
    .style(quiet_item(selected))
    .on_press(Message::Select(place))
    .into()
}

fn passage(
    title: String,
    words: Vec<iced::widget::text::Span<'_, (), Font>>,
) -> Element<'_, Message> {
    column![
        text(title).size(font_size::SMALL).style(style::muted),
        rich_text(words).width(Fill),
    ]
    .spacing(gap::XS)
    .into()
}

fn words_of(item: &Item, quoted: bool) -> Vec<iced::widget::text::Span<'_, (), Font>> {
    if item.pieces.is_empty() {
        return vec![span(item.quotation.text.as_str())];
    }
    let mut words = Vec::new();
    for piece in &item.pieces {
        let (piece, changed) = match piece {
            Piece::Same(text) => (text, false),
            Piece::Quoted(text) if quoted => (text, true),
            Piece::Printed(text) if !quoted => (text, true),
            Piece::Quoted(_) | Piece::Printed(_) => continue,
        };
        if !words.is_empty() {
            words.push(span(" "));
        }
        let words_of_piece = span(piece.as_str());
        words.push(if changed {
            words_of_piece.font(font::UI_SEMIBOLD).underline(true)
        } else {
            words_of_piece
        });
    }
    words
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    const EDITION: Uuid = Uuid::from_u128(5);

    fn quotation(text: &str, citation: Option<&str>) -> QuotedText {
        QuotedText {
            key: "field-notes".to_owned(),
            citation: citation.map(str::to_owned),
            text: text.to_owned(),
            source: SourceRange::Main(4..20),
            citation_text: citation.map_or_else(
                || "@field-notes".to_owned(),
                |page| format!("@field-notes[{page}]"),
            ),
            citation_source: SourceRange::Main(21..39),
        }
    }

    fn check(state: QuotationState, page: Option<u32>, text: Option<&str>) -> QuotationCheck {
        QuotationCheck {
            state,
            edition_id: Some(EDITION),
            page,
            label: page.map(|page| page.to_string()),
            text: text.map(str::to_owned),
        }
    }

    fn checked() -> Quotations {
        let mut quotations = Quotations {
            run: 1,
            sent: Some(vec![
                quotation("Good books start with good paper", Some("p. 1")),
                quotation("The ink should dry", Some("p. 2")),
                quotation("Clean the type", Some("S. 1")),
                quotation("Nobody wrote this", None),
            ]),
            ..Quotations::default()
        };
        let checks = vec![
            check(QuotationState::Correct, Some(1), None),
            check(
                QuotationState::OtherWords,
                Some(2),
                Some("The ink must dry"),
            ),
            check(QuotationState::OtherPage, Some(3), None),
            check(QuotationState::NotFound, None, None),
        ];
        assert!(quotations.is_checking());
        assert!(quotations.update(Message::Checked(1, Ok(checks))).is_none());
        quotations
    }

    fn shows(quotations: &Quotations, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(quotations.list(&localizer)).find(words).is_ok()
            || simulator(quotations.details(&localizer))
                .find(words)
                .is_ok()
    }

    fn clicks(quotations: &Quotations, label: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(quotations.details(&localizer));
        ui.click(label).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn each_text_of_the_quotations_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_quotations_with_problems_come_first() {
        let quotations = checked();

        let texts: Vec<&str> = quotations
            .items
            .iter()
            .flatten()
            .map(|item| item.quotation.text.as_str())
            .collect();

        assert_eq!(
            texts,
            [
                "The ink should dry",
                "Clean the type",
                "Nobody wrote this",
                "Good books start with good paper",
            ]
        );
        assert_eq!(
            quotations.count_text(&Localizer::english()).as_deref(),
            Some("3 of 4 need a check")
        );
        assert!(shows(&quotations, "Different words · @field-notes[p. 2]"));
        assert!(shows(&quotations, "Not found · @field-notes"));
    }

    #[test]
    fn resting_on_a_cut_quotation_shows_all_its_words() {
        let mut quotations = checked();
        let _ = quotations.update(Message::Select(0));
        let localizer = Localizer::english();
        let shows_more = |width: f32| {
            let mut ui = iced_test::Simulator::with_size(
                iced::Settings::default(),
                (width, 300.0),
                quotations.list(&localizer),
            );
            let words = ui.find("The ink should dry").unwrap().bounds();
            let folder = tempfile::tempdir().unwrap();
            let picture = folder.path().join("list");
            let theme = presswork_ui::theme::light();
            let _ = ui.snapshot(&theme).unwrap();
            ui.snapshot(&theme).unwrap().matches_hash(&picture).unwrap();
            let moved = iced::Event::Mouse(iced::mouse::Event::CursorMoved {
                position: words.center(),
            });

            ui.point_at(words.center());
            let _ = ui.simulate([moved.clone()]);
            std::thread::sleep(std::time::Duration::from_millis(600));
            let _ = ui.simulate([moved]);
            !ui.snapshot(&theme).unwrap().matches_hash(&picture).unwrap()
        };

        assert!(shows_more(120.0));
        assert!(!shows_more(600.0));
    }

    #[test]
    fn a_selected_quotation_shows_its_result_and_its_actions() {
        let mut quotations = checked();
        assert!(shows(
            &quotations,
            "Select a quotation to compare it with the page."
        ));

        let _ = quotations.update(Message::Select(0));

        assert_eq!(quotations.selected(), Some(0));
        assert!(shows(&quotations, "Some words are different on page 2."));
        assert_eq!(quotations.page(0), Some((EDITION, 2)));
        assert!(matches!(
            clicks(&quotations, "Go to the text").as_slice(),
            [Message::Go(0)]
        ));
        assert!(matches!(
            clicks(&quotations, "Read page 2").as_slice(),
            [Message::Read(0)]
        ));
        assert!(!shows(&quotations, "Use page 2"));
    }

    #[test]
    fn a_different_page_can_go_into_the_citation() {
        let mut quotations = checked();
        let _ = quotations.update(Message::Select(1));

        assert!(matches!(
            clicks(&quotations, "Use page 3").as_slice(),
            [Message::UsePage(1)]
        ));
        assert_eq!(
            quotations.new_citation(1),
            Some(NewCitation {
                source: SourceRange::Main(21..39),
                old: "@field-notes[S. 1]".to_owned(),
                new: "@field-notes[S. 3]".to_owned(),
            })
        );
        assert_eq!(quotations.new_citation(0), None);
        assert_eq!(quotations.new_citation(9), None);
    }

    #[test]
    fn the_keys_step_through_the_quotations() {
        let mut quotations = checked();
        assert_eq!(quotations.step(1), Some(0));

        let _ = quotations.update(Message::Select(2));
        assert_eq!(quotations.step(1), Some(3));
        assert_eq!(quotations.step(9), Some(3));
        assert_eq!(quotations.step(-9), Some(0));
        assert_eq!(Quotations::default().step(1), None);
    }

    #[test]
    fn an_old_answer_does_not_replace_a_new_check() {
        let mut quotations = checked();
        quotations.run = 2;

        let _ = quotations.update(Message::Checked(1, Ok(Vec::new())));
        assert_eq!(quotations.items.as_ref().map(Vec::len), Some(4));

        quotations.sent = Some(vec![quotation("Paper", None)]);
        let problem = quotations.update(Message::Checked(2, Err(Problem::Unreachable)));
        assert_eq!(problem, Some(Problem::Unreachable));
        assert!(!quotations.is_checking());
    }
}
