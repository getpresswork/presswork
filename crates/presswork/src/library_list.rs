use std::cmp::Reverse;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{button, column, container, row, space, tooltip};
use iced::{Element, Fill, Theme};
use presswork_api::{Edition, FileState, SearchHit, Work};
use presswork_i18n::fold;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::{Line, line};
use presswork_ui::rows::Rows;
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{scrollable, text};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::library_view::Message;
use crate::right_click::{self, entry, row_menu};

pub(crate) const LIST: &str = "library-works-list";
const ROW: f32 = 44.0;
const CITE: &str = "library-cite";
const HINT_WIDTH: f32 = 260.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Sort {
    #[default]
    Title,
    Creator,
    Year,
}

impl Sort {
    pub(crate) const ALL: [Self; 3] = [Self::Title, Self::Creator, Self::Year];

    pub(crate) fn text_id(self) -> &'static str {
        match self {
            Self::Title => "library-sort-title",
            Self::Creator => "library-sort-creator",
            Self::Year => "library-sort-year",
        }
    }

    fn key(self, work: &Work) -> (bool, Reverse<i32>, String, String) {
        let title = fold(&work.title);
        match self {
            Self::Title => (false, Reverse(0), String::new(), title),
            Self::Creator => {
                let creator = work.creators.first().map(|name| fold(name));
                let missing = creator.is_none();
                (missing, Reverse(0), creator.unwrap_or_default(), title)
            }
            Self::Year => {
                let year = year_of(work);
                let missing = year.is_none();
                let year = Reverse(year.unwrap_or_default());
                (missing, year, String::new(), title)
            }
        }
    }
}

pub(crate) fn year_of(work: &Work) -> Option<i32> {
    work.standard_edition()
        .and_then(|edition| edition.year)
        .or_else(|| work.editions.iter().find_map(|edition| edition.year))
}

pub(crate) fn readable(work: &Work) -> Option<&Edition> {
    work.standard_edition()
        .filter(|edition| edition.file.is_some())
        .or_else(|| work.editions.iter().find(|edition| edition.file.is_some()))
}

fn matches(work: &Work, parts: &[&str]) -> bool {
    if parts.is_empty() {
        return true;
    }
    let mut about = vec![work.title.clone(), format!("@{}", work.key)];
    about.extend(work.creators.iter().cloned());
    about.extend(
        work.editions
            .iter()
            .filter_map(|edition| edition.year)
            .map(|year| year.to_string()),
    );
    let about = fold(&about.join("\n"));
    parts.iter().all(|part| about.contains(part))
}

#[derive(Debug, Default)]
pub(crate) struct WorkList {
    filter: String,
    sort: Sort,
    shown: Vec<usize>,
    top: f32,
    height: f32,
}

impl WorkList {
    pub(crate) fn filter(&self) -> &str {
        &self.filter
    }

    pub(crate) fn sort(&self) -> Sort {
        self.sort
    }

    pub(crate) fn top(&self) -> f32 {
        self.top
    }

    pub(crate) fn count(&self) -> usize {
        self.shown.len()
    }

    pub(crate) fn set_filter(&mut self, filter: String, works: &[Work]) {
        self.filter = filter;
        self.arrange(works);
    }

    pub(crate) fn set_sort(&mut self, sort: Sort, works: &[Work]) {
        self.sort = sort;
        self.arrange(works);
    }

    pub(crate) fn scrolled(&mut self, top: f32, height: f32) {
        self.top = top;
        self.height = height;
    }

    pub(crate) fn arrange(&mut self, works: &[Work]) {
        let filter = fold(&self.filter);
        let parts: Vec<&str> = filter.split_whitespace().collect();
        let mut shown: Vec<usize> = works
            .iter()
            .enumerate()
            .filter(|(_, work)| matches(work, &parts))
            .map(|(index, _)| index)
            .collect();
        shown.sort_by_cached_key(|index| self.sort.key(&works[*index]));
        self.shown = shown;
    }

    fn place(&self, works: &[Work], selected: Option<Uuid>) -> Option<usize> {
        let selected = selected?;
        self.shown
            .iter()
            .position(|index| works.get(*index).is_some_and(|work| work.id == selected))
    }

    pub(crate) fn selection(&self, works: &[Work], selected: Option<Uuid>) -> Option<Uuid> {
        let place = self.place(works, selected).unwrap_or_default();
        self.work_at(works, place)
    }

