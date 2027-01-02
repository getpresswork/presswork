use std::cmp::Reverse;
use std::collections::BTreeMap;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, rule, tooltip};
use iced::{Element, Fill, padding};
use presswork_i18n::numbers;
use presswork_project::{LengthUnit, PageSettings};
use presswork_typst::{Problem, ProblemKind};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::widget::{checkbox, scrollable, text};
use presswork_ui::{font, font_size, size, space as gap, style};

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::problems::{problem_sentence, problem_text};
use crate::repair_search::{self, RepairSearch};
use crate::{right_click, tool_header};

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Show(usize),
    Source(usize),
    FindRepair(usize),
    Repair(repair_search::Message),
    RoomAfterItalics(bool),
    Copy(String),
}

pub(crate) fn view<'a>(
    localizer: &Localizer,
    problems: &[Problem],
    available: bool,
    shown: Option<usize>,
    repair: Option<&RepairSearch>,
    settings: Option<PageSettings>,
) -> Element<'a, Message> {
    let muted =
        |words: String| tool_header::inset(text(words).size(font_size::SMALL).style(style::muted));
    let note = |id: &str| muted(localizer.text(id));
    let title = text(localizer.text("typeset-title")).font(font::UI_SEMIBOLD);
    let mut content = column![tool_header::inset(title)]
        .spacing(gap::S)
        .height(Fill);
    if !available {
        content = content.push(note("typeset-needs-engine"));
    } else if problems.is_empty() {
        content = content.push(note("typeset-empty"));
    } else {
        let mut args = FluentArgs::new();
        args.set("count", problems.len());
        let rows = groups(problems).into_iter().flat_map(|(fault, places)| {
            let heading = heading(fault, places.len(), localizer);
            let rows = places.into_iter().flat_map(|index| {
                let row = problem_row(index, &problems[index], shown == Some(index), localizer);
                let search = repair.filter(|search| search.problem() == index);
                let versions = search.map(|search| search.view(localizer).map(Message::Repair));
                std::iter::once(row).chain(versions)
            });
            std::iter::once(heading).chain(rows)
        });
        content = content
            .push(muted(localizer.format("typeset-count", &args)))
            .push(scrollable(column(rows).spacing(gap::XXS)).height(Fill));
    }
    let settings = settings.map(|settings| page_settings(settings, localizer));
    container(column![content].push(settings))
        .padding(tool_header::AROUND_LISTS)
        .width(Fill)
        .height(Fill)
        .style(style::panel)
        .into()
}

fn page_settings<'a>(settings: PageSettings, localizer: &Localizer) -> Element<'a, Message> {
    let room = checkbox(settings.room_after_italics)
        .label(localizer.text("typeset-room-after-italics"))
        .text_size(font_size::SMALL)
        .width(Fill)
        .on_toggle(Message::RoomAfterItalics);
    column![
        rule::horizontal(1).style(style::hairline),
        tool_header::inset(room)
    ]
    .spacing(gap::S)
    .into()
}

/// The faults that are worst for a reader come first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fault {
    Margins,
    Widow,
    Orphan,
    ShortLine,
    Hyphens,
    LooseLine,
    Grid,
    Other,
}

impl Fault {
    fn of(kind: &ProblemKind) -> Self {
        match kind {
            ProblemKind::OutsideMargins { .. } => Self::Margins,
            ProblemKind::Widow => Self::Widow,
            ProblemKind::Orphan => Self::Orphan,
            ProblemKind::ShortLastLine { .. } => Self::ShortLine,
            ProblemKind::StackedHyphens { .. } => Self::Hyphens,
            ProblemKind::LooseLine { .. } => Self::LooseLine,
            ProblemKind::OffGrid { .. } => Self::Grid,
            _ => Self::Other,
        }
    }

    fn text_id(self) -> &'static str {
        match self {
            Self::Margins => "typeset-margins",
            Self::Widow => "typeset-widows",
            Self::Orphan => "typeset-orphans",
            Self::ShortLine => "typeset-short-lines",
            Self::Hyphens => "typeset-hyphens",
            Self::LooseLine => "typeset-loose-lines",
            Self::Grid => "typeset-grid",
            Self::Other => "typeset-other",
        }
    }
}

/// How bad a problem is compared with the others of its group.
fn size_of(kind: &ProblemKind) -> u64 {
    match kind {
        ProblemKind::OutsideMargins { distance } => u64::from(distance.unsigned_abs()),
        ProblemKind::ShortLastLine { characters } => {
            u64::MAX - u64::try_from(*characters).unwrap_or(0)
        }
        ProblemKind::StackedHyphens { lines } => u64::try_from(*lines).unwrap_or(0),
        ProblemKind::LooseLine { spacing } => u64::from(*spacing),
        ProblemKind::OffGrid { offset, .. } => u64::from(offset.unsigned_abs()),
        _ => 0,
    }
}

fn groups(problems: &[Problem]) -> BTreeMap<Fault, Vec<usize>> {
    let mut groups: BTreeMap<Fault, Vec<usize>> = BTreeMap::new();
    for (index, problem) in problems.iter().enumerate() {
        groups
            .entry(Fault::of(&problem.kind))
            .or_default()
            .push(index);
    }
    for places in groups.values_mut() {
        places.sort_by_key(|index| Reverse(size_of(&problems[*index].kind)));
    }
    groups
}

