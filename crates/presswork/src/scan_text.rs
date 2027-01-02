//! The recognized text of a scan next to its page (D530). A person compares the doubtful words
//! with the page and corrects them in place.

use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use iced::advanced::widget::operate;
use iced::alignment::Vertical;
use iced::widget::scrollable::AbsoluteOffset;
use iced::widget::{
    Id, button, column, container, operation, responsive, rich_text, row, rule, space, span,
    tooltip,
};
use iced::{Color, Element, Fill, Font, Task};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_api::{NewTextFix, TextFix};
use presswork_i18n::dates;
use presswork_language::{Dictionaries, Doubt, doubts, knows_language};
use presswork_ocr::{Fix, FixedText, PageText};
use presswork_project::ScanFix;
use presswork_ui::color::LIGHT;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::reveal::reveal;
use presswork_ui::skeleton::skeleton;
use presswork_ui::status::status;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{scrollable, small_button, small_field, text};
use presswork_ui::{font, font_size, size, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::server_dialog::{Connection, Problem, problem, problem_text};
use crate::tool_header;

const NAME: &str = "reader-text";
/// The ground below a doubtful word. It lets the theme through.
const DOUBT: Color = Color::from_rgb(1.0, 0.6, 0.1);
const DOUBT_ALPHA: f32 = 0.3;
const CHOSEN_ALPHA: f32 = 0.3;
/// The space for the recognized words, before the field for the correct ones.
const WAS_WIDTH: f32 = 112.0;
const WITH_BOTH_WORDS: f32 = 420.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 18] = [
    "reader-text",
    "reader-text-page",
    "reader-text-doubts",
    "reader-text-none",
    "reader-text-printed",
    "reader-text-previous",
    "reader-text-next",
    "reader-text-copy",
    "reader-text-words",
    "reader-text-change",
    "reader-text-keep",
    "reader-text-put-back",
    "reader-text-changed-by",
    "reader-text-one-line",
    "reader-text-old-server",
    "reader-text-wrong-file",
    "reader-text-dictionary",
    "reader-text-no-dictionary",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Toggle,
    Loaded(Result<Vec<TextFix>, Problem>),
    Sent(Result<(), Problem>),
    /// A click on a word of the text.
    Select(Range<usize>),
    Previous,
    Next,
    Input(String),
    Change,
    /// The recognized word is correct.
    Keep,
    PutBack,
    CopyPage,
    Dictionaries,
}

/// A correction and the person who made it on a server.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PageFix {
    page: usize,
    fix: Fix,
    by: Option<(String, Timestamp)>,
}

impl PageFix {
    pub(crate) fn new(page: usize, fix: Fix) -> Self {
        Self {
            page,
            fix,
            by: None,
        }
    }

    fn meets(&self, other: &Self) -> bool {
        self.page == other.page
            && self.fix.start < other.fix.start + other.fix.was.len()
            && other.fix.start < self.fix.start + self.fix.was.len()
    }

    /// The correction for the server or the file. Without the new words, it takes the correction
    /// of these letters away.
    pub(crate) fn to_send(&self, has_words: bool) -> NewTextFix {
        NewTextFix {
            page: u32::try_from(self.page + 1).unwrap_or(u32::MAX),
            start: u32::try_from(self.fix.start).unwrap_or(u32::MAX),
            was: self.fix.was.clone(),
            words: has_words.then(|| self.fix.words.clone()),
        }
    }
}

fn page_fix(page: u32, start: u32, was: String, words: String) -> PageFix {
    let number = |number: u32| usize::try_from(number).unwrap_or_default();
    let fix = Fix {
        start: number(start),
        was,
        words,
    };
    PageFix::new(number(page).saturating_sub(1), fix)
}

impl From<TextFix> for PageFix {
    fn from(fix: TextFix) -> Self {
        Self {
            by: (!fix.author_name.is_empty()).then_some((fix.author_name, fix.created_at)),
            ..page_fix(fix.page, fix.start, fix.was, fix.words)
        }
    }
}