    pub(crate) fn step(&self, works: &[Work], selected: Option<Uuid>, by: isize) -> Option<Uuid> {
        let last = self.shown.len().checked_sub(1)?;
        let place = self
            .place(works, selected)
            .map_or(0, |place| place.saturating_add_signed(by).min(last));
        self.work_at(works, place)
    }

    fn work_at(&self, works: &[Work], place: usize) -> Option<Uuid> {
        works.get(*self.shown.get(place)?).map(|work| work.id)
    }

    pub(crate) fn reveal(&mut self, works: &[Work], selected: Option<Uuid>) {
        self.top = self.rows().top(self.top, self.height);
        let Some(place) = self.place(works, selected).filter(|_| self.height >= ROW) else {
            return;
        };
        let (start, end) = (self.rows().offset(place), self.rows().offset(place + 1));
        if start < self.top {
            self.top = start;
        } else if end > self.top + self.height {
            self.top = end - self.height;
        }
    }

    fn rows(&self) -> Rows {
        Rows {
            count: self.shown.len(),
            height: ROW,
        }
    }

    pub(crate) fn view<'a>(
        &self,
        works: &'a [Work],
        selected: Option<Uuid>,
        active: bool,
        height: f32,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let visible = self.rows().visible(self.top, height);
        let above = self.rows().offset(visible.start);
        let below = self.rows().below(&visible);
        let rows = self.shown[visible]
            .iter()
            .filter_map(|index| works.get(*index))
            .map(|work| work_row(work, selected == Some(work.id), active, localizer));
        let rows = column![space().height(above)]
            .extend(rows)
            .push(space().height(below))
            .width(Fill);
        scrollable(rows)
            .id(LIST)
            .height(Fill)
            .on_scroll(|viewport| {
                Message::Scrolled(viewport.absolute_offset().y, viewport.bounds().height)
            })
            .into()
    }
}

fn work_row<'a>(
    work: &'a Work,
    selected: bool,
    active: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let about = if work.creators.is_empty() {
        format!("@{}", work.key)
    } else {
        work.creators.join("; ")
    };
    let year = year_of(work).map(|year| {
        text(year.to_string())
            .size(font_size::SMALL)
            .style(style::muted)
    });
    let content = column![
        row![clipped(line(work.title.as_str()))]
            .push(year)
            .spacing(gap::S)
            .align_y(Vertical::Center),
        row![clipped(
            line(about).size(font_size::SMALL).style(style::muted)
        )]
        .push(file_sign(work, localizer))
        .spacing(gap::S)
        .align_y(Vertical::Center),
    ]
    .spacing(gap::XXS);
    let row = button(content)
        .width(Fill)
        .height(ROW)
        .padding([gap::XS, gap::S])
        .style(quiet_item(selected))
        .on_press_maybe(active.then_some(Message::Select(work.id)));
    let (localizer, key) = (localizer.clone(), work.key.clone());
    context_menu(row, work.id, move || {
        let copied = Message::CopyKey(format!("@{key}"));
        vec![
            entry(
                &localizer,
                Icon::Quote,
                "library-cite",
                Message::CiteWork(key.clone()),
            ),
            entry(&localizer, Icon::Copy, "library-copy-key", copied),
        ]
    })
    .into()
}

pub(crate) fn quiet_item(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let status = match status {
            button::Status::Disabled => button::Status::Active,
            status => status,
        };
        style::list_item(selected)(theme, status)
    }
}

pub(crate) fn clipped(words: Line<'_>) -> Element<'_, Message> {
    words.width(Fill).into()
}

fn file_sign<'a>(work: &Work, localizer: &Localizer) -> Option<Element<'a, Message>> {
    let file = readable(work)?.file.as_ref()?;
    let (symbol, tone, words) = match file.state {
        FileState::Ready => (Icon::FileText, Tone::Neutral, "library-has-file"),
        FileState::Recognizing => (Icon::ScanText, Tone::Neutral, "library-recognizing"),
        FileState::Reading => (Icon::LoaderCircle, Tone::Neutral, "library-reading"),
        FileState::Failed => (Icon::TriangleAlert, Tone::Danger, "library-failed"),
    };
    let sign = icon(symbol).size(size::ICON_SMALL).style(style::tone(tone));
    Some(chrome::tip(
        sign,
        localizer.text(words),
        tooltip::Position::Left,
    ))
}

pub(crate) fn icon_button<'a>(
    symbol: Icon,
    id: &'static str,
    message: Option<Message>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let button = button(icon(symbol))
        .padding(gap::XS)
        .style(style::ghost)
        .on_press_maybe(message);
    let tip = chrome::tip(button, localizer.text(id), tooltip::Position::Bottom);
    container(tip).id(id).into()
}

