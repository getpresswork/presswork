use std::fmt;
use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::{button, column, container, image, row};
use iced::{ContentFit, Element, Fill, Task};
use presswork_typst::{
    Output, PageChange, PageDifference, PageNames, PagedDocument, compare_pages, mark_differences,
    render_page,
};
use presswork_ui::color::Colors;
use presswork_ui::widget::scrollable;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, space as gap, style};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};

const SCALE: f32 = 1.5;
const PAGE: &str = "compared-page";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 13] = [
    "history-revision",
    "history-now",
    "history-show-text",
    "history-show-pages",
    "history-pages-working",
    "history-pages-same",
    "history-pages-engine",
    "history-pages-failed",
    "history-pages-count",
    "history-page",
    "history-page-added",
    "history-page-removed",
    "history-page-none",
];

#[derive(Clone)]
pub(crate) struct Typeset(pub(crate) Arc<PagedDocument>);

impl fmt::Debug for Typeset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "Typeset({} pages)", self.0.pages().len())
    }
}

#[derive(Debug, Clone)]
pub(crate) struct Marked {
    index: usize,
    before: Option<image::Handle>,
    after: Option<image::Handle>,
}

#[derive(Debug, Clone)]
pub(crate) struct Ready {
    before: Typeset,
    after: Typeset,
    before_names: PageNames,
    after_names: PageNames,
    differences: Vec<PageDifference>,
    marked: Option<Marked>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Failure {
    Engine,
    Revision,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Compared(Uuid, Result<Ready, Failure>),
    Select(usize),
    Marked(Uuid, Marked),
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Marks {
    removed: [u8; 3],
    added: [u8; 3],
}

impl Marks {
    pub(crate) fn new(colors: &Colors) -> Self {
        let rgb = |color: iced::Color| {
            let [red, green, blue, _] = color.into_rgba8();
            [red, green, blue]
        };
        Self {
            removed: rgb(colors.danger),
            added: rgb(colors.success),
        }
    }
}

#[derive(Debug)]
pub(crate) struct MarkRequest {
    revision: Uuid,
    index: usize,
    difference: PageDifference,
    before: Typeset,
    after: Typeset,
}

#[derive(Debug)]
enum State {
    Waiting,
    Working,
    Failed(Failure),
    Ready(Ready),
}

#[derive(Debug)]
pub(crate) struct PageCompare {
    revision: Uuid,
    state: State,
    selected: usize,
    marking: Option<usize>,
}

impl PageCompare {
    pub(crate) fn new(revision: Uuid) -> Self {
        Self {
            revision,
            state: State::Waiting,
            selected: 0,
            marking: None,
        }
    }

    pub(crate) fn start(&mut self) -> bool {
        if matches!(self.state, State::Waiting) {
            self.state = State::Working;
            return true;
        }
        false
    }

    pub(crate) fn mark_request(&mut self) -> Option<MarkRequest> {
        let State::Ready(ready) = &self.state else {
            return None;
        };
        let shown = ready.marked.as_ref().map(|marked| marked.index);
        if shown == Some(self.selected) || self.marking == Some(self.selected) {
            return None;
        }
        let difference = *ready.differences.get(self.selected)?;
        self.marking = Some(self.selected);
        Some(MarkRequest {
            revision: self.revision,
            index: self.selected,
            difference,
            before: ready.before.clone(),
            after: ready.after.clone(),
        })
    }

    pub(crate) fn revision_pages(&self) -> Option<(Uuid, Arc<PagedDocument>, usize)> {
        match &self.state {
            State::Ready(ready) => {
                Some((self.revision, Arc::clone(&ready.before.0), self.selected))
            }
            _ => None,
        }
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Compared(revision, result) if revision == self.revision => {
                self.marking = None;
                match result {
                    Ok(ready) => {
                        self.selected = ready.marked.as_ref().map_or(0, |marked| marked.index);
                        self.state = State::Ready(ready);
                    }
                    Err(failure) => self.state = State::Failed(failure),
                }
            }
            Message::Select(index) => self.selected = index,
            Message::Marked(revision, marked) if revision == self.revision => {
                if self.marking == Some(marked.index) {
                    self.marking = None;
                }
                if let State::Ready(ready) = &mut self.state
                    && marked.index == self.selected
                {
                    ready.marked = Some(marked);
                }
            }
            Message::Compared(..) | Message::Marked(..) => {}
        }
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let ready = match &self.state {
            State::Waiting | State::Working => {
                return muted(localizer.text("history-pages-working"));
            }
            State::Failed(Failure::Engine) => return muted(localizer.text("history-pages-engine")),
            State::Failed(Failure::Revision) => {
                return muted(localizer.text("history-pages-failed"));
            }
            State::Ready(ready) => ready,
        };
        if ready.differences.is_empty() {
            return muted(localizer.text("history-pages-same"));
        }
        let mut args = FluentArgs::new();
        args.set("count", ready.differences.len());
        let pages = row(ready
            .differences
            .iter()
            .enumerate()
            .map(|(index, difference)| {
                button(text(page_label(ready, *difference, localizer)).size(font_size::SMALL))
                    .padding([gap::XXS, gap::S])
                    .style(style::tab(index == self.selected))
                    .on_press(Message::Select(index))
                    .into()
            }))
        .spacing(gap::XS)
        .wrap();
        let shown = ready
            .marked
            .as_ref()
            .filter(|marked| marked.index == self.selected);
        let sides: Element<'a, Message> = match shown {
            None => muted(localizer.text("history-pages-working")),
            Some(marked) => row![
                side(
                    localizer.text("history-revision"),
                    marked.before.as_ref(),
                    localizer
                ),
                side(
                    localizer.text("history-now"),
                    marked.after.as_ref(),
                    localizer
                ),
            ]
            .spacing(gap::M)
            .into(),
        };
        column![
            text(localizer.format("history-pages-count", &args))
                .size(font_size::SMALL)
                .style(style::muted),
            pages,
            scrollable(sides).height(Fill),
        ]
        .spacing(gap::S)
        .into()
    }
}