impl From<ScanFix> for PageFix {
    fn from(fix: ScanFix) -> Self {
        page_fix(fix.page, fix.start, fix.was, fix.words)
    }
}

/// The page that the panel shows.
#[derive(Debug)]
struct Shown {
    page: usize,
    revision: u64,
    /// `None` if the words of the page are not from a recognition.
    text: Option<FixedText>,
    doubts: Vec<Doubt>,
    lines: Vec<Vec<Range<usize>>>,
    has_dictionary: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Chosen {
    page: usize,
    words: Range<usize>,
    is_one_line: bool,
}

#[derive(Debug)]
pub(crate) struct ScanText {
    open: bool,
    connection: Option<(Connection, Uuid)>,
    fixes: Vec<PageFix>,
    /// The words of the corrections. They are correct on each page.
    right: HashSet<String>,
    recognized: HashMap<usize, Arc<PageText>>,
    revision: u64,
    shown: Option<Shown>,
    chosen: Option<Chosen>,
    written: Option<String>,
    problem: Option<Problem>,
    list: Id,
    field: Id,
}

impl Default for ScanText {
    fn default() -> Self {
        Self {
            open: false,
            connection: None,
            fixes: Vec::new(),
            right: HashSet::new(),
            recognized: HashMap::new(),
            revision: 0,
            shown: None,
            chosen: None,
            written: None,
            problem: None,
            list: Id::unique(),
            field: Id::unique(),
        }
    }
}

impl ScanText {
    pub(crate) fn load(&mut self, edition: Uuid, connection: &Connection) -> Task<Message> {
        self.connection = Some((connection.clone(), edition));
        self.reload()
    }

    /// Gets the corrections again after a change by another person. A word in work stays.
    pub(crate) fn reload(&self) -> Task<Message> {
        let Some((Connection { api, token, .. }, edition)) = self.connection.clone() else {
            return Task::none();
        };
        Task::perform(
            async move { api.text_fixes(&token, edition).await.map_err(problem) },
            Message::Loaded,
        )
    }

    /// Sends a correction to the server. `None` if the file is not in a library.
    pub(crate) fn send(&mut self, fix: NewTextFix) -> Option<Task<Message>> {
        let (Connection { api, token, .. }, edition) = self.connection.clone()?;
        self.problem = None;
        Some(Task::perform(
            async move { api.fix_text(&token, edition, &fix).await.map_err(problem) },
            Message::Sent,
        ))
    }

    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn set_open(&mut self, open: bool) {
        self.open = open;
        if !open {
            self.shown = None;
            self.chosen = None;
            self.written = None;
        }
    }

    pub(crate) fn set_problem(&mut self, problem: Problem) {
        self.problem = Some(problem);
    }

    /// Forgets the pages when a different file opens.
    pub(crate) fn forget_pages(&mut self) {
        self.recognized.clear();
        self.shown = None;
        self.chosen = None;
        self.revision += 1;
    }

    /// The words of the page need a new check.
    pub(crate) fn expire(&mut self) {
        self.revision += 1;
    }

    pub(crate) fn has(&self, page: usize) -> bool {
        self.recognized.contains_key(&page)
    }

    /// Keeps the recognized text of a page, and returns it with the corrections.
    pub(crate) fn keep(&mut self, page: usize, text: Arc<PageText>) -> Arc<PageText> {
        if !text.is_recognized() {
            return text;
        }
        self.recognized.insert(page, text);
        self.revision += 1;
        self.text_of(page).unwrap_or_default()
    }

    fn fixes_of(&self, page: usize) -> Vec<Fix> {
        let of_page = self.fixes.iter().filter(|fix| fix.page == page);
        of_page.map(|fix| fix.fix.clone()).collect()
    }