/// The words in an empty place, and the button for the next step.
pub(crate) fn hint<M: 'static>(
    words: String,
    tone: Tone,
    action: Option<Element<'_, M>>,
) -> Element<'_, M> {
    let words: Element<'_, M> = if tone == Tone::Neutral {
        text(words)
            .style(style::muted)
            .align_x(Horizontal::Center)
            .into()
    } else {
        status(tone, words)
    };
    let words = container(words).max_width(HINT_WIDTH);
    let content = column![words]
        .push(action)
        .spacing(gap::M)
        .align_x(Horizontal::Center);
    container(content).center(Fill).padding(gap::L).into()
}

pub(crate) fn hits<'a>(
    hits: &'a [SearchHit],
    active: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let rows = hits.iter().map(|hit| hit_row(hit, active, localizer));
    scrollable(column(rows).spacing(gap::XXS).width(Fill))
        .height(Fill)
        .into()
}

/// A click on the row opens the page.
fn hit_row<'a>(hit: &'a SearchHit, active: bool, localizer: &Localizer) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("page", hit.label.clone());
    let small = |words: String| text(words).size(font_size::SMALL).style(style::muted);
    let cite = hit.standard.then(|| Message::Cite(hit.clone()));
    let content = column![
        row![
            clipped(line(hit.title.as_str()).font(font::UI_MEDIUM)),
            small(localizer.format("library-hit-page", &args)),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
        row![small(hit.snippet.clone()).width(Fill)]
            .push(cite.clone().map(|cite| cite_button(cite, localizer)))
            .spacing(gap::S),
    ]
    .push((!hit.standard).then(|| small(localizer.text("library-other-edition"))))
    .spacing(gap::XXS);
    let open = Message::Read(hit.edition_id, Some(hit.page));
    let passage = button(content)
        .width(Fill)
        .padding([gap::XS, gap::S])
        .style(quiet_item(false))
        .on_press_maybe(active.then(|| open.clone()));
    let work = Message::Select(hit.work_id);
    row_menu(
        passage,
        (hit.edition_id, hit.page),
        localizer,
        move |words| {
            let mut entries = vec![right_click::open(words, open.clone())];
            if let Some(cite) = &cite {
                entries.push(entry(words, Icon::Quote, "library-cite", cite.clone()));
            }
            entries.push(entry(
                words,
                Icon::LibraryBig,
                "library-show-work",
                work.clone(),
            ));
            entries
        },
    )
}