fn page_label(ready: &Ready, difference: PageDifference, localizer: &Localizer) -> String {
    let (id, names, page) = match difference.change {
        PageChange::Changed => ("history-page", &ready.after_names, difference.after),
        PageChange::Added => ("history-page-added", &ready.after_names, difference.after),
        PageChange::Removed => (
            "history-page-removed",
            &ready.before_names,
            difference.before,
        ),
    };
    let mut args = FluentArgs::new();
    args.set("page", names.name(page.unwrap_or(0)));
    localizer.format(id, &args)
}

fn side<'a>(
    title: String,
    page: Option<&image::Handle>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let body: Element<'a, Message> = match page {
        Some(handle) => framed(handle),
        None => container(muted(localizer.text("history-page-none")))
            .padding(gap::L)
            .width(Fill)
            .style(style::code_block)
            .into(),
    };
    column![
        text(title).size(font_size::SMALL).font(font::UI_SEMIBOLD),
        body,
    ]
    .spacing(gap::XS)
    .width(Fill)
    .align_x(iced::alignment::Horizontal::Left)
    .into()
}

fn framed<'a>(page: &image::Handle) -> Element<'a, Message> {
    container(
        image(page.clone())
            .content_fit(ContentFit::Contain)
            .width(Fill),
    )
    .id(PAGE)
    .padding(1)
    .width(Fill)
    .style(style::paper)
    .into()
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    row![text(words).style(style::muted)]
        .align_y(Vertical::Center)
        .into()
}

pub(crate) fn compile_and_compare(
    revision: Uuid,
    job: impl Future<Output = Result<Output, String>> + Send + 'static,
    after: Arc<PagedDocument>,
    marks: Marks,
) -> Task<Message> {
    Task::perform(
        async move {
            let typeset = job.await.ok().and_then(|output| {
                output
                    .analysis
                    .as_ref()
                    .and_then(|analysis| analysis.shared_document().cloned())
            });
            let Some(before) = typeset else {
                return Message::Compared(revision, Err(Failure::Revision));
            };
            background(move || compared(revision, &before, &after, 0, marks))
                .await
                .unwrap_or(Message::Compared(revision, Err(Failure::Revision)))
        },
        |message| message,
    )
}

pub(crate) fn compare(
    revision: Uuid,
    before: Arc<PagedDocument>,
    after: Arc<PagedDocument>,
    selected: usize,
    marks: Marks,
) -> Task<Message> {
    Task::perform(
        background(move || compared(revision, &before, &after, selected, marks)),
        move |message| message.unwrap_or(Message::Compared(revision, Err(Failure::Revision))),
    )
}

pub(crate) fn mark(request: MarkRequest, marks: Marks) -> Task<Message> {
    let revision = request.revision;
    Task::perform(
        background(move || {
            marked(
                &request.before.0,
                &request.after.0,
                request.index,
                request.difference,
                marks,
            )
        }),
        move |marked| marked.map(|marked| Message::Marked(revision, marked)),
    )
    .then(|message| message.map_or_else(Task::none, Task::done))
}

fn compared(
    revision: Uuid,
    before: &Arc<PagedDocument>,
    after: &Arc<PagedDocument>,
    selected: usize,
    marks: Marks,
) -> Message {
    let differences = compare_pages(before, after);
    let index = selected.min(differences.len().saturating_sub(1));
    let marked = differences
        .get(index)
        .map(|difference| marked(before, after, index, *difference, marks));
    Message::Compared(
        revision,
        Ok(Ready {
            before: Typeset(Arc::clone(before)),
            after: Typeset(Arc::clone(after)),
            before_names: PageNames::of(before),
            after_names: PageNames::of(after),
            differences,
            marked,
        }),
    )
}