    fn text_of(&self, page: usize) -> Option<Arc<PageText>> {
        let recognized = self.recognized.get(&page)?;
        let fixes = self.fixes_of(page);
        if fixes.is_empty() {
            return Some(Arc::clone(recognized));
        }
        Some(Arc::new(FixedText::new(recognized, &fixes).text))
    }

    /// Returns the new text of each page with different corrections.
    pub(crate) fn set_fixes(&mut self, fixes: Vec<PageFix>) -> Vec<(usize, Arc<PageText>)> {
        let before = std::mem::replace(&mut self.fixes, fixes);
        let all = self.fixes.iter().chain(&before);
        let mut pages: Vec<usize> = all.map(|fix| fix.page).collect();
        pages.sort_unstable();
        pages.dedup();
        let of = |fixes: &[PageFix], page: usize| -> Vec<PageFix> {
            let of_page = fixes.iter().filter(|fix| fix.page == page);
            of_page.cloned().collect()
        };
        pages.retain(|page| of(&before, *page) != of(&self.fixes, *page));
        if pages.is_empty() {
            return Vec::new();
        }
        self.revision += 1;
        let words = self.fixes.iter().flat_map(|fix| words_of(&fix.fix.words));
        self.right = words.map(str::to_owned).collect();
        let texts = pages.into_iter();
        texts
            .filter_map(|page| Some((page, self.text_of(page)?)))
            .collect()
    }

    /// The list of the corrections after a new one. It replaces the ones for the same letters.
    pub(crate) fn with(&self, new: PageFix, has_words: bool) -> Vec<PageFix> {
        let others = self.fixes.iter().filter(|fix| !fix.meets(&new));
        let mut fixes: Vec<PageFix> = others.cloned().collect();
        if has_words {
            fixes.push(new);
        }
        fixes
    }

    /// Shows a page. Returns true if it is a different page than before.
    pub(crate) fn show(
        &mut self,
        page: usize,
        text: Option<&Arc<PageText>>,
        dictionaries: &Dictionaries,
    ) -> bool {
        let Some(text) = text else {
            return self.shown.take().is_some();
        };
        let last = self
            .shown
            .as_ref()
            .map(|shown| (shown.page, shown.revision));
        if last == Some((page, self.revision)) {
            return false;
        }
        let Some(recognized) = self.recognized.get(&page) else {
            self.shown = Some(Shown {
                page,
                revision: self.revision,
                text: None,
                doubts: Vec::new(),
                lines: Vec::new(),
                has_dictionary: true,
            });
            return last.is_none_or(|(last, _)| last != page);
        };
        let fixed = FixedText::new(recognized, &self.fixes_of(page));
        let knows = |word: &str| self.right.contains(word) || dictionaries.knows(word);
        let has_dictionary = knows_language(text.text(), knows);
        let doubts = doubts(text.text(), knows)
            .into_iter()
            .filter(|doubt| !fixed.is_checked(&doubt.range))
            .collect();
        self.shown = Some(Shown {
            page,
            revision: self.revision,
            doubts,
            lines: lines(text.text()),
            text: Some(fixed),
            has_dictionary,
        });
        last.is_none_or(|(last, _)| last != page)
    }

    pub(crate) fn page(&self) -> Option<usize> {
        self.shown.as_ref().map(|shown| shown.page)
    }

    fn words(&self, range: &Range<usize>) -> Option<&str> {
        let text = self.shown.as_ref()?.text.as_ref()?;
        text.text.text().get(range.clone())
    }

    /// Takes the selected letters of the page. Returns true if they are different words.
    pub(crate) fn choose(&mut self, letters: Option<Range<usize>>) -> bool {
        let chosen = letters.and_then(|letters| {
            let shown = self.shown.as_ref()?;
            let text = shown.text.as_ref()?.text.text();
            let words = complete_words(text, letters)?;
            Some(Chosen {
                page: shown.page,
                is_one_line: !text[words.clone()].contains('\n'),
                words,
            })
        });
        if self.chosen == chosen {
            return false;
        }
        self.chosen = chosen;
        self.written = None;
        true
    }

