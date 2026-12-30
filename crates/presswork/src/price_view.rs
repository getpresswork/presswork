use iced::alignment::Vertical;
use iced::widget::{column, container, row, rule, space};
use iced::{Element, Fill};
use jiff::Timestamp;
use jiff::civil::{Date, date};
use jiff::tz::TimeZone;
use presswork_api::{MAX_REASON_CHARACTERS, Permission, PermissionState};
use presswork_i18n::{dates, numbers};
use presswork_price::{Binding, Book, CHECKED, Currency, Ink, Printer, Refusal, sides};
use presswork_project::Publication;
use presswork_ui::control::WithKeys as _;
use presswork_ui::skeleton::skeleton;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{pick_list, small_button, text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::admin_panel::Choice;
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Problem, problem_text};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 25] = [
    "price-title",
    "price-paperback",
    "price-hardcover",
    "price-black",
    "price-standard-color",
    "price-premium-color",
    "price-us-dollar",
    "price-euro",
    "price-pound-sterling",
    "price-canadian-dollar",
    "price-australian-dollar",
    "price-no-kind",
    "price-no-size",
    "price-few-pages",
    "price-many-pages",
    "price-no-currency",
    "price-no-pages",
    "price-needs-engine",
    "price-basis",
    "price-until",
    "price-locked",
    "price-reason",
    "price-ask",
    "price-asked",
    "price-old-server",
];

/// What the printed copy is. The manifest keeps it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Edition {
    pub(crate) binding: Binding,
    pub(crate) ink: Ink,
    pub(crate) currency: Currency,
}

impl Edition {
    pub(crate) fn of(publication: &Publication) -> Self {
        Self {
            binding: Binding::parse(&publication.binding).unwrap_or_default(),
            ink: Ink::parse(&publication.ink).unwrap_or_default(),
            currency: Currency::parse(&publication.currency).unwrap_or_default(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Binding(Binding),
    Ink(Ink),
    Currency(Currency),
    Reason(String),
    Ask,
    Loaded(Uuid, Result<PermissionState, Problem>),
}

#[derive(Debug, Clone, PartialEq)]
enum Access {
    Loading,
    Known(PermissionState),
    OldServer,
    Failed(Problem),
}

/// The pages of the book, in millimeters.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pages {
    pub(crate) count: usize,
    pub(crate) width: f64,
    pub(crate) height: f64,
}

#[derive(Debug, Default)]
pub(crate) struct PriceView {
    /// What the server permits in this project to a person who is no administrator.
    access: Option<(Uuid, Access)>,
    reason: String,
    trouble: Option<String>,
}

impl PriceView {
    /// The amounts stay in the view while the answer of the server is on its way.
    pub(crate) fn load(&mut self, project: Uuid) {
        if self.access(project).is_none() {
            self.access = Some((project, Access::Loading));
        }
    }

    pub(crate) fn loaded(&mut self, project: Uuid, result: Result<PermissionState, Problem>) {
        let access = match result {
            Ok(state) => {
                self.reason.clear();
                Access::Known(state)
            }
            Err(Problem::Status(404 | 405)) => Access::OldServer,
            Err(problem) => Access::Failed(problem),
        };
        self.access = Some((project, access));
    }

    pub(crate) fn permits(&self, project: Uuid, now: Timestamp) -> bool {
        matches!(
            self.access(project),
            Some(Access::Known(state))
                if state.allowed && state.until.is_none_or(|until| until > now)
        )
    }

    fn access(&self, project: Uuid) -> Option<&Access> {
        self.access
            .as_ref()
            .filter(|(known, _)| *known == project)
            .map(|(_, access)| access)
    }

    pub(crate) fn write_reason(&mut self, reason: String) {
        if reason.chars().count() <= MAX_REASON_CHARACTERS {
            self.reason = reason;
        }
    }

    pub(crate) fn reason(&self) -> &str {
        &self.reason
    }

    pub(crate) fn set_trouble(&mut self, trouble: Option<String>) {
        self.trouble = trouble;
    }

    pub(crate) fn view<'a>(
        &self,
        edition: Edition,
        pages: Result<Pages, &'static str>,
        project: Option<Uuid>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let choices = row![
            pick(
                Binding::ALL.map(|value| (value, binding_id(value))),
                edition.binding,
                Message::Binding,
                localizer,
            ),
            pick(
                Ink::ALL.map(|value| (value, ink_id(value))),
                edition.ink,
                Message::Ink,
                localizer,
            ),
            pick(
                Currency::ALL.map(|value| (value, currency_id(value))),
                edition.currency,
                Message::Currency,
                localizer,
            ),
        ]
        .spacing(gap::S);
        let rows = Printer::ALL.map(|printer| {
            column![
                rule::horizontal(1).style(style::hairline),
                price(printer, edition, pages, localizer),
            ]
            .spacing(gap::S)
            .into()
        });
        let until = project
            .and_then(|project| self.access(project))
            .and_then(|access| match access {
                Access::Known(state) => state.until,
                _ => None,
            })
            .map(|until| until_text(until, localizer));
        column![title(localizer), choices]
            .push(self.trouble.clone().map(|words| small(words, Tone::Danger)))
            .push(column(rows).spacing(gap::S))
            .push(muted(basis(pages, localizer)))
            .push(until.map(muted))
            .spacing(gap::M)
            .width(Fill)
            .into()
    }

    /// The section for a person who cannot see the price now.
    pub(crate) fn locked<'a>(&self, project: Uuid, localizer: &Localizer) -> Element<'a, Message> {
        let body: Element<'a, Message> = match self.access(project) {
            None | Some(Access::Loading) => skeleton(2).view(),
            Some(Access::OldServer) => muted(localizer.text("price-old-server")),
            Some(Access::Failed(problem)) => small(problem_text(problem, localizer), Tone::Danger),
            Some(Access::Known(state)) if state.requested => muted(localizer.text("price-asked")),
            Some(Access::Known(_)) => column![
                muted(localizer.text("price-locked")),
                row![
                    text_input(&localizer.text("price-reason"), &self.reason)
                        .on_input(Message::Reason)
                        .on_submit(Message::Ask)
                        .padding([gap::XS, gap::S])
                        .style(style::field),
                    small_button(localizer.text("price-ask"), style::secondary)
                        .on_press(Message::Ask),
                ]
                .spacing(gap::S)
                .align_y(Vertical::Center),
            ]
            .spacing(gap::S)
            .into(),
        };
        column![title(localizer), body]
            .spacing(gap::M)
            .width(Fill)
            .into()
    }
}