fn cite_button<'a>(message: Message, localizer: &Localizer) -> Element<'a, Message> {
    let symbol = button(icon(Icon::Quote).size(size::ICON_SMALL))
        .padding(gap::XXS)
        .style(style::ghost)
        .on_press(message);
    let words = localizer.text("library-cite");
    let tip = chrome::tip(symbol, words, tooltip::Position::Left);
    container(tip).id(CITE).into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn work(number: u128, title: &str, creator: &str, year: Option<i32>) -> Work {
        let creators = if creator.is_empty() {
            Vec::new()
        } else {
            vec![creator.to_owned()]
        };
        Work {
            id: Uuid::from_u128(number),
            organization_id: Uuid::nil(),
            key: title.to_lowercase().replace(' ', "-"),
            title: title.to_owned(),
            creators,
            entry: String::new(),
            editions: vec![Edition {
                id: Uuid::from_u128(1000 + number),
                year,
                publisher: String::new(),
                language: String::new(),
                translators: Vec::new(),
                standard: true,
                corrections: Vec::new(),
                file: None,
            }],
        }
    }

    fn shelf() -> Vec<Work> {
        vec![
            work(1, "Atlas of Presses", "Moxon, Joseph", Some(1683)),
            work(2, "field Notes", "Gutenberg, Johannes", Some(1455)),
            work(3, "Paper", "", None),
            work(4, "The Elements", "Bringhurst, Robert", Some(2004)),
        ]
    }

    fn titles<'a>(list: &WorkList, works: &'a [Work]) -> Vec<&'a str> {
        list.shown
            .iter()
            .map(|index| works[*index].title.as_str())
            .collect()
    }

    fn many(count: u128) -> (WorkList, Vec<Work>) {
        let works: Vec<Work> = (0..count)
            .map(|number| work(number, &format!("Work {number:04}"), "", None))
            .collect();
        let mut list = WorkList::default();
        list.arrange(&works);
        (list, works)
    }

    #[test]
    fn accents_do_not_count_in_the_search_and_in_the_order() {
        let mut works = [
            work(1, "Páginas", "", None),
            work(2, "Plate", "", None),
            work(3, "Pagan", "", None),
        ];
        works.sort_by_cached_key(|work| Sort::Title.key(work));
        let titles: Vec<&str> = works.iter().map(|work| work.title.as_str()).collect();

        assert_eq!(titles, ["Pagan", "Páginas", "Plate"]);
        assert!(matches(&works[1], &["pagina"]));
    }

    #[test]
    fn a_filter_finds_the_title_the_creators_the_year_and_the_key() {
        let works = shelf();
        let mut list = WorkList::default();

        for (filter, found) in [
            ("", 4),
            ("ATLAS", 1),
            ("bringhurst", 1),
            ("1455", 1),
            ("@field-notes", 1),
            ("notes gutenberg", 1),
            ("notes moxon", 0),
        ] {
            list.set_filter(filter.to_owned(), &works);
            assert_eq!(list.count(), found, "{filter}");
        }
    }

    #[test]
    fn the_works_go_by_title_by_creator_or_by_year() {
        let works = shelf();
        let mut list = WorkList::default();

        for (sort, order) in [
            (
                Sort::Title,
                ["Atlas of Presses", "field Notes", "Paper", "The Elements"],
            ),
            (
                Sort::Creator,
                ["The Elements", "field Notes", "Atlas of Presses", "Paper"],
            ),
            (
                Sort::Year,
                ["The Elements", "Atlas of Presses", "field Notes", "Paper"],
            ),
        ] {
            list.set_sort(sort, &works);
            assert_eq!(titles(&list, &works), order, "{sort:?}");
        }
    }

    #[test]
    fn a_step_stays_in_the_shown_works() {
        let works = shelf();
        let mut list = WorkList::default();
        list.arrange(&works);
        let id = |number| Some(Uuid::from_u128(number));

        assert_eq!(list.step(&works, None, 1), id(1));
        assert_eq!(list.step(&works, id(1), 1), id(2));
        assert_eq!(list.step(&works, id(1), -1), id(1));
        assert_eq!(list.step(&works, id(2), 10), id(4));
        list.set_filter("paper".to_owned(), &works);
        assert_eq!(list.selection(&works, id(1)), id(3));
        list.set_filter("nothing".to_owned(), &works);
        assert_eq!(list.selection(&works, id(1)), None);
        assert_eq!(list.step(&works, id(1), 1), None);
    }

    #[test]
    fn a_long_list_builds_only_the_rows_that_show() {
        let (mut list, works) = many(500);
        let localizer = Localizer::english();
        let titles = |list: &WorkList| {
            let mut ui = simulator(list.view(&works, None, false, 440.0, &localizer));
            [0, 200, 499].map(|index| ui.find(works[index].title.as_str()).is_ok())
        };

        assert_eq!(titles(&list), [true, false, false]);
        list.scrolled(list.rows().offset(200), 440.0);
        assert_eq!(titles(&list), [false, true, false]);
        list.scrolled(list.rows().offset(9000), 440.0);
        assert_eq!(titles(&list), [false, false, true]);
    }

    #[test]
    fn a_selection_outside_the_view_moves_the_list() {
        let (mut list, works) = many(500);
        list.scrolled(0.0, 440.0);
        let id = |number| Some(Uuid::from_u128(number));

        list.reveal(&works, id(5));
        assert!(list.top().abs() < f32::EPSILON);
        list.reveal(&works, id(10));
        assert!((list.top() - ROW).abs() < f32::EPSILON);
        list.reveal(&works, id(0));
        assert!(list.top().abs() < f32::EPSILON);
    }

    #[test]
    fn the_standard_edition_with_a_file_opens_first() {
        let file = || {
            Some(presswork_api::LibraryFile {
                size: 1,
                pages: 1,
                pages_with_text: 1,
                state: FileState::Ready,
                problem: None,
            })
        };
        let mut notes = work(2, "Field Notes", "", None);
        let mut reprint = notes.editions[0].clone();
        reprint.id = Uuid::from_u128(77);
        reprint.standard = false;
        reprint.year = Some(1958);
        notes.editions.push(reprint);
        assert_eq!(readable(&notes), None);
        assert_eq!(year_of(&notes), Some(1958));

        notes.editions[1].file = file();
        assert_eq!(
            readable(&notes).map(|edition| edition.id),
            Some(Uuid::from_u128(77))
        );
        notes.editions[0].file = file();
        assert_eq!(
            readable(&notes).map(|edition| edition.id),
            Some(notes.editions[0].id)
        );
    }
}