    fn chosen(&self) -> Option<&Chosen> {
        self.chosen.as_ref().filter(|chosen| chosen.is_one_line)
    }

    fn doubt(&self) -> Option<&Doubt> {
        let chosen = self.chosen()?;
        let doubts = &self.shown.as_ref()?.doubts;
        doubts.iter().find(|doubt| doubt.range == chosen.words)
    }

    /// The correction of the chosen words, if a person made one.
    fn done(&self) -> Option<&PageFix> {
        let chosen = self.chosen()?;
        let text = self.shown.as_ref()?.text.as_ref()?;
        let same = text.change(chosen.words.clone(), self.words(&chosen.words)?)?;
        let same = PageFix::new(chosen.page, same);
        self.fixes.iter().find(|fix| fix.meets(&same))
    }

    /// The doubtful word after or before a place of the page.
    pub(crate) fn doubt_from(&self, place: usize, forward: bool) -> Option<Range<usize>> {
        let doubts = &self.shown.as_ref()?.doubts;
        let found = if forward {
            doubts.iter().find(|doubt| doubt.range.start >= place)
        } else {
            doubts.iter().rev().find(|doubt| doubt.range.end <= place)
        };
        found.map(|doubt| doubt.range.clone())
    }

    /// The place where the search for the next or the previous doubtful word starts.
    pub(crate) fn place(&self, forward: bool) -> usize {
        match &self.chosen {
            Some(chosen) if forward => chosen.words.end,
            Some(chosen) => chosen.words.start,
            None if forward => 0,
            None => usize::MAX,
        }
    }

    pub(crate) fn write(&mut self, words: String) {
        self.written = Some(words);
    }

    /// The words in the field. They start as the proposal for a doubtful word.
    fn written(&self) -> String {
        if let Some(words) = &self.written {
            return words.clone();
        }
        if let Some(proposal) = self.doubt().and_then(|doubt| doubt.proposal.clone()) {
            return proposal;
        }
        let words = self.chosen().and_then(|chosen| self.words(&chosen.words));
        words.unwrap_or_default().to_owned()
    }

    /// The correction that the field has now. `None` if it changes nothing.
    pub(crate) fn change(&self) -> Option<PageFix> {
        let written = self.written();
        let chosen = self.chosen()?;
        if self.words(&chosen.words)? == written.trim() && self.doubt().is_none() {
            return None;
        }
        self.correction(written.trim())
    }

    /// The correction that keeps the chosen words as they are.
    pub(crate) fn same(&self) -> Option<PageFix> {
        self.correction(self.words(&self.chosen()?.words)?)
    }

    fn correction(&self, words: &str) -> Option<PageFix> {
        let chosen = self.chosen()?;
        let text = self.shown.as_ref()?.text.as_ref()?;
        let fix = text.change(chosen.words.clone(), words)?;
        Some(PageFix::new(chosen.page, fix))
    }

    pub(crate) fn focus_field<M: Send + 'static>(&self) -> Task<M> {
        operation::focus(self.field.clone()).chain(operation::select_all(self.field.clone()))
    }