fn heading<'a>(fault: Fault, count: usize, localizer: &Localizer) -> Element<'a, Message> {
    container(
        text(heading_words(fault, count, localizer))
            .font(font::UI_SEMIBOLD)
            .size(font_size::SMALL),
    )
    .padding(padding::top(gap::S).left(gap::S).bottom(gap::XXS))
    .into()
}

fn heading_words(fault: Fault, count: usize, localizer: &Localizer) -> String {
    let count = numbers::grouped(localizer, count);
    format!("{} · {count}", localizer.text(fault.text_id()))
}

/// The size of the problem in a few letters. The full sentence is in the
/// tooltip.
fn measure(kind: &ProblemKind, localizer: &Localizer) -> Option<String> {
    let mut args = FluentArgs::new();
    let id = match kind {
        ProblemKind::OutsideMargins { distance } => {
            return Some(format!(
                "{} mm",
                numbers::decimal(localizer, &LengthUnit::Mm.format(distance.unsigned_abs()))
            ));
        }
        ProblemKind::OffGrid { offset, unit } => {
            return Some(format!(
                "{} {}",
                numbers::decimal(localizer, &unit.format(offset.unsigned_abs())),
                unit.name()
            ));
        }
        ProblemKind::LooseLine { spacing } => return Some(numbers::percent(localizer, spacing)),
        ProblemKind::ShortLastLine { characters } => {
            args.set("count", *characters);
            "typeset-characters"
        }
        ProblemKind::StackedHyphens { lines } => {
            args.set("count", *lines);
            "typeset-lines"
        }
        _ => return None,
    };
    Some(localizer.format(id, &args))
}

fn row_words(problem: &Problem, localizer: &Localizer) -> String {
    if Fault::of(&problem.kind) == Fault::Other {
        return problem_text(problem, localizer);
    }
    let mut args = FluentArgs::new();
    args.set("page", problem.page_name.clone().unwrap_or_default());
    match measure(&problem.kind, localizer) {
        Some(measure) => {
            args.set("measure", measure);
            localizer.format("typeset-measure-page", &args)
        }
        None => localizer.format("typeset-page", &args),
    }
}

fn problem_row<'a>(
    index: usize,
    problem: &Problem,
    shown: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let words = row_words(problem, localizer);
    let label = chrome::tip(
        text(words).size(font_size::SMALL).width(Fill),
        problem_sentence(problem, localizer),
        tooltip::Position::Top,
    );
    let action = |symbol, words, message, id: &str| {
        let button = button(icon(symbol).size(size::ICON_SMALL))
            .padding(gap::XS)
            .style(style::ghost)
            .on_press(message);
        let button = chrome::tip(button, localizer.text(words), tooltip::Position::Left);
        container(button).id(format!("{id}-{index}"))
    };
    let has_source = problem.source.is_some();
    let repair = (has_source && problem.kind.is_repairable()).then(|| {
        let message = Message::FindRepair(index);
        action(Icon::WandSparkles, "typeset-repair", message, "qa-repair")
    });
    let source = has_source.then(|| {
        action(
            Icon::SquarePen,
            "typeset-source",
            Message::Source(index),
            "qa-source",
        )
    });
    let content = row![label]
        .push(repair)
        .push(source)
        .spacing(gap::XXS)
        .align_y(Vertical::Center);
    let row = button(content.height(Fill))
        .padding(padding::left(gap::S).right(gap::XXS))
        .width(Fill)
        .height(size::ROW)
        .style(style::list_item(shown))
        .on_press(Message::Show(index));
    let row = container(row).id(format!("qa-problem-{index}"));
    let is_repairable = has_source && problem.kind.is_repairable();
    let sentence = problem_sentence(problem, localizer);
    right_click::row_menu(row, index, localizer, move |localizer| {
        let command = |icon, id, message| right_click::entry(localizer, icon, id, message);
        vec![
            command(Icon::Eye, "typeset-show", Message::Show(index)),
            command(Icon::SquarePen, "typeset-source", Message::Source(index)).enabled(has_source),
            command(
                Icon::WandSparkles,
                "typeset-repair",
                Message::FindRepair(index),
            )
            .enabled(is_repairable),
            right_click::copy(localizer, Message::Copy(sentence.clone())).group(),
        ]
    })
}

#[cfg(test)]
mod tests {
    use iced::widget::Id;
    use iced_test::simulator;
    use presswork_typst::SourceRange;

    use super::*;
    use crate::testing::from_menu;

    const ROW: &str = "3 characters · page 1";

    #[test]
    fn the_heading_of_a_large_group_has_the_mark_of_the_language() {
        let words = heading_words(Fault::LooseLine, 3960, &Localizer::english());

        assert_eq!(words, "Wide word spaces · 3,960");
    }

    fn short_line(source: Option<SourceRange>) -> Problem {
        Problem {
            page: Some(0),
            page_name: Some("1".to_owned()),
            kind: ProblemKind::ShortLastLine { characters: 3 },
            source,
            area: None,
        }
    }