fn title<'a>(localizer: &Localizer) -> Element<'a, Message> {
    text(localizer.text("price-title"))
        .font(font::UI_SEMIBOLD)
        .size(font_size::TITLE)
        .line_height(line_height::TITLE)
        .into()
}

fn pick<'a, T: Copy + PartialEq + 'a, const N: usize>(
    values: [(T, &'static str); N],
    selected: T,
    message: impl Fn(T) -> Message + 'a,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let choices: Vec<Choice<T>> = values
        .into_iter()
        .map(|(value, id)| Choice {
            value,
            name: localizer.text(id),
        })
        .collect();
    let selected = choices
        .iter()
        .find(|choice| choice.value == selected)
        .cloned();
    pick_list(choices, selected, move |choice| message(choice.value))
        .padding([gap::XS, gap::S])
        .width(Fill)
        .style(style::choice)
        .menu_style(style::choices)
        .with_keys()
}

fn price<'a>(
    printer: Printer,
    edition: Edition,
    pages: Result<Pages, &'static str>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let cost = pages.map(|pages| {
        let book = Book {
            pages: pages.count,
            width: pages.width,
            height: pages.height,
            binding: edition.binding,
            ink: edition.ink,
        };
        (pages, printer.cost(&book, edition.currency))
    });
    let result: Element<'a, Message> = match cost {
        Err(_) => text("–").style(style::muted).into(),
        Ok((_, Ok(amount))) => text(numbers::money(localizer, amount, edition.currency.code()))
            .font(font::UI_SEMIBOLD)
            .into(),
        Ok((pages, Err(refusal))) => muted(refusal_text(refusal, pages.count, localizer)),
    };
    row![text(name(printer)), space::horizontal(), result]
        .spacing(gap::M)
        .align_y(Vertical::Center)
        .into()
}