pub(crate) fn marked(
    before: &PagedDocument,
    after: &PagedDocument,
    index: usize,
    difference: PageDifference,
    marks: Marks,
) -> Marked {
    let old = difference
        .before
        .and_then(|page| render_page(before, page, SCALE, false));
    let new = difference
        .after
        .and_then(|page| render_page(after, page, SCALE, false));
    let (old, new) = match (old, new) {
        (Some(old), Some(new)) => {
            let (old, new) = mark_differences(&old, &new, marks.removed, marks.added);
            (Some(old), Some(new))
        }
        pair => pair,
    };
    let handle = |page: presswork_typst::PageImage| {
        image::Handle::from_rgba(page.width, page.height, page.rgba)
    };
    Marked {
        index,
        before: old.map(handle),
        after: new.map(handle),
    }
}

async fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = futures::channel::oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("page-compare".to_owned())
        .spawn(move || {
            let _ = sender.send(work());
        });
    if let Err(error) = spawned {
        tracing::error!(%error, "The page compare thread did not start");
        return None;
    }
    receiver.await.ok()
}

#[cfg(test)]
mod tests {
    use iced::Settings;
    use iced_test::{Simulator, selector, simulator};
    use presswork_ui::color::LIGHT;

    use super::*;
    use crate::compiler::{Compiler, Sources};
    use crate::testing::run_task;

    const PROOFS: Uuid = Uuid::from_u128(20);

    fn typeset(text: &str) -> Arc<PagedDocument> {
        let output = Compiler::new().run_now(Sources::main(text)).unwrap();
        Arc::clone(output.analysis.unwrap().shared_document().unwrap())
    }

    fn shows(pages: &PageCompare, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(pages.view(&localizer)).find(words).is_ok()
    }

    fn ready(before: &str, after: &str) -> PageCompare {
        let mut pages = PageCompare::new(PROOFS);
        assert!(pages.start());
        let messages = run_task(compare(
            PROOFS,
            typeset(before),
            typeset(after),
            0,
            Marks::new(&LIGHT),
        ));
        for message in messages {
            pages.update(message);
        }
        pages
    }

    #[test]
    fn a_compared_page_does_not_cover_its_frame() {
        let page = image::Handle::from_rgba(200, 400, vec![255; 200 * 400 * 4]);
        let mut ui = Simulator::with_size(Settings::default(), (102.0, 600.0), framed(&page));

        let frame = ui.find(selector::id(PAGE)).unwrap().bounds();

        assert!((frame.height - 202.0).abs() < 0.5, "{frame:?}");
    }

    #[test]
    fn each_text_of_page_compare_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_new_compare_waits_then_works_and_starts_one_time() {
        let mut pages = PageCompare::new(PROOFS);
        assert!(shows(&pages, "Presswork compares the pages."));

        assert!(pages.start());
        assert!(!pages.start());
        assert!(pages.mark_request().is_none());
        assert!(pages.revision_pages().is_none());
    }

    #[test]
    fn a_failure_tells_why() {
        let mut pages = PageCompare::new(PROOFS);
        pages.update(Message::Compared(PROOFS, Err(Failure::Engine)));
        assert!(shows(
            &pages,
            "Page compare needs the built-in Typst engine and typeset pages of the document."
        ));

        pages.update(Message::Compared(PROOFS, Err(Failure::Revision)));
        assert!(shows(
            &pages,
            "Presswork cannot typeset the text of this revision."
        ));

        pages.update(Message::Compared(Uuid::nil(), Err(Failure::Engine)));
        assert!(shows(
            &pages,
            "Presswork cannot typeset the text of this revision."
        ));
    }

    #[test]
    fn same_pages_say_so() {
        let pages = ready("One.", "One.");

        assert!(shows(&pages, "The pages did not change."));
    }

    #[test]
    fn different_pages_show_side_by_side_with_their_labels() {
        let mut pages = ready(
            "One.\n#pagebreak()\nTwo.",
            "One.\n#pagebreak()\nNew.\n#pagebreak()\nTwo!",
        );

        for words in [
            "Different pages: 2",
            "Page 2",
            "Page 3 (new)",
            "Revision",
            "Now",
        ] {
            assert!(shows(&pages, words), "{words} is not shown");
        }
        assert!(pages.revision_pages().is_some());
        assert!(pages.mark_request().is_none());
    }

    #[test]
    fn a_selected_page_is_marked_and_shows_when_its_images_arrive() {
        let mut pages = ready(
            "One.\n#pagebreak()\nTwo.",
            "Uno.\n#pagebreak()\nTwo.\n#pagebreak()\nThree.",
        );
        pages.update(Message::Select(1));
        assert!(shows(&pages, "Presswork compares the pages."));

        let request = pages.mark_request().unwrap();
        assert!(pages.mark_request().is_none());
        for message in run_task(mark(request, Marks::new(&LIGHT))) {
            pages.update(message);
        }

        assert!(shows(&pages, "No page"));
        assert!(shows(&pages, "Page 3 (new)"));
        assert_eq!(
            pages.revision_pages().map(|(_, _, selected)| selected),
            Some(1)
        );
    }
}