    pub(crate) fn show_top<M: Send + 'static>(&self) -> Task<M> {
        let top = AbsoluteOffset {
            x: None,
            y: Some(0.0),
        };
        operation::scroll_to(self.list.clone(), top)
    }

    /// Moves the list to the line with the chosen words.
    pub(crate) fn show_chosen<M: Send + 'static>(&self) -> Task<M> {
        let (Some(shown), Some(chosen)) = (&self.shown, &self.chosen) else {
            return Task::none();
        };
        let has = |line: &Vec<Range<usize>>| {
            let last = line.last().map_or(0, |word| word.end);
            last > chosen.words.start
        };
        let Some(line) = shown.lines.iter().position(has) else {
            return Task::none();
        };
        operate(reveal(self.list.clone(), line_id(&self.list, line)))
    }

    pub(crate) fn view<'a>(
        &'a self,
        label: String,
        localizer: &'a Localizer,
    ) -> Element<'a, Message> {
        responsive(move |size| self.view_in(size.width, &label, localizer)).into()
    }

    fn view_in<'a>(
        &'a self,
        width: f32,
        label: &str,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let Some(shown) = &self.shown else {
            let lines = container(skeleton(12).view()).padding(gap::M);
            return column![header(label, None, localizer), lines].into();
        };
        let header = header(label, Some(shown), localizer);
        let Some(text) = &shown.text else {
            let printed = muted(localizer.text("reader-text-printed"));
            return column![header, container(printed).padding([gap::XS, gap::M])].into();
        };
        let lines = shown.lines.iter().enumerate();
        let lines = lines.map(|(index, words)| {
            let line = self.line(text.text.text(), words, shown);
            container(line).id(line_id(&self.list, index)).into()
        });
        let lines = column(lines)
            .width(Fill)
            .padding(iced::Padding::from([gap::XS, gap::M]).bottom(gap::L));
        let list = scrollable(lines).id(self.list.clone());
        column![header, container(list).height(Fill).width(Fill)]
            .push(self.form(width, localizer))
            .into()
    }

    /// A line as on the page. Each word is a link to its place on the scan.
    fn line<'a>(
        &self,
        text: &'a str,
        words: &[Range<usize>],
        shown: &Shown,
    ) -> Element<'a, Message> {
        let mut spans: Vec<iced::widget::text::Span<'a, Range<usize>, Font>> = Vec::new();
        let mut end = words.first().map_or(0, |word| word.start);
        for word in words {
            if end < word.start {
                let between = span(&text[end..word.start]);
                let is_inside = self
                    .chosen
                    .as_ref()
                    .is_some_and(|chosen| chosen.words.contains(&end));
                spans.push(if is_inside {
                    between.background(chosen_ground())
                } else {
                    between
                });
            }
            end = word.end;
            let words = span(&text[word.clone()]).link(word.clone());
            let is_chosen = self
                .chosen
                .as_ref()
                .is_some_and(|chosen| chosen.words.contains(&word.start));
            let is_doubtful = shown.doubts.iter().any(|doubt| doubt.range == *word);
            spans.push(if is_chosen {
                words.background(chosen_ground())
            } else if is_doubtful {
                words.background(DOUBT.scale_alpha(DOUBT_ALPHA))
            } else {
                words
            });
        }
        if spans.is_empty() {
            return space().height(gap::S).into();
        }
        rich_text(spans)
            .font(font::MONO)
            .size(font_size::SMALL)
            .line_height(LINE_HEIGHT)
            .width(Fill)
            .on_link_click(Message::Select)
            .into()
    }

    fn form<'a>(&'a self, width: f32, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let problem = self.problem.as_ref().map(|problem| {
            let words = match problem {
                Problem::Status(404) => localizer.text("reader-text-old-server"),
                problem => problem_text(problem, localizer),
            };
            status(Tone::Danger, words)
        });
        let Some(chosen) = &self.chosen else {
            return problem.map(below);
        };
        if !chosen.is_one_line {
            return Some(below(muted(localizer.text("reader-text-one-line"))));
        }
        let written = self.written();
        let now = self.words(&chosen.words)?;
        let done = self.done();
        let was = done.map_or(now, |done| done.fix.was.as_str());
        let field = small_field(&localizer.text("reader-text-words"), &written)
            .id(self.field.clone())
            .font(font::MONO)
            .on_input(Message::Input)
            .on_submit(Message::Change)
            .width(Fill);
        let changes = self.change().is_some() && written.trim() != now;
        let change = small_button(localizer.text("reader-text-change"), style::primary)
            .on_press_maybe(changes.then_some(Message::Change));
        let second = |id: &str, message| {
            small_button(localizer.text(id), style::secondary).on_press(message)
        };
        let second: Option<Element<'a, Message>> = if self.doubt().is_some() {
            Some(second("reader-text-keep", Message::Keep).into())
        } else {
            done.map(|done| {
                let button = second("reader-text-put-back", Message::PutBack);
                match &done.by {
                    Some((name, at)) => {
                        let words = changed_by(name, *at, localizer);
                        chrome::tip(button, words, tooltip::Position::Top)
                    }
                    None => button.into(),
                }
            })
        };
        // In a narrow panel, the field gets the space. The text has the same words with a color.
        let was = (width >= WITH_BOTH_WORDS).then(|| {
            row![
                line(was)
                    .font(font::MONO)
                    .size(font_size::SMALL)
                    .style(style::muted)
                    .width(WAS_WIDTH),
                icon(Icon::ArrowRight)
                    .size(size::ICON_SMALL)
                    .style(style::muted),
            ]
            .spacing(gap::S)
            .align_y(Vertical::Center)
        });
        let controls = row![]
            .push(was)
            .push(field)
            .push(change)
            .push(second)
            .spacing(gap::S)
            .align_y(Vertical::Center);
        Some(below(
            column![].push(problem).push(controls).spacing(gap::XS),
        ))
    }

    #[cfg(test)]
    pub(crate) fn doubtful_words(&self) -> Vec<&str> {
        let doubts = self.shown.iter().flat_map(|shown| &shown.doubts);
        doubts
            .filter_map(|doubt| self.words(&doubt.range))
            .collect()
    }

    #[cfg(test)]
    pub(crate) fn field_words(&self) -> Option<String> {
        self.chosen().map(|_| self.written())
    }
}