fn name(printer: Printer) -> &'static str {
    match printer {
        Printer::Amazon => "Amazon KDP",
        Printer::Ingram => "IngramSpark",
        Printer::Lulu => "Lulu",
    }
}

fn refusal_text(refusal: Refusal, pages: usize, localizer: &Localizer) -> String {
    let id = match refusal {
        Refusal::Kind => "price-no-kind",
        Refusal::Size => "price-no-size",
        Refusal::Currency => "price-no-currency",
        Refusal::Pages { fewest, most } => {
            let (id, limit) = if pages < fewest {
                ("price-few-pages", fewest)
            } else {
                ("price-many-pages", most)
            };
            let mut args = FluentArgs::new();
            args.set("limit", limit);
            return localizer.format(id, &args);
        }
    };
    localizer.text(id)
}

/// What the amounts depend on, or the text with the reason why there are no amounts.
fn basis(pages: Result<Pages, &'static str>, localizer: &Localizer) -> String {
    let pages = match pages {
        Ok(pages) => pages,
        Err(reason) => return localizer.text(reason),
    };
    let (year, month, day) = CHECKED;
    let mut args = FluentArgs::new();
    args.set("pages", numbers::grouped(localizer, sides(pages.count)));
    args.set("width", format!("{:.0}", pages.width));
    args.set("height", format!("{:.0}", pages.height));
    args.set("date", day_with_year(date(year, month, day), localizer));
    localizer.format("price-basis", &args)
}

/// The rates can be old, so their date always has its year.
fn day_with_year(day: Date, localizer: &Localizer) -> String {
    dates::day(localizer, day, Date::MIN)
}

fn until_text(until: Timestamp, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set(
        "time",
        dates::day_and_time(localizer, until, Timestamp::now(), &TimeZone::system()),
    );
    localizer.format("price-until", &args)
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn small<'a>(words: String, tone: Tone) -> Element<'a, Message> {
    container(text(words).size(font_size::SMALL).style(style::tone(tone))).into()
}

fn binding_id(binding: Binding) -> &'static str {
    match binding {
        Binding::Paperback => "price-paperback",
        Binding::Hardcover => "price-hardcover",
    }
}

fn ink_id(ink: Ink) -> &'static str {
    match ink {
        Ink::Black => "price-black",
        Ink::StandardColor => "price-standard-color",
        Ink::PremiumColor => "price-premium-color",
    }
}

fn currency_id(currency: Currency) -> &'static str {
    match currency {
        Currency::UsDollar => "price-us-dollar",
        Currency::Euro => "price-euro",
        Currency::PoundSterling => "price-pound-sterling",
        Currency::CanadianDollar => "price-canadian-dollar",
        Currency::AustralianDollar => "price-australian-dollar",
    }
}

/// The answer about the price in the list of all permissions.
pub(crate) fn of_price(states: Vec<PermissionState>) -> Option<PermissionState> {
    states
        .into_iter()
        .find(|state| state.permission == Permission::SeePrice)
}

#[cfg(test)]
mod tests {
    use iced::keyboard::{self, Modifiers};
    use iced::{Event, Point, mouse};
    use iced_test::simulator;

    use super::*;

    const NOTES: Uuid = Uuid::from_u128(4);

    fn localizer() -> Localizer {
        Localizer::english()
    }

    fn octavo(count: usize) -> Pages {
        Pages {
            count,
            width: 152.4,
            height: 228.6,
        }
    }

    fn state(allowed: bool, requested: bool) -> PermissionState {
        PermissionState {
            permission: Permission::SeePrice,
            allowed,
            until: None,
            requested,
        }
    }

    fn shows(view: Element<'_, Message>, words: &str) -> bool {
        simulator(view).find(words).is_ok()
    }