    fn panel<'a>(localizer: &Localizer, problems: &[Problem]) -> Element<'a, Message> {
        view(localizer, problems, true, None, None, None)
    }

    #[test]
    fn a_layout_without_problems_says_so() {
        let localizer = Localizer::english();

        let mut ui = simulator(panel(&localizer, &[]));

        assert!(
            ui.find("Presswork found no problems in the layout.")
                .is_ok()
        );
    }

    #[test]
    fn a_click_on_the_words_of_the_setting_changes_it() {
        let localizer = Localizer::english();
        let settings = Some(PageSettings::default());
        let panel = view(&localizer, &[], true, None, None, settings);
        let mut ui = simulator(panel);

        ui.click("Add room after italic letters").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(messages[..], [Message::RoomAfterItalics(true)]));
    }

    #[test]
    fn each_problem_shows_its_size_and_its_page() {
        let localizer = Localizer::english();
        let problems = [short_line(Some(SourceRange::Main(17..20)))];

        let mut ui = simulator(panel(&localizer, &problems));

        assert!(ui.find("1 problem in the layout").is_ok());
        assert!(ui.find("Short last lines · 1").is_ok());
        assert!(ui.find(ROW).is_ok());
    }

    #[test]
    fn a_click_on_a_problem_asks_to_show_it() {
        let localizer = Localizer::english();
        let problems = [short_line(Some(SourceRange::Main(17..20)))];
        let mut ui = simulator(panel(&localizer, &problems));

        ui.click(ROW).unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>()[..],
            [Message::Show(0)]
        ));
    }

    #[test]
    fn the_source_button_of_a_problem_asks_for_its_source() {
        let localizer = Localizer::english();
        let problems = [short_line(Some(SourceRange::Main(17..20)))];
        let mut ui = simulator(panel(&localizer, &problems));

        ui.click(Id::from("qa-source-0".to_owned())).unwrap();

        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>()[..],
            [Message::Source(0)]
        ));
    }

    #[test]
    fn the_row_of_a_problem_contains_its_buttons() {
        let localizer = Localizer::english();
        let problems = [short_line(Some(SourceRange::Main(17..20)))];
        let mut ui = simulator(panel(&localizer, &problems));

        let row = ui.find(Id::from("qa-problem-0".to_owned())).unwrap();
        let source = ui.find(Id::from("qa-source-0".to_owned())).unwrap();

        assert!(source.bounds().is_within(&row.bounds()));
    }

    #[test]
    fn a_problem_without_a_source_has_no_source_button() {
        let localizer = Localizer::english();
        let problems = [short_line(None)];

        let mut ui = simulator(panel(&localizer, &problems));

        assert!(ui.find(Id::from("qa-source-0".to_owned())).is_err());
        assert!(ui.find(ROW).is_ok());
    }

    #[test]
    fn equal_problems_are_one_group_with_the_worst_first() {
        let loose = |page: usize, spacing| Problem {
            page: Some(page),
            page_name: Some((page + 1).to_string()),
            kind: ProblemKind::LooseLine { spacing },
            source: None,
            area: None,
        };
        let widow = Problem {
            page: Some(4),
            page_name: Some("v".to_owned()),
            kind: ProblemKind::Widow,
            source: None,
            area: None,
        };
        let problems = [loose(0, 151), widow, loose(11, 215)];

        let groups: Vec<_> = groups(&problems).into_iter().collect();

        assert_eq!(
            groups,
            [(Fault::Widow, vec![1]), (Fault::LooseLine, vec![2, 0])]
        );
        let localizer = Localizer::english();
        assert_eq!(row_words(&problems[2], &localizer), "215% · page 12");
        assert_eq!(row_words(&problems[1], &localizer), "Page v");
    }

    #[test]
    fn without_the_built_in_engine_the_report_tells_why() {
        let localizer = Localizer::english();
        let problems = [short_line(Some(SourceRange::Main(17..20)))];

        let mut ui = simulator(view(&localizer, &problems, false, None, None, None));

        assert!(
            ui.find("The QA report is available only with the built-in Typst engine.")
                .is_ok()
        );
    }

    #[test]
    fn the_source_button_has_english_text() {
        let localizer = Localizer::english();

        assert_ne!(localizer.text("typeset-source"), "typeset-source");
    }

    #[test]
    fn the_menu_of_a_problem_has_the_commands_of_its_row() {
        let localizer = Localizer::english();
        let problems = [short_line(Some(SourceRange::Main(17..20)))];
        let chosen = |command| {
            let ui = simulator(panel(&localizer, &problems));
            from_menu(ui, ROW, command)
        };

        assert!(matches!(chosen("Show on the page")[..], [Message::Show(0)]));
        assert!(matches!(
            chosen("Show the source in the Write workspace")[..],
            [Message::Source(0)]
        ));
        let sentence = problem_sentence(&problems[0], &localizer);
        assert!(matches!(
            &chosen("Copy the text")[..],
            [Message::Copy(words)] if *words == sentence
        ));
    }
}