const LINE_HEIGHT: f32 = 1.5;

fn header<'a>(label: &str, shown: Option<&Shown>, localizer: &Localizer) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("page", label.to_owned());
    let title = localizer.format("reader-text-page", &args);
    let mut actions = Vec::new();
    if let Some(shown) = shown.filter(|shown| shown.text.is_some()) {
        let words = if shown.doubts.is_empty() {
            localizer.text("reader-text-none")
        } else {
            let mut args = FluentArgs::new();
            args.set("count", shown.doubts.len());
            localizer.format("reader-text-doubts", &args)
        };
        let action = |symbol, words: &str, message| {
            let id = format!("{words}-button");
            tool_header::action(symbol, localizer.text(words), message, Id::from(id))
        };
        let state: Element<'a, Message> = if shown.has_dictionary {
            muted(words)
        } else {
            add_dictionary(localizer)
        };
        actions = vec![
            container(state)
                .padding(iced::Padding::ZERO.right(gap::XS))
                .into(),
            action(Icon::ChevronUp, "reader-text-previous", Message::Previous),
            action(Icon::ChevronDown, "reader-text-next", Message::Next),
            tool_header::copy(
                localizer.text("reader-text-copy"),
                Message::CopyPage,
                "reader-text-copy-button",
            ),
        ];
    }
    container(tool_header::view(
        localizer,
        NAME,
        title,
        actions,
        Message::Toggle,
    ))
    .height(size::HEADER)
    .center_y(size::HEADER)
    .padding(iced::Padding::from([0.0, gap::S]).left(gap::M))
    .into()
}

/// "Nothing to check" is not true for a language without a dictionary.
fn add_dictionary<'a>(localizer: &Localizer) -> Element<'a, Message> {
    let words = text(localizer.text("reader-text-dictionary")).size(font_size::SMALL);
    let button = button(words)
        .padding(0)
        .style(style::link)
        .on_press(Message::Dictionaries);
    chrome::tip(
        button,
        localizer.text("reader-text-no-dictionary"),
        tooltip::Position::Bottom,
    )
}