    #[test]
    fn each_text_exists() {
        let localizer = localizer();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn each_printer_has_its_price() {
        let view =
            || PriceView::default().view(Edition::default(), Ok(octavo(299)), None, &localizer());

        for words in [
            "Amazon KDP",
            "$4.60",
            "IngramSpark",
            "$5.71",
            "Lulu",
            "$9.49",
        ] {
            assert!(shows(view(), words), "{words}");
        }
        assert!(shows(
            view(),
            "300 pages, 152 × 229 mm. Without shipping and tax. Rates of December 30, 2026."
        ));
    }

    #[test]
    fn a_printer_that_cannot_make_the_book_shows_the_reason() {
        let text = |refusal, pages| refusal_text(refusal, pages, &localizer());
        let limits = Refusal::Pages {
            fewest: 24,
            most: 828,
        };

        assert_eq!(text(limits, 12), "24 pages or more");
        assert_eq!(text(limits, 900), "828 pages or fewer");
        assert_eq!(text(Refusal::Size, 300), "Not in this page size");
        let canadian = Edition {
            currency: Currency::CanadianDollar,
            ..Edition::default()
        };
        let view = PriceView::default().view(canadian, Ok(octavo(300)), None, &localizer());
        assert!(shows(view, "Not in this currency"));
    }

    #[test]
    fn a_choice_gives_its_value() {
        let price = PriceView::default();
        let mut ui = simulator(price.view(Edition::default(), Ok(octavo(300)), None, &localizer()));

        ui.point_at(Point::new(40.0, 46.0));
        ui.simulate([
            Event::Keyboard(keyboard::Event::ModifiersChanged(Modifiers::COMMAND)),
            Event::Mouse(mouse::Event::WheelScrolled {
                delta: mouse::ScrollDelta::Lines { x: 0.0, y: -1.0 },
            }),
        ]);

        let sent: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(sent[..], [Message::Binding(Binding::Hardcover)]));
    }

    #[test]
    fn a_book_without_pages_has_no_price() {
        let view = || {
            PriceView::default().view(
                Edition::default(),
                Err("price-no-pages"),
                None,
                &localizer(),
            )
        };

        assert!(shows(view(), "The prices need the pages of the book."));
        assert!(!shows(view(), "$4.60"));
    }

    #[test]
    fn a_member_can_ask_one_time() {
        let mut price = PriceView::default();
        price.load(NOTES);
        price.loaded(NOTES, Ok(state(false, false)));
        price.write_reason("For the offer".to_owned());
        let mut ui = simulator(price.locked(NOTES, &localizer()));

        ui.click("Ask an administrator").unwrap();

        assert!(matches!(ui.into_messages().next(), Some(Message::Ask)));
        price.loaded(NOTES, Ok(state(false, true)));
        assert_eq!(price.reason(), "");
        assert!(!shows(
            price.locked(NOTES, &localizer()),
            "Ask an administrator"
        ));
    }

    #[test]
    fn a_permission_ends_and_is_for_one_project() {
        let end = Timestamp::from_second(1000).unwrap();
        let at = |second| Timestamp::from_second(second).unwrap();
        let mut price = PriceView::default();
        price.loaded(
            NOTES,
            Ok(PermissionState {
                until: Some(end),
                ..state(true, false)
            }),
        );

        assert!(price.permits(NOTES, at(999)));
        assert!(!price.permits(NOTES, at(1000)));
        assert!(!price.permits(Uuid::from_u128(5), at(999)));
    }

    #[test]
    fn a_server_that_does_not_know_the_request_shows_that_it_is_old() {
        let mut price = PriceView::default();

        price.loaded(NOTES, Err(Problem::Status(404)));

        assert!(shows(
            price.locked(NOTES, &localizer()),
            "Only administrators see the price. This server is too old for a request."
        ));
    }

    #[test]
    fn a_long_reason_stops_at_the_limit_of_the_server() {
        let mut price = PriceView::default();
        price.write_reason("a".repeat(MAX_REASON_CHARACTERS));

        price.write_reason("a".repeat(MAX_REASON_CHARACTERS + 1));

        assert_eq!(price.reason().len(), MAX_REASON_CHARACTERS);
    }

    #[test]
    fn a_wrong_word_in_the_manifest_gives_the_usual_edition() {
        let publication = Publication {
            binding: "scroll".to_owned(),
            ink: "standard-color".to_owned(),
            currency: "EUR".to_owned(),
            ..Publication::default()
        };

        let edition = Edition::of(&publication);

        assert_eq!(edition.binding, Binding::Paperback);
        assert_eq!(edition.ink, Ink::StandardColor);
        assert_eq!(edition.currency, Currency::Euro);
    }
}