fn chosen_ground() -> Color {
    LIGHT.accent.scale_alpha(CHOSEN_ALPHA)
}

fn line_id(list: &Id, line: usize) -> Id {
    Id::from(format!("{list:?}-{line}"))
}

fn below<'a>(content: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    column![
        rule::horizontal(1).style(style::hairline),
        container(content).padding([gap::S, gap::M]).width(Fill)
    ]
    .into()
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn changed_by(name: &str, at: Timestamp, localizer: &Localizer) -> String {
    let day = |at: Timestamp| at.to_zoned_datetime(TimeZone::system()).date();
    let mut args = FluentArgs::new();
    args.set("name", name.to_owned());
    args.set("day", dates::day(localizer, day(at), day(Timestamp::now())));
    localizer.format("reader-text-changed-by", &args)
}

fn words_of(text: &str) -> impl Iterator<Item = &str> {
    text.split_whitespace()
        .map(|word| word.trim_matches(|sign: char| !sign.is_alphanumeric()))
        .filter(|word| !word.is_empty())
}

/// The places of the words in each line of a text.
fn lines(text: &str) -> Vec<Vec<Range<usize>>> {
    let mut start = 0;
    let mut lines = Vec::new();
    for line in text.split('\n') {
        let words = line.split_whitespace().map(|word| {
            let at = start + (word.as_ptr() as usize - line.as_ptr() as usize);
            at..at + word.len()
        });
        lines.push(words.collect());
        start += line.len() + 1;
    }
    lines
}

/// The range from the start of its first word to the end of its last word.
fn complete_words(text: &str, range: Range<usize>) -> Option<Range<usize>> {
    let inside = text.get(range.clone())?;
    let from = range.start + (inside.len() - inside.trim_start().len());
    let to = range.end - (inside.len() - inside.trim_end().len());
    if from >= to {
        return None;
    }
    let before = text[..from].trim_end_matches(|sign: char| !sign.is_whitespace());
    let after = text[to..].trim_start_matches(|sign: char| !sign.is_whitespace());
    Some(before.len()..text.len() - after.len())
}

#[cfg(test)]
mod tests {
    use iced::theme::Mode;
    use presswork_ui::color::{contrast, mix};
    use presswork_ui::theme::{Scheme, colors};

    use super::*;

    #[test]
    fn each_text_id_has_english_text() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_selection_takes_complete_words() {
        let text = "the melted wax,\n upward";

        let words = |range: Range<usize>| complete_words(text, range).map(|range| &text[range]);

        assert_eq!(words(6..8), Some("melted"));
        assert_eq!(words(4..12), Some("melted wax,"));
        assert_eq!(words(10..12), Some("wax,"));
        assert_eq!(words(3..4), None);
        assert_eq!(words(12..19), Some("wax,\n upward"));
    }

    #[test]
    fn each_line_has_the_places_of_its_words() {
        let text = "the  wick\n\ndraws wax";

        let found: Vec<Vec<&str>> = lines(text)
            .into_iter()
            .map(|line| line.into_iter().map(|word| &text[word]).collect())
            .collect();

        assert_eq!(found, [vec!["the", "wick"], vec![], vec!["draws", "wax"]]);
    }

    #[test]
    fn the_marked_words_stay_readable_in_all_schemes() {
        for scheme in Scheme::ALL {
            for mode in [Mode::Light, Mode::Dark] {
                let theme = scheme.theme(mode);
                let colors = colors(&theme);
                for (ground, alpha) in [(DOUBT, DOUBT_ALPHA), (LIGHT.accent, CHOSEN_ALPHA)] {
                    let found = contrast(colors.ink, mix(colors.page, ground, alpha));
                    assert!(found >= 4.5, "{} {mode:?}: {found}", scheme.name());
                }
            }
        }
    }
}
