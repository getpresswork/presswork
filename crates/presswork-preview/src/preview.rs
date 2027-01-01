use std::collections::{BTreeSet, HashMap, HashSet};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use iced::alignment::{Horizontal, Vertical};
use iced::futures::channel::oneshot;
use iced::widget::scrollable::{AbsoluteOffset, Direction, Viewport as ScrollView};
use iced::widget::{
    Column, button, column, container, float, image, opaque, operation, pin, responsive, row, rule,
    space, stack, tooltip,
};
use iced::{Border, Color, Element, Fill, Point, Rectangle, Size, Task, Vector};
use presswork_typst::{
    Analysis, Grid, Insets, Output, PageNames, PagePoint, PagedDocument, Resized, Severity,
    page_key, page_sizes, render_page,
};
use presswork_ui::color::LIGHT;
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::middle::keeps_the_middle;
use presswork_ui::number_field::number_field;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{scrollable, scrollbar, small_button, text};
use presswork_ui::zoom::{percent, zoom as zoom_area};
use presswork_ui::{font, font_size, line_height, size, space as gap};

use crate::page::page_area;
use crate::picture_frame::{PictureFrames, Place, picture_frames};

const PAGES: &str = "preview-pages";
const THUMBNAILS: &str = "preview-thumbnails";
const SHOWN_MARGIN: f32 = 1.0 / 6.0;
const SHOWN_AT: f32 = 1.0 / 3.0;
const PX_PER_PT: f32 = 96.0 / 72.0;
const STEPS: [u16; 11] = [25, 50, 67, 75, 90, 100, 125, 150, 200, 300, 400];
const FULL_SIZE: u16 = 100;
const PADDING: f32 = 32.0;
const PAGE_GAP: f32 = 24.0;
const SCROLLBAR_SPACE: f32 = 12.0;
const EMPTY_WIDTH: f32 = 320.0;
const PERCENT_WIDTH: f32 = 48.0;
const ONE_ROW_TOOLBAR: f32 = 322.0;
const COMMENT_TOOL: f32 = 32.0;
const COMMENT_SIZE: f32 = 24.0;
const THUMBNAIL_WIDTH: f32 = 72.0;
const THUMBNAIL_STRIP: f32 = 120.0;
const THUMBNAIL_NUMBER: f32 = 15.0;
const PROBLEM_PADDING: f32 = 2.0;
const PROBLEM_BORDER: f32 = 1.5;
const PROBLEM_RADIUS: f32 = 2.0;
const PROBLEM_FILL_ALPHA: f32 = 0.12;
const WIDE_PROBLEM: f32 = 640.0;
const TIP_WIDTH: f32 = 320.0;
/// The newest of these can still load when the page changes again.
const KEPT_BELOW: usize = 2;
const TIP_DELAY: std::time::Duration = std::time::Duration::from_millis(500);
pub const PROBLEM_WAIT: std::time::Duration = std::time::Duration::from_secs(1);
const GRID_LINE: f32 = 1.0;
const GRID_SPACING: f32 = 2.0;
const NEAR_SCREENS: f32 = 1.0;
const FIRST_PAGES: usize = 3;
const KEPT_IMAGES: usize = 32;
const KEPT_AROUND: usize = 8;
const KEPT_THUMBNAILS: usize = 128;
const THUMBNAILS_AT_ONCE: usize = 8;
const THUMBNAIL_SCALE: f32 = 2.0;
const NOTE_WIDTH: f32 = 300.0;
/// A lower free space has its note above it.
const NOTE_HEIGHT: f32 = 110.0;

#[derive(Debug, Clone, PartialEq)]
pub struct ProblemMark {
    pub page: usize,
    pub area: presswork_typst::Area,
    pub text: String,
    pub severity: Severity,
}

/// The free space that a person clicked, and why it is there.
#[derive(Debug, Clone, PartialEq)]
pub struct PageNote {
    pub page: usize,
    pub area: presswork_typst::Area,
    pub text: String,
    /// The words of the button that shows the content in the source.
    pub show: Option<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CommentMark {
    pub id: u128,
    pub point: PagePoint,
    pub text: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Pointer {
    #[default]
    Read,
    Comment,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Zoom {
    #[default]
    FitWidth,
    Percent(u16),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Arrangement {
    #[default]
    Pages,
    Spreads,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Visibility {
    #[default]
    Shown,
    Hidden,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    ZoomIn,
    ZoomOut,
    /// A percentage of the full size.
    ZoomTo(u16),
    ZoomBy(f32),
    FitWidth,
    Spreads,
    Guides,
    Thumbnails,
    GoToPage(usize),
    ShowProblem,
    ProblemLasts(u64),
    ProblemMarks,
    Comments,
    OpenComment(u128),
    ShowGapSource,
    CloseNote,
    Locks,
    Detach,
    Attach,
    Click(PagePoint),
    /// The menu opens for this point of a page.
    Menu(PagePoint),
    GoToSource(PagePoint),
    CommentAt(PagePoint),
    LockPage(usize),
    /// A person pulled a corner of a picture.
    Resize(Resized),
    Scrolled(Viewport),
    ThumbnailsScrolled(f32),
}

#[derive(Debug, Clone, Default)]
pub struct Words {
    pub empty: String,
    pub old_pages: String,
    pub page_list: String,
    pub spreads: String,
    pub guides: String,
    pub problem_marks: String,
    pub locks: String,
    pub smaller: String,
    pub larger: String,
    pub fit_width: String,
    /// The sign after the number of the zoom, with its space.
    pub percent: String,
    pub detach: String,
    pub attach: String,
    pub go_to_source: String,
    pub comment_here: String,
    pub lock_page: String,
    pub unlock_page: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Viewport {
    top: f32,
    height: f32,
    width: f32,
}

impl Viewport {
    #[must_use]
    pub fn new(top: f32, height: f32, width: f32) -> Self {
        Self { top, height, width }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
enum Anchor {
    Top,
    Row { page: usize, within: f32 },
}

impl From<ScrollView> for Viewport {
    fn from(viewport: ScrollView) -> Self {
        let bounds = viewport.bounds();
        Self {
            top: viewport.absolute_offset().y,
            height: bounds.height,
            width: bounds.width,
        }
    }
}

#[derive(Debug, Clone)]
struct Page {
    image: Option<image::Handle>,
    width: f32,
    height: f32,
    bleed: Insets,
    margin: Option<Insets>,
}

impl Page {
    fn thumbnail_height(&self) -> f32 {
        self.height / self.width.max(1.0) * THUMBNAIL_WIDTH
    }
}

#[derive(Debug, Clone, Default)]
pub struct Rendered {
    keys: Vec<ImageKey>,
    images: Vec<(ImageKey, presswork_typst::PageImage)>,
    /// The number of the drawing whose images had time to load.
    loaded: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum ImageSize {
    Page,
    Thumbnail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
struct ImageKey {
    page: u128,
    size: ImageSize,
}

#[derive(Debug, Clone, Copy)]
struct Wanted {
    index: usize,
    key: ImageKey,
    pixel_per_pt: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Frame {
    scale: f32,
    width: f32,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
enum Layout {
    #[default]
    Shown,
    /// The window does not show it yet, and the preview keeps the place of the reader.
    Changed,
}

#[derive(Debug, Clone, Default)]
struct CompileProblem {
    text: Option<String>,
    lasts: bool,
    run: u64,
}

#[derive(Debug, Clone, Default)]
pub struct Preview {
    pages: Vec<Page>,
    document: Option<Arc<PagedDocument>>,
    /// The source of the pages, if a person can change the pictures on them.
    analysis: Option<Analysis>,
    images: HashMap<ImageKey, image::Handle>,
    /// The last images of each page that changed. They stay below the new image,
    /// because the page is white until that one is drawn and loaded.
    before: HashMap<(usize, ImageSize), Vec<image::Handle>>,
    drawings: u64,
    pending: HashSet<ImageKey>,
    pixel_per_pt: f32,
    zoom: Zoom,
    arrangement: Arrangement,
    thumbnails: bool,
    thumbnails_top: f32,
    guides: bool,
    problem: CompileProblem,
    detached: bool,
    viewport: Option<Viewport>,
    mark: Option<(PagePoint, Instant)>,
    problem_marks: Vec<ProblemMark>,
    problem_marks_visibility: Visibility,
    comment_tool: Option<String>,
    pointer: Pointer,
    comment_marks: Vec<CommentMark>,
    menu: Option<PagePoint>,
    anchor: Option<Anchor>,
    layout: Layout,
    baseline_grid: Option<Grid>,
    page_marks: PageMarks,
    page_names: PageNames,
    note: Option<PageNote>,
}

/// Pages with a mark in the page list. The numbers are the indexes of the pages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct PageMarks {
    locked: BTreeSet<usize>,
    /// The locked pages that changed.
    changed: BTreeSet<usize>,
    /// The pages that the last edit changed.
    edited: BTreeSet<usize>,
}

impl Preview {
    pub fn set_note(&mut self, note: Option<PageNote>) {
        self.note = note;
    }

    #[must_use]
    pub fn note(&self) -> Option<&PageNote> {
        self.note.as_ref()
    }

    pub fn set_page_marks(&mut self, locked: Vec<usize>, changed: Vec<usize>, edited: Vec<usize>) {
        self.page_marks = PageMarks {
            locked: locked.into_iter().collect(),
            changed: changed.into_iter().collect(),
            edited: edited.into_iter().collect(),
        };
    }

    pub fn set_baseline_grid(&mut self, grid: Option<Grid>) {
        self.baseline_grid = grid;
    }

    #[must_use]
    pub fn baseline_grid(&self) -> Option<Grid> {
        self.baseline_grid
    }

    fn grid_on(&self, page: usize, scale: f32) -> Vec<Rectangle> {
        let (Some(grid), Some(shown)) = (
            self.baseline_grid.filter(|_| self.guides),
            self.pages.get(page),
        ) else {
            return Vec::new();
        };
        let ratio = PX_PER_PT * scale;
        let step = to_f32(grid.step);
        if step * ratio < GRID_SPACING {
            return Vec::new();
        }
        let bleed = shown.bleed;
        let height = shown.height - bleed.top - bleed.bottom;
        let width = (shown.width - bleed.left - bleed.right) * ratio;
        let mut lines = Vec::new();
        let margin = shown.margin.unwrap_or_default();
        let mut y = to_f32(grid.first_line(f64::from(margin.top)));
        while y <= height {
            if y >= 0.0 {
                lines.push(Rectangle::new(
                    Point::new(bleed.left * ratio, (y + bleed.top) * ratio),
                    Size::new(width, GRID_LINE),
                ));
            }
            y += step;
        }
        lines
    }

    /// Keeps the place on the pages in the next layout. The scroll area reports its new
    /// position before the window shows that layout, so `layout_shown` must follow.
    pub fn keep_position(&mut self) {
        self.layout = Layout::Changed;
    }

    #[must_use]
    pub fn keeps_position(&self) -> bool {
        self.layout == Layout::Changed
    }

    pub fn layout_shown(&mut self) {
        self.layout = Layout::Shown;
    }

    pub fn scrolled<T>(&mut self, viewport: Viewport) -> Task<T> {
        let before = self.current_page();
        // Before the pages are back at their place, a different page can be in the view.
        if let Some(top) = self.restore_target(viewport) {
            return scroll_task(PAGES, top);
        }
        self.follow_in_thumbnails(before)
            .map_or_else(Task::none, |top| scroll_task(THUMBNAILS, top))
    }

    /// Moves the thumbnails only as far as necessary to show the new current page.
    fn follow_in_thumbnails(&mut self, before: Option<usize>) -> Option<f32> {
        let page = self.current_page().filter(|page| Some(*page) != before)?;
        let view = self.viewport?.height;
        if !self.thumbnails {
            return None;
        }
        let heights = self.thumbnail_heights();
        let above: f32 = heights[..page].iter().map(|height| height + gap::S).sum();
        let first = above;
        let last = above + heights[page] + 2.0 * gap::S - view;
        if (last..=first).contains(&self.thumbnails_top) {
            return None;
        }
        self.thumbnails_top = if self.thumbnails_top > first {
            first
        } else {
            last
        };
        Some(self.thumbnails_top)
    }

    fn restore_target(&mut self, viewport: Viewport) -> Option<f32> {
        let previous = self.viewport.replace(viewport);
        let kept = std::mem::take(&mut self.layout) == Layout::Changed;
        let resized = previous.is_some_and(|previous| {
            (previous.width - viewport.width).abs() > 0.5
                || (previous.height - viewport.height).abs() > 0.5
        });
        if (kept || resized)
            && let Some(anchor) = self.anchor
            && let Some(target) = self.anchor_top(anchor, viewport.width)
            && (target - viewport.top).abs() > 0.5
        {
            return Some(target);
        }
        self.anchor = self.anchor_at(viewport);
        None
    }

    fn anchor_at(&self, viewport: Viewport) -> Option<Anchor> {
        if viewport.top <= 0.5 {
            return Some(Anchor::Top);
        }
        let Frame { scale, .. } = self.frame(viewport.width);
        let rows = self.rows();
        let mut top = PADDING;
        for row in &rows {
            let height = self.row_height(row) * PX_PER_PT * scale + PAGE_GAP;
            if viewport.top < top + height {
                return Some(Anchor::Row {
                    page: row.start,
                    within: (viewport.top - top) / height,
                });
            }
            top += height;
        }
        rows.last().map(|row| Anchor::Row {
            page: row.start,
            within: 1.0,
        })
    }

    fn anchor_top(&self, anchor: Anchor, width: f32) -> Option<f32> {
        let Anchor::Row { page, within } = anchor else {
            return Some(0.0);
        };
        let Frame { scale, .. } = self.frame(width);
        let rows = self.rows();
        let row = rows.iter().find(|row| row.contains(&page))?;
        let height = self.row_height(row) * PX_PER_PT * scale + PAGE_GAP;
        Some((self.row_top(page, scale)? + within * height).max(0.0))
    }

    fn scroll_to<T>(&mut self, target: Option<f32>) -> Task<T> {
        let (Some(top), Some(viewport)) = (target, self.viewport) else {
            return Task::none();
        };
        self.anchor = self.anchor_at(Viewport { top, ..viewport });
        scroll_task(PAGES, top)
    }

    pub fn set_problem_marks(&mut self, marks: Vec<ProblemMark>) {
        self.problem_marks = marks;
    }

    #[must_use]
    pub fn problem_marks(&self) -> &[ProblemMark] {
        &self.problem_marks
    }

    #[must_use]
    pub fn shows_problem_marks(&self) -> bool {
        self.problem_marks_visibility == Visibility::Shown
    }

    pub fn set_comment_tool(&mut self, words: Option<String>) {
        if words.is_none() {
            self.pointer = Pointer::Read;
            self.comment_marks.clear();
        }
        self.comment_tool = words;
    }

    #[must_use]
    pub fn has_comment_tool(&self) -> bool {
        self.comment_tool.is_some()
    }

    #[must_use]
    pub fn is_commenting(&self) -> bool {
        self.pointer == Pointer::Comment
    }

    pub fn set_comment_marks(&mut self, marks: Vec<CommentMark>) {
        self.comment_marks = marks;
    }

    #[must_use]
    pub fn comment_marks(&self) -> &[CommentMark] {
        &self.comment_marks
    }

    fn comment_marks_on(&self, page: usize, scale: f32) -> Vec<(Point, &CommentMark)> {
        let Some(shown) = self.pages.get(page).filter(|_| self.is_commenting()) else {
            return Vec::new();
        };
        let ratio = PX_PER_PT * scale;
        let mut marks: Vec<&CommentMark> = self
            .comment_marks
            .iter()
            .filter(|mark| mark.point.page == page)
            .collect();
        marks.sort_by(|one, other| one.point.y.total_cmp(&other.point.y));
        let x = (shown.width * ratio - COMMENT_SIZE - gap::XS).max(0.0);
        let mut free = 0.0_f32;
        marks
            .into_iter()
            .map(|mark| {
                let line = (to_f32(mark.point.y) + shown.bleed.top) * ratio;
                let y = (line - COMMENT_SIZE * 0.75).max(free);
                free = y + COMMENT_SIZE + gap::XXS;
                (Point::new(x, y), mark)
            })
            .collect()
    }

    fn note_on<'a, Message: Clone + 'a>(
        &'a self,
        page: usize,
        scale: f32,
        on_action: impl Fn(Action) -> Message,
    ) -> Option<Element<'a, Message>> {
        let note = self.note.as_ref().filter(|note| note.page == page)?;
        let shown = self.pages.get(page)?;
        let ratio = PX_PER_PT * scale;
        let area = Rectangle::new(
            Point::new(
                (to_f32(note.area.x) + shown.bleed.left) * ratio,
                (to_f32(note.area.y) + shown.bleed.top) * ratio,
            ),
            Size::new(
                to_f32(note.area.width) * ratio,
                to_f32(note.area.height) * ratio,
            ),
        );
        let space = container(space())
            .width(area.width)
            .height(area.height)
            .style(|_| marked_area(LIGHT.accent));
        let close = tool_button(Icon::X).on_press(on_action(Action::CloseNote));
        let words = text(note.text.as_str()).size(font_size::SMALL);
        let show = note.show.as_ref().map(|words| {
            small_button(words.clone(), style::secondary).on_press(on_action(Action::ShowGapSource))
        });
        let card = container(
            row![column![words].push(show).spacing(gap::S).width(Fill), close].spacing(gap::S),
        )
        .max_width(NOTE_WIDTH)
        .padding(gap::S)
        .style(style::popup);
        let width = shown.width * ratio;
        let (top, bottom, side) = if area.height >= NOTE_HEIGHT {
            (area.y, area.y + area.height, Vertical::Center)
        } else if area.y >= NOTE_HEIGHT {
            (0.0, area.y - gap::XS, Vertical::Bottom)
        } else {
            let top = area.y + area.height + gap::XS;
            (top, shown.height * ratio, Vertical::Top)
        };
        let reach = area.height;
        let card = float(opaque(card))
            .translate(move |card, shown| Vector::new(0.0, shift_into(card, shown, reach)));
        let card = container(card)
            .width(width)
            .height(bottom - top)
            .padding([0.0, gap::S])
            .align_x(Horizontal::Center)
            .align_y(side);
        Some(
            stack![
                pin(space).position(area.position()),
                pin(card).position(Point::new(0.0, top)),
            ]
            .into(),
        )
    }

    fn problem_marks_on(&self, page: usize, scale: f32) -> Vec<(Rectangle, &ProblemMark)> {
        let Some(shown) = self.pages.get(page).filter(|_| self.shows_problem_marks()) else {
            return Vec::new();
        };
        let ratio = PX_PER_PT * scale;
        let bounds = Rectangle::new(
            Point::ORIGIN,
            Size::new(shown.width * ratio, shown.height * ratio),
        );
        self.problem_marks
            .iter()
            .filter(|mark| mark.page == page)
            .filter_map(|mark| {
                let area = mark.area;
                let marked = Rectangle::new(
                    Point::new(
                        (to_f32(area.x) + shown.bleed.left) * ratio - PROBLEM_PADDING,
                        (to_f32(area.y) + shown.bleed.top) * ratio - PROBLEM_PADDING,
                    ),
                    Size::new(
                        to_f32(area.width) * ratio + 2.0 * PROBLEM_PADDING,
                        to_f32(area.height) * ratio + 2.0 * PROBLEM_PADDING,
                    ),
                );
                marked.intersection(&bounds).map(|visible| (visible, mark))
            })
            .collect()
    }

    pub fn show(&mut self, output: &Output, pixel_per_pt: f32) {
        self.pixel_per_pt = pixel_per_pt;
        self.note = None;
        if output.has_pages() {
            self.page_names = output
                .analysis
                .as_ref()
                .map_or_else(PageNames::default, |analysis| analysis.page_names().clone());
        }
        self.analysis.clone_from(&output.analysis);
        let shown = self.shown_images();
        if let Some(pages) = &output.pages {
            self.document = None;
            self.images.clear();
            self.pending.clear();
            self.pages = pages
                .iter()
                .map(|page| Page {
                    image: Some(image::Handle::from_rgba(
                        page.width,
                        page.height,
                        page.rgba.clone(),
                    )),
                    width: pixels(page.width) / pixel_per_pt,
                    height: pixels(page.height) / pixel_per_pt,
                    bleed: page.bleed,
                    margin: None,
                })
                .collect();
        } else if let Some(document) = output.analysis.as_ref().and_then(Analysis::shared_document)
        {
            self.document = Some(Arc::clone(document));
            self.layout_pages();
        }
        self.drawings += 1;
        self.before = shown
            .into_iter()
            .filter_map(|((index, size), mut images)| {
                let new = self.image(index, size).map(|image| image.id());
                images.retain(|image| Some(image.id()) != new);
                (!images.is_empty()).then_some(((index, size), images))
            })
            .collect();
    }

    /// The pictures keep their size until the next pages.
    pub fn hold_pictures(&mut self) {
        self.analysis = None;
    }

    fn shown_images(&self) -> HashMap<(usize, ImageSize), Vec<image::Handle>> {
        let height = self.viewport.map_or(0.0, |viewport| viewport.height);
        let thumbnails = if self.thumbnails {
            self.thumbnails_near(height, 0.0)
        } else {
            0..0
        };
        self.near_pages()
            .map(|index| (index, ImageSize::Page))
            .chain(thumbnails.map(|index| (index, ImageSize::Thumbnail)))
            .map(|(index, size)| {
                let mut images = self.before.get(&(index, size)).cloned().unwrap_or_default();
                images.extend(self.image(index, size));
                images.drain(..images.len().saturating_sub(KEPT_BELOW));
                ((index, size), images)
            })
            .collect()
    }

    fn layout_pages(&mut self) {
        let Some(document) = &self.document else {
            return;
        };
        self.pages = page_sizes(document, self.guides)
            .into_iter()
            .map(|size| Page {
                image: None,
                width: size.width,
                height: size.height,
                bleed: size.bleed,
                margin: Some(size.margin),
            })
            .collect();
    }

    fn near_pages(&self) -> Range<usize> {
        let Some(viewport) = self.viewport else {
            return 0..self.pages.len().min(FIRST_PAGES);
        };
        let Frame { scale, .. } = self.frame(viewport.width);
        let rows = self.rows();
        let near = near(
            &self.heights(&rows, scale),
            PAGE_GAP,
            viewport,
            NEAR_SCREENS,
        );
        let pages = rows.get(near).unwrap_or_default();
        match (pages.first(), pages.last()) {
            (Some(first), Some(last)) => first.start..last.end,
            _ => 0..0,
        }
    }

    fn heights(&self, rows: &[Range<usize>], scale: f32) -> Vec<f32> {
        rows.iter()
            .map(|row| self.row_height(row) * PX_PER_PT * scale)
            .collect()
    }

    fn missing(&self) -> Vec<Wanted> {
        self.near_pages()
            .filter_map(|index| self.missing_image(index, ImageSize::Page))
            .collect()
    }

    fn missing_thumbnails(&self) -> Vec<Wanted> {
        let Some(viewport) = self.viewport.filter(|_| self.thumbnails) else {
            return Vec::new();
        };
        let seen = self.thumbnails_near(viewport.height, 0.0);
        let near = self.thumbnails_near(viewport.height, NEAR_SCREENS);
        seen.clone()
            .chain(seen.end..near.end)
            .chain(near.start..seen.start)
            .filter_map(|index| self.missing_image(index, ImageSize::Thumbnail))
            .collect()
    }

    fn missing_image(&self, index: usize, size: ImageSize) -> Option<Wanted> {
        let key = self.image_key(index, size)?;
        let pixel_per_pt = match size {
            ImageSize::Page => self.pixel_per_pt,
            ImageSize::Thumbnail => {
                THUMBNAIL_WIDTH * THUMBNAIL_SCALE / self.pages.get(index)?.width.max(1.0)
            }
        };
        (!self.images.contains_key(&key)).then_some(Wanted {
            index,
            key,
            pixel_per_pt,
        })
    }

    fn image_key(&self, index: usize, size: ImageSize) -> Option<ImageKey> {
        let page = page_key(self.document.as_ref()?, index, self.guides)?;
        Some(ImageKey { page, size })
    }

    /// Draws the images that the view needs. The thumbnails come in small groups
    /// on their own thread, so they do not delay the pages.
    pub fn render<T: Send + 'static>(
        &mut self,
        on_rendered: impl Fn(Rendered) -> T + Clone + Send + 'static,
    ) -> Task<T> {
        let mut pages = self.missing();
        pages.retain(|wanted| !self.pending.contains(&wanted.key));
        let mut thumbnails = Vec::new();
        if !self
            .pending
            .iter()
            .any(|key| key.size == ImageSize::Thumbnail)
        {
            thumbnails = self.missing_thumbnails();
            thumbnails.truncate(THUMBNAILS_AT_ONCE);
        }
        Task::batch([
            self.start(pages, on_rendered.clone()),
            self.start(thumbnails, on_rendered.clone()),
            self.forget_before(on_rendered),
        ])
    }

    /// Without this, each changed page uses the memory of two images.
    fn forget_before<T: Send + 'static>(
        &self,
        on_rendered: impl Fn(Rendered) -> T + Send + 'static,
    ) -> Task<T> {
        if self.before.is_empty() || !self.pending.is_empty() {
            return Task::none();
        }
        let loaded = Rendered {
            loaded: Some(self.drawings),
            ..Rendered::default()
        };
        let new = self.before.keys();
        let new = new.filter_map(|&(index, size)| self.image(index, size));
        crate::loaded(new).map(move |()| on_rendered(loaded.clone()))
    }

    fn start<T: Send + 'static>(
        &mut self,
        wanted: Vec<Wanted>,
        on_rendered: impl Fn(Rendered) -> T + Send + 'static,
    ) -> Task<T> {
        let Some(document) = self.document.clone().filter(|_| !wanted.is_empty()) else {
            return Task::none();
        };
        let keys: Vec<ImageKey> = wanted.iter().map(|wanted| wanted.key).collect();
        self.pending.extend(keys.iter().copied());
        let bleed = self.guides;
        let (sender, receiver) = oneshot::channel();
        let spawned = presswork_typst::thread("page-images").spawn(move || {
            let _ = sender.send(draw(&document, &wanted, bleed));
        });
        if spawned.is_err() {
            for key in &keys {
                self.pending.remove(key);
            }
            return Task::none();
        }
        Task::perform(
            async move {
                receiver.await.unwrap_or(Rendered {
                    keys,
                    ..Rendered::default()
                })
            },
            on_rendered,
        )
    }

    pub fn rendered(&mut self, rendered: Rendered) {
        if let Some(drawing) = rendered.loaded {
            if drawing == self.drawings {
                self.before.clear();
            }
            return;
        }
        self.drawings += 1;
        for key in &rendered.keys {
            self.pending.remove(key);
        }
        for (key, page) in rendered.images {
            self.images.insert(
                key,
                image::Handle::from_rgba(page.width, page.height, page.rgba),
            );
        }
        self.evict();
    }

    pub fn render_now(&mut self) -> usize {
        let mut wanted = self.missing();
        wanted.extend(self.missing_thumbnails());
        let Some(document) = self.document.clone() else {
            return 0;
        };
        let rendered = draw(&document, &wanted, self.guides);
        let count = rendered.images.len();
        self.rendered(rendered);
        count
    }

    fn evict(&mut self) {
        let count = |size| self.images.keys().filter(|key| key.size == size).count();
        let many_pages = count(ImageSize::Page) > KEPT_IMAGES;
        let many_thumbnails = count(ImageSize::Thumbnail) > KEPT_THUMBNAILS;
        if !many_pages && !many_thumbnails {
            return;
        }
        let near = self.near_pages();
        let pages = near.start.saturating_sub(KEPT_AROUND)..(near.end + KEPT_AROUND);
        let height = self.viewport.map_or(0.0, |viewport| viewport.height);
        let thumbnails = self.thumbnails_near(height, NEAR_SCREENS);
        let kept: HashSet<ImageKey> = pages
            .map(|index| (index, ImageSize::Page))
            .chain(thumbnails.map(|index| (index, ImageSize::Thumbnail)))
            .filter_map(|(index, size)| self.image_key(index, size))
            .collect();
        self.images.retain(|key, _| {
            kept.contains(key)
                || match key.size {
                    ImageSize::Page => !many_pages,
                    ImageSize::Thumbnail => !many_thumbnails,
                }
        });
    }

    fn page_image(&self, index: usize) -> Option<image::Handle> {
        let page = self.pages.get(index)?;
        if let Some(image) = &page.image {
            return Some(image.clone());
        }
        let key = self.image_key(index, ImageSize::Page)?;
        self.images.get(&key).cloned()
    }

    fn image(&self, index: usize, size: ImageSize) -> Option<image::Handle> {
        match size {
            ImageSize::Page => self.page_image(index),
            ImageSize::Thumbnail => self.thumbnail_image(index),
        }
    }

    fn sheet<'a, Message: 'a>(
        &self,
        index: usize,
        size: ImageSize,
        bounds: Size,
    ) -> Element<'a, Message> {
        let before = self.before.get(&(index, size)).into_iter().flatten();
        sheet(before.cloned().chain(self.image(index, size)), bounds)
    }

    fn thumbnail_image(&self, index: usize) -> Option<image::Handle> {
        let key = self.image_key(index, ImageSize::Thumbnail);
        key.and_then(|key| self.images.get(&key).cloned())
            .or_else(|| self.page_image(index))
    }

    #[cfg(test)]
    fn drawn(&self) -> usize {
        self.images.len()
    }

    #[must_use = "send the action after `PROBLEM_WAIT`"]
    pub fn set_problem(&mut self, problem: Option<String>) -> Option<Action> {
        let is_new = problem.is_some() && self.problem.text.is_none();
        self.problem.lasts &= problem.is_some();
        self.problem.text = problem;
        is_new.then(|| {
            self.problem.run += 1;
            Action::ProblemLasts(self.problem.run)
        })
    }

    #[must_use]
    pub fn shown_problem(&self) -> Option<&str> {
        self.problem.text.as_deref().filter(|_| self.problem.lasts)
    }

    pub fn set_detached(&mut self, detached: bool) {
        self.detached = detached;
    }

    #[must_use]
    pub fn document(&self) -> Option<&Arc<PagedDocument>> {
        self.document.as_ref()
    }

    #[must_use]
    pub fn page_count(&self) -> usize {
        self.pages.len()
    }

    #[must_use]
    pub fn zoom(&self) -> Zoom {
        self.zoom
    }

    #[must_use]
    pub fn marked(&self) -> Option<PagePoint> {
        self.mark.map(|(point, _)| point)
    }

    #[must_use]
    pub fn arrangement(&self) -> Arrangement {
        self.arrangement
    }

    #[must_use]
    pub fn guides(&self) -> bool {
        self.guides
    }

    fn trim_on(&self, page: usize, scale: f32) -> Option<Rectangle> {
        let page = self.pages.get(page).filter(|_| self.guides)?;
        let bleed = page.bleed;
        if bleed == Insets::default() {
            return None;
        }
        let ratio = PX_PER_PT * scale;
        Some(Rectangle::new(
            Point::new(bleed.left * ratio, bleed.top * ratio),
            Size::new(
                (page.width - bleed.left - bleed.right) * ratio,
                (page.height - bleed.top - bleed.bottom) * ratio,
            ),
        ))
    }

    fn text_area_on(&self, page: usize, scale: f32) -> Option<Rectangle> {
        let page = self.pages.get(page).filter(|_| self.guides)?;
        let (bleed, margin) = (page.bleed, page.margin?);
        let left = bleed.left + margin.left;
        let top = bleed.top + margin.top;
        let ratio = PX_PER_PT * scale;
        Some(Rectangle::new(
            Point::new(left * ratio, top * ratio),
            Size::new(
                (page.width - left - bleed.right - margin.right).max(0.0) * ratio,
                (page.height - top - bleed.bottom - margin.bottom).max(0.0) * ratio,
            ),
        ))
    }

    fn rows(&self) -> Vec<std::ops::Range<usize>> {
        let count = self.pages.len();
        match self.arrangement {
            Arrangement::Pages => (0..count).map(|index| index..index + 1).collect(),
            Arrangement::Spreads => {
                let mut rows = Vec::new();
                if count > 0 {
                    rows.push(0..1);
                }
                let mut start = 1;
                while start < count {
                    rows.push(start..(start + 2).min(count));
                    start += 2;
                }
                rows
            }
        }
    }

    fn page_target(&self, page: usize) -> Option<f32> {
        let viewport = self.viewport?;
        let Frame { scale, .. } = self.frame(viewport.width);
        Some((self.row_top(page, scale)? - PAGE_GAP / 2.0).max(0.0))
    }

    #[must_use]
    pub fn current_page(&self) -> Option<usize> {
        let viewport = self.viewport?;
        let Frame { scale, .. } = self.frame(viewport.width);
        let middle = viewport.top + viewport.height / 2.0;
        let rows = self.rows();
        let mut bottom = PADDING;
        for row in &rows {
            bottom += self.row_height(row) * PX_PER_PT * scale + PAGE_GAP;
            if middle < bottom {
                return Some(row.start);
            }
        }
        rows.last().map(|row| row.start)
    }

    fn row_height(&self, row: &std::ops::Range<usize>) -> f32 {
        self.pages[row.clone()]
            .iter()
            .map(|page| page.height)
            .fold(0.0, f32::max)
    }

    fn row_top(&self, page: usize, scale: f32) -> Option<f32> {
        let rows = self.rows();
        let row = rows.iter().position(|row| row.contains(&page))?;
        let above: f32 = rows[..row]
            .iter()
            .map(|row| self.row_height(row) * PX_PER_PT * scale + PAGE_GAP)
            .sum();
        Some(PADDING + above)
    }

    pub fn perform(&mut self, action: &Action) {
        let width = self.viewport.map_or(0.0, |viewport| viewport.width);
        let current = match self.zoom {
            Zoom::FitWidth if width <= 0.0 => f32::from(FULL_SIZE),
            _ => self.frame(width).scale * f32::from(FULL_SIZE),
        };
        let is_same = |step: u16| (f32::from(step) - current).abs() < 0.5;
        let zoom = match *action {
            Action::FitWidth => Zoom::FitWidth,
            Action::ZoomTo(percent) => Zoom::Percent(percent),
            Action::ZoomBy(factor) => Zoom::Percent(percent(current, factor)),
            Action::ZoomIn => STEPS
                .into_iter()
                .find(|&step| f32::from(step) > current && !is_same(step))
                .map_or(self.zoom, Zoom::Percent),
            Action::ZoomOut => STEPS
                .into_iter()
                .rev()
                .find(|&step| f32::from(step) < current && !is_same(step))
                .map_or(self.zoom, Zoom::Percent),
            Action::Scrolled(viewport) => {
                let _ = self.restore_target(viewport);
                return;
            }
            Action::Spreads => {
                self.arrangement = match self.arrangement {
                    Arrangement::Pages => Arrangement::Spreads,
                    Arrangement::Spreads => Arrangement::Pages,
                };
                self.keep_position();
                return;
            }
            Action::Thumbnails => {
                let _ = self.toggle_thumbnails();
                return;
            }
            Action::ThumbnailsScrolled(top) => {
                self.thumbnails_top = top;
                return;
            }
            Action::Guides => {
                self.guides = !self.guides;
                self.layout_pages();
                return;
            }
            Action::ProblemLasts(run) => {
                self.problem.lasts |= run == self.problem.run && self.problem.text.is_some();
                return;
            }
            Action::ProblemMarks => {
                self.problem_marks_visibility = match self.problem_marks_visibility {
                    Visibility::Shown => Visibility::Hidden,
                    Visibility::Hidden => Visibility::Shown,
                };
                return;
            }
            Action::Comments => {
                self.pointer = match self.pointer {
                    Pointer::Read if self.has_comment_tool() => Pointer::Comment,
                    Pointer::Read | Pointer::Comment => Pointer::Read,
                };
                return;
            }
            Action::Menu(point) => {
                self.menu = Some(point);
                return;
            }
            Action::GoToPage(_)
            | Action::GoToSource(_)
            | Action::CommentAt(_)
            | Action::LockPage(_)
            | Action::Resize(_)
            | Action::OpenComment(_)
            | Action::ShowProblem
            | Action::ShowGapSource
            | Action::CloseNote
            | Action::Locks
            | Action::Detach
            | Action::Attach
            | Action::Click(_) => return,
        };
        if zoom != self.zoom {
            self.zoom = zoom;
            self.keep_position();
        }
    }

    /// Shows or hides the thumbnails. The list opens with the current page in the
    /// middle.
    pub fn show_or_hide_thumbnails<T>(&mut self) -> Task<T> {
        self.toggle_thumbnails()
            .map_or_else(Task::none, |top| scroll_task(THUMBNAILS, top))
    }

    fn toggle_thumbnails(&mut self) -> Option<f32> {
        self.thumbnails = !self.thumbnails;
        self.thumbnails_top = self.current_thumbnail_top();
        self.images.retain(|key, _| key.size == ImageSize::Page);
        self.thumbnails.then_some(self.thumbnails_top)
    }

    fn current_thumbnail_top(&self) -> f32 {
        let (Some(viewport), Some(page)) = (self.viewport, self.current_page()) else {
            return 0.0;
        };
        let heights = self.thumbnail_heights();
        let above: f32 = heights[..page].iter().map(|height| height + gap::S).sum();
        let middle = gap::S + above + heights[page] / 2.0;
        let end = height_of(&heights, gap::S) + 2.0 * gap::S - viewport.height;
        (middle - viewport.height / 2.0).min(end).max(0.0)
    }

    /// Returns the point at a part of the width and the height of a page.
    #[must_use]
    pub fn point_at(&self, page: usize, across: f64, down: f64) -> Option<PagePoint> {
        let shown = self.pages.get(page)?;
        let bleed = shown.bleed;
        Some(PagePoint {
            page,
            x: f64::from(shown.width - bleed.left - bleed.right) * across,
            y: f64::from(shown.height - bleed.top - bleed.bottom) * down,
        })
    }

    pub fn go_to_page<T>(&mut self, page: usize) -> Task<T> {
        let target = self.page_target(page);
        self.scroll_to(target)
    }

    pub fn show_point<T>(&mut self, point: PagePoint, now: Instant) -> Task<T> {
        self.mark = Some((point, now));
        let target = self.scroll_target(point);
        self.scroll_to(target)
    }

    /// Marks a place and moves it to the same height of the pane each time, also if the
    /// place was already in the pane.
    pub fn go_to_point<T>(&mut self, point: PagePoint, now: Instant) -> Task<T> {
        self.mark = Some((point, now));
        let target = self.point_top(point).and_then(|y| self.top_for(y));
        self.scroll_to(target)
    }

    fn scroll_target(&self, point: PagePoint) -> Option<f32> {
        let viewport = self.viewport?;
        let y = self.point_top(point)?;
        let margin = viewport.height * SHOWN_MARGIN;
        if y >= viewport.top + margin && y <= viewport.top + viewport.height - margin {
            return None;
        }
        self.top_for(y)
    }

    fn point_top(&self, point: PagePoint) -> Option<f32> {
        let Frame { scale, .. } = self.frame(self.viewport?.width);
        let top = self.pages.get(point.page)?.bleed.top;
        Some(self.row_top(point.page, scale)? + (to_f32(point.y) + top) * PX_PER_PT * scale)
    }

    fn top_for(&self, y: f32) -> Option<f32> {
        Some((y - self.viewport?.height * SHOWN_AT).max(0.0))
    }

    fn mark_on(&self, page: usize, scale: f32) -> Option<(Point, Instant)> {
        let (point, since) = self.mark?;
        let bleed = self.pages.get(page)?.bleed;
        (point.page == page).then(|| {
            let ratio = PX_PER_PT * scale;
            (
                Point::new(
                    (to_f32(point.x) + bleed.left) * ratio,
                    (to_f32(point.y) + bleed.top) * ratio,
                ),
                since,
            )
        })
    }

    pub fn view<'a, Message: Clone + 'a>(
        &'a self,
        words: Words,
        on_action: impl Fn(Action) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let body: Element<'a, Message> = if self.pages.is_empty() {
            let empty = container(
                column![
                    icon(Icon::FileText)
                        .size(size::ICON_LARGE)
                        .style(style::muted),
                    text(words.empty)
                        .style(style::muted)
                        .width(EMPTY_WIDTH)
                        .align_x(Horizontal::Center),
                ]
                .spacing(gap::S)
                .align_x(Horizontal::Center),
            )
            .center(Fill);
            let problem = self
                .shown_problem()
                .map(|problem| problem_banner(problem, None, on_action(Action::ShowProblem)));
            stack![empty].push(problem).into()
        } else {
            responsive(move |size| self.pages_view(size, &words, on_action)).into()
        };
        container(body)
            .width(Fill)
            .height(Fill)
            .style(style::page)
            .into()
    }

    fn frame(&self, viewport: f32) -> Frame {
        let available = (viewport - SCROLLBAR_SPACE).max(0.0);
        let mut widest = self.pages.iter().map(|page| page.width).fold(0.0, f32::max) * PX_PER_PT;
        if self.arrangement == Arrangement::Spreads {
            widest *= 2.0;
        }
        let scale = match self.zoom {
            Zoom::Percent(percent) => f32::from(percent) / f32::from(FULL_SIZE),
            Zoom::FitWidth if widest > 0.0 => {
                ((available - 2.0 * PADDING) / widest).clamp(0.1, 4.0)
            }
            Zoom::FitWidth => 1.0,
        };
        Frame {
            scale,
            width: available.max(widest * scale + 2.0 * PADDING),
        }
    }

    fn toolbar<'a, Message: Clone + 'a>(
        &self,
        width: f32,
        scale: f32,
        words: &Words,
        on_action: impl Fn(Action) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let current = self.current_page();
        let thumbnails = tool(
            Icon::PanelLeft,
            self.thumbnails,
            &words.page_list,
            on_action(Action::Thumbnails),
        );
        let mut marks = row![
            tool(
                Icon::BookOpen,
                self.arrangement == Arrangement::Spreads,
                &words.spreads,
                on_action(Action::Spreads)
            ),
            tool(
                Icon::Frame,
                self.guides,
                &words.guides,
                on_action(Action::Guides)
            ),
            tool(
                Icon::TriangleAlert,
                self.shows_problem_marks(),
                &words.problem_marks,
                on_action(Action::ProblemMarks)
            ),
            tool(
                Icon::Lock,
                current.is_some_and(|page| self.page_marks.locked.contains(&page)),
                &words.locks,
                on_action(Action::Locks)
            ),
        ]
        .spacing(gap::XXS);
        let mut one_row = ONE_ROW_TOOLBAR;
        if let Some(comment) = &self.comment_tool {
            one_row += COMMENT_TOOL;
            marks = marks.push(tool(
                Icon::MessageSquarePlus,
                self.is_commenting(),
                comment,
                on_action(Action::Comments),
            ));
        }
        let zoom = self.zoom_tools(scale, words, on_action);
        let first = row![thumbnails, space().width(Fill), marks].align_y(Vertical::Center);
        if width < one_row {
            let second = row![space().width(Fill), zoom];
            column![first, second]
                .spacing(gap::XXS)
                .padding([gap::XS, gap::S])
                .into()
        } else {
            first
                .push(zoom)
                .spacing(gap::M)
                .padding([gap::XS, gap::S])
                .into()
        }
    }

    fn zoom_tools<'a, Message: Clone + 'a>(
        &self,
        scale: f32,
        words: &Words,
        on_action: impl Fn(Action) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let window = if self.detached {
            tool(
                Icon::Columns2,
                false,
                &words.attach,
                on_action(Action::Attach),
            )
        } else {
            tool(
                Icon::ExternalLink,
                false,
                &words.detach,
                on_action(Action::Detach),
            )
        };
        let percent = scale * 100.0;
        row![
            tool(
                Icon::ZoomOut,
                false,
                &words.smaller,
                on_action(Action::ZoomOut)
            ),
            number_field(
                format!("{percent:.0}{}", words.percent),
                STEPS[0]..=STEPS[STEPS.len() - 1],
                PERCENT_WIDTH,
                style::quiet_field,
                move |percent| on_action(Action::ZoomTo(percent)),
            ),
            tool(
                Icon::ZoomIn,
                false,
                &words.larger,
                on_action(Action::ZoomIn)
            ),
            tool(
                Icon::MoveHorizontal,
                self.zoom == Zoom::FitWidth,
                &words.fit_width,
                on_action(Action::FitWidth)
            ),
            space().width(gap::S),
            window,
        ]
        .spacing(gap::XXS)
        .align_y(Vertical::Center)
        .into()
    }

    fn pages_view<'a, Message: Clone + 'a>(
        &'a self,
        size: Size,
        words: &Words,
        on_action: impl Fn(Action) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let words = Rc::new(words.clone());
        let strip = if self.thumbnails {
            THUMBNAIL_STRIP + 1.0
        } else {
            0.0
        };
        let Frame { scale, width } = self.frame(size.width - strip);
        let toolbar = self.toolbar(size.width, scale, &words, on_action);
        let slot = self.pages.iter().map(|page| page.width).fold(0.0, f32::max) * PX_PER_PT * scale;
        let rows = self.rows();
        let heights = self.heights(&rows, scale);
        let near = near(
            &heights,
            PAGE_GAP,
            Viewport {
                top: self.viewport.map_or(0.0, |viewport| viewport.top),
                height: size.height,
                width: size.width - strip,
            },
            NEAR_SCREENS,
        );
        let shown = rows[near.clone()]
            .iter()
            .map(|shown| match self.arrangement {
                Arrangement::Pages => self.page_view(shown.start, scale, &words, on_action),
                Arrangement::Spreads => {
                    let half = |index: Option<usize>, align: Horizontal| -> Element<'a, Message> {
                        let content = match index {
                            Some(index) => self.page_view(index, scale, &words, on_action),
                            None => space().into(),
                        };
                        container(content).width(slot).align_x(align).into()
                    };
                    let left = shown.clone().find(|index| index % 2 == 1);
                    let right = shown.clone().find(|index| index % 2 == 0);
                    row![half(left, Horizontal::Right), half(right, Horizontal::Left)].into()
                }
            });
        let pages = part_of_column(&heights, PAGE_GAP, near, shown)
            .padding(PADDING)
            .align_x(Horizontal::Center)
            .width(width);
        let pages = scrollable(pages)
            .id(PAGES)
            .direction(Direction::Both {
                vertical: scrollbar(),
                horizontal: scrollbar(),
            })
            .on_scroll(move |viewport| on_action(Action::Scrolled(viewport.into())))
            .width(Fill)
            .height(Fill);
        let problem = self.shown_problem().map(|problem| {
            problem_banner(
                problem,
                Some((words.old_pages.clone(), size.width >= WIDE_PROBLEM)),
                on_action(Action::ShowProblem),
            )
        });
        let pages = zoom_area(keeps_the_middle(pages), move |factor| {
            on_action(Action::ZoomBy(factor))
        });
        let pages = stack![pages].push(problem);
        let (strip, line): (Element<'a, Message>, Element<'a, Message>) = if self.thumbnails {
            (
                self.thumbnails_view(size.height, &words, on_action),
                rule::vertical(1).style(style::hairline).into(),
            )
        } else {
            (space().into(), space().into())
        };
        // The pages keep their place in the row, because iced gives the scroll
        // position of a widget to the next widget at the same place.
        column![toolbar, row![strip, line, pages]].into()
    }

    fn lock_entry<Message>(
        &self,
        page: usize,
        words: &Words,
        on_action: impl Fn(Action) -> Message,
    ) -> Entry<Message> {
        let (symbol, text) = if self.page_marks.locked.contains(&page) {
            (Icon::LockOpen, &words.unlock_page)
        } else {
            (Icon::Lock, &words.lock_page)
        };
        Entry::new(symbol, text.clone(), on_action(Action::LockPage(page)))
    }

    fn page_entries<Message>(
        &self,
        page: usize,
        words: &Words,
        on_action: impl Fn(Action) -> Message + Copy,
    ) -> Vec<Entry<Message>> {
        let Some(point) = self.menu.filter(|point| point.page == page) else {
            return Vec::new();
        };
        let source = on_action(Action::GoToSource(point));
        let mut entries = vec![Entry::new(
            Icon::CornerDownLeft,
            words.go_to_source.clone(),
            source,
        )];
        if self.has_comment_tool() {
            let comment = on_action(Action::CommentAt(point));
            let words = words.comment_here.clone();
            entries.push(Entry::new(Icon::MessageSquarePlus, words, comment));
        }
        entries.push(self.lock_entry(page, words, on_action).group());
        entries
    }

    fn thumbnails_view<'a, Message: Clone + 'a>(
        &'a self,
        view: f32,
        words: &Rc<Words>,
        on_action: impl Fn(Action) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let current = self.current_page();
        let heights = self.thumbnail_heights();
        let near = self.thumbnails_near(view, NEAR_SCREENS);
        let shown = near.clone().map(|index| {
            let height = self.pages[index].thumbnail_height();
            let bounds = Size::new(THUMBNAIL_WIDTH, height);
            let picture = self.sheet(index, ImageSize::Thumbnail, bounds);
            let number = text(self.page_names.name(index))
                .size(font_size::CAPTION)
                .line_height(line_height::CAPTION)
                .font(font::MONO)
                .height(THUMBNAIL_NUMBER);
            let thumbnail = button(
                column![picture, self.page_number(index, number.into())]
                    .spacing(gap::XS)
                    .align_x(Horizontal::Center),
            )
            .padding(gap::XS)
            .style(style::tab(current == Some(index)))
            .on_press(on_action(Action::GoToPage(index)));
            let words = Rc::clone(words);
            let entries = move || vec![self.lock_entry(index, &words, on_action)];
            container(context_menu(thumbnail, ("thumbnail", index), entries))
                .id(format!("thumbnail-{index}"))
                .into()
        });
        container(
            scrollable(
                part_of_column(&heights, gap::S, near, shown)
                    .padding(gap::S)
                    .align_x(Horizontal::Center)
                    .width(Fill),
            )
            .id(THUMBNAILS)
            .on_scroll(move |viewport| {
                on_action(Action::ThumbnailsScrolled(viewport.absolute_offset().y))
            })
            .height(Fill),
        )
        .width(THUMBNAIL_STRIP)
        .height(Fill)
        .into()
    }

    /// The number of a page in the page list with its marks.
    fn page_number<'a, Message: 'a>(
        &self,
        index: usize,
        number: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let mark =
            |symbol: Icon, tone: Tone| icon(symbol).size(size::ICON_SMALL).style(style::tone(tone));
        let marks = &self.page_marks;
        let lock = marks.locked.contains(&index).then(|| {
            let tone = if marks.changed.contains(&index) {
                Tone::Warning
            } else {
                Tone::Neutral
            };
            mark(Icon::Lock, tone)
        });
        let edited = marks
            .edited
            .contains(&index)
            .then(|| mark(Icon::PencilLine, Tone::Accent));
        row![]
            .push(lock)
            .push(number)
            .push(edited)
            .spacing(gap::XS)
            .height(THUMBNAIL_NUMBER)
            .align_y(Vertical::Center)
            .into()
    }

    fn thumbnail_heights(&self) -> Vec<f32> {
        self.pages
            .iter()
            .map(|page| page.thumbnail_height() + THUMBNAIL_NUMBER + 3.0 * gap::XS)
            .collect()
    }

    fn thumbnails_near(&self, height: f32, screens: f32) -> Range<usize> {
        let view = Viewport {
            top: self.thumbnails_top,
            height,
            width: THUMBNAIL_STRIP,
        };
        near(&self.thumbnail_heights(), gap::S, view, screens)
    }

    fn pictures_on<'a, Message: 'a>(
        &'a self,
        index: usize,
        scale: f32,
        on_action: impl Fn(Action) -> Message + 'a,
    ) -> Option<PictureFrames<'a, Message>> {
        let analysis = self
            .analysis
            .as_ref()
            .filter(|_| self.pointer == Pointer::Read)?;
        let scale = PX_PER_PT * scale;
        let bleed = self.pages[index].bleed;
        let place = Place {
            scale,
            bleed: Vector::new(bleed.left, bleed.top) * scale,
        };
        Some(picture_frames(
            (self.drawings, index),
            place,
            move || analysis.pictures(index),
            move |resized| on_action(Action::Resize(resized)),
        ))
    }

    fn page_view<'a, Message: Clone + 'a>(
        &'a self,
        index: usize,
        scale: f32,
        words: &Rc<Words>,
        on_action: impl Fn(Action) -> Message + Copy + 'a,
    ) -> Element<'a, Message> {
        let page = &self.pages[index];
        let bounds = Size::new(page.width, page.height) * (PX_PER_PT * scale);
        let content =
            container(self.sheet(index, ImageSize::Page, bounds)).id(format!("page-{index}"));
        let marks = self.problem_marks_on(index, scale);
        let content: Element<'a, Message> = if marks.is_empty() {
            content.into()
        } else {
            marks
                .into_iter()
                .enumerate()
                .fold(stack![content], |layers, (number, (bounds, mark))| {
                    layers.push(
                        pin(problem_view(
                            mark,
                            bounds.size(),
                            format!("problem-{index}-{number}"),
                        ))
                        .position(bounds.position()),
                    )
                })
                .into()
        };
        let content = stack![content].push(self.pictures_on(index, scale, on_action));
        let content = self.comment_marks_on(index, scale).into_iter().fold(
            content,
            |layers, (position, mark)| {
                layers.push(
                    pin(comment_view(mark, on_action(Action::OpenComment(mark.id))))
                        .position(position),
                )
            },
        );
        let content = content.push(self.note_on(index, scale, on_action));
        let on_page = move |point: Point| PagePoint {
            page: index,
            x: f64::from(point.x / (PX_PER_PT * scale) - page.bleed.left),
            y: f64::from(point.y / (PX_PER_PT * scale) - page.bleed.top),
        };
        let area = page_area(content, move |point| {
            on_action(Action::Click(on_page(point)))
        })
        .on_right_click(move |point| on_action(Action::Menu(on_page(point))))
        .mark(self.mark_on(index, scale))
        .trim(self.trim_on(index, scale))
        .text_area(self.text_area_on(index, scale))
        .grid(self.grid_on(index, scale));
        let words = Rc::clone(words);
        let entries = move || self.page_entries(index, &words, on_action);
        context_menu(area, ("page", index), entries)
            .without_mark()
            .into()
    }
}

#[expect(
    clippy::cast_precision_loss,
    reason = "page images are far smaller than 2^24 pixels"
)]
fn pixels(value: u32) -> f32 {
    value as f32
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "page coordinates are far below the limits of f32"
)]
fn to_f32(value: f64) -> f32 {
    value as f32
}

fn draw(document: &PagedDocument, wanted: &[Wanted], bleed: bool) -> Rendered {
    Rendered {
        keys: wanted.iter().map(|wanted| wanted.key).collect(),
        images: wanted
            .iter()
            .filter_map(|wanted| {
                render_page(document, wanted.index, wanted.pixel_per_pt, bleed)
                    .map(|page| (wanted.key, page))
            })
            .collect(),
        loaded: None,
    }
}

fn height_of(items: &[f32], spacing: f32) -> f32 {
    (items.iter().map(|height| height + spacing).sum::<f32>() - spacing).max(0.0)
}

fn sheet<'a, Message: 'a>(
    pictures: impl Iterator<Item = image::Handle>,
    bounds: Size,
) -> Element<'a, Message> {
    let empty = || space().width(bounds.width).height(bounds.height);
    let pictures = pictures.map(|picture| {
        image(picture)
            .width(bounds.width)
            .height(bounds.height)
            .into()
    });
    let edge = container(empty()).style(style::paper);
    stack![empty()].extend(pictures).push(edge).into()
}

/// The items of a column that are in the view or not more than some screens away.
fn near(items: &[f32], spacing: f32, view: Viewport, screens: f32) -> Range<usize> {
    let end = height_of(items, spacing) + 2.0 * PADDING - view.height;
    let first = view.top.min(end).max(0.0) - view.height * screens;
    let last = first + view.height * (1.0 + 2.0 * screens);
    let mut top = PADDING;
    let mut near: Option<Range<usize>> = None;
    for (index, height) in items.iter().enumerate() {
        if top > last {
            break;
        }
        top += height + spacing;
        if top >= first {
            near = Some(near.map_or(index, |near| near.start)..index + 1);
        }
    }
    near.unwrap_or(0..0)
}

/// A column that has only a part of its items and an empty space for the others.
fn part_of_column<'a, Message: 'a>(
    items: &[f32],
    spacing: f32,
    part: Range<usize>,
    shown: impl Iterator<Item = Element<'a, Message>>,
) -> Column<'a, Message> {
    let empty = |items: &[f32]| space().height(height_of(items, spacing));
    let above = (part.start > 0).then(|| empty(&items[..part.start]));
    let below = (part.end < items.len()).then(|| empty(&items[part.end..]));
    column![]
        .push(above)
        .extend(shown)
        .push(below)
        .spacing(spacing)
}

fn scroll_task<T>(area: &'static str, top: f32) -> Task<T> {
    operation::scroll_to(
        area,
        AbsoluteOffset {
            x: None,
            y: Some(top),
        },
    )
}

fn problem_view<'a, Message: 'a>(
    mark: &'a ProblemMark,
    size: Size,
    id: String,
) -> Element<'a, Message> {
    let color = match mark.severity {
        Severity::Warning => LIGHT.warning,
        Severity::Error => LIGHT.danger,
    };
    let area = container(space().width(size.width).height(size.height))
        .id(id)
        .style(move |_| marked_area(color));
    tooltip(area, tip(mark.text.as_str()), tooltip::Position::Top)
        .gap(gap::XS)
        .delay(TIP_DELAY)
        .into()
}

/// The vertical distance that brings a note into the visible part of the pages.
/// The note stays near its free space, which is `reach` high.
fn shift_into(note: Rectangle, visible: Rectangle, reach: f32) -> f32 {
    let limit = note.height + reach;
    let top = visible.y + gap::S - note.y;
    let bottom = visible.y + visible.height - gap::S - note.y - note.height;
    if top > 0.0 {
        top.min(limit)
    } else {
        bottom.clamp(-limit, 0.0)
    }
}

/// A small free space keeps at least half of its height.
fn marked_area(color: Color) -> container::Style {
    container::Style {
        background: Some(
            Color {
                a: PROBLEM_FILL_ALPHA,
                ..color
            }
            .into(),
        ),
        border: Border {
            color,
            width: PROBLEM_BORDER,
            radius: PROBLEM_RADIUS.into(),
        },
        ..container::Style::default()
    }
}

fn tool_button<'a, Message: 'a>(symbol: Icon) -> button::Button<'a, Message> {
    button(icon(symbol).size(size::ICON_SMALL))
        .padding(gap::XXS)
        .style(style::ghost)
}

fn comment_view<'a, Message: Clone + 'a>(
    mark: &'a CommentMark,
    on_press: Message,
) -> Element<'a, Message> {
    let symbol =
        button(container(icon(Icon::MessageSquareText).size(size::ICON_SMALL)).center(Fill))
            .width(COMMENT_SIZE)
            .height(COMMENT_SIZE)
            .padding(0)
            .style(style::primary)
            .on_press(on_press);
    container(tooltip(symbol, tip(mark.text.as_str()), tooltip::Position::Left).gap(gap::XS))
        .id(format!("comment-{}", mark.id))
        .into()
}

fn tip<'a, Message: 'a>(words: impl iced::widget::text::IntoFragment<'a>) -> Element<'a, Message> {
    container(
        text(words)
            .size(font_size::CAPTION)
            .line_height(line_height::CAPTION),
    )
    .max_width(TIP_WIDTH)
    .padding([gap::XXS, gap::S])
    .style(style::popup)
    .into()
}
fn tool<'a, Message: Clone + 'a>(
    symbol: Icon,
    selected: bool,
    words: &str,
    message: Message,
) -> Element<'a, Message> {
    let tool = button(icon(symbol))
        .padding(gap::XS)
        .style(style::tab(selected))
        .on_press(message);
    tooltip(tool, tip(words.to_owned()), tooltip::Position::Bottom)
        .gap(gap::XS)
        .delay(TIP_DELAY)
        .into()
}

fn problem_banner<'a, Message: Clone + 'a>(
    problem: &'a str,
    pages: Option<(String, bool)>,
    on_press: Message,
) -> Element<'a, Message> {
    let line = row![
        icon(Icon::CircleAlert)
            .size(size::ICON_SMALL)
            .style(style::tone(Tone::Danger)),
        text(problem)
            .size(font_size::SMALL)
            .width(Fill)
            .style(style::tone(Tone::Danger)),
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    let content: Element<'a, Message> = match pages {
        None => line.into(),
        Some((pages, is_wide)) => {
            let pages = text(pages).size(font_size::SMALL).style(style::muted);
            if is_wide {
                line.push(pages).into()
            } else {
                column![line, pages].spacing(gap::XXS).into()
            }
        }
    };
    button(content)
        .padding([gap::XS, gap::M])
        .width(Fill)
        .style(style::notice(Tone::Danger))
        .on_press(on_press)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_project::BaselineFrom;
    use presswork_typst::PageImage;

    use super::*;

    const EMPTY: &str = "The preview shows the pages after the first compilation.";

    fn words() -> Words {
        Words {
            empty: EMPTY.to_owned(),
            old_pages: "The pages are old.".to_owned(),
            guides: "Show the guides".to_owned(),
            ..Words::default()
        }
    }

    #[test]
    fn a_right_click_on_a_page_opens_the_commands_for_its_point() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);
        let page = iced::widget::Id::from("page-0".to_owned());
        let mut ui = simulator(preview.view(words(), |action| action));
        let place = ui.find(page).unwrap().bounds().center();
        ui.point_at(place);
        ui.simulate([iced::Event::Mouse(iced::mouse::Event::ButtonPressed(
            iced::mouse::Button::Right,
        ))]);
        let Some(Action::Menu(point)) = ui.into_messages().next() else {
            panic!("no menu");
        };

        preview.perform(&Action::Menu(point));

        let commands = |preview: &Preview| -> Vec<Action> {
            let entries = preview.page_entries(0, &words(), |action| action);
            entries
                .iter()
                .filter_map(|entry| entry.message().cloned())
                .collect()
        };
        let source = Action::GoToSource(point);
        assert_eq!(commands(&preview), [source.clone(), Action::LockPage(0)]);
        preview.set_comment_tool(Some("Comment".to_owned()));
        assert_eq!(
            commands(&preview),
            [source, Action::CommentAt(point), Action::LockPage(0)]
        );
        assert!(
            preview
                .page_entries(1, &words(), |action| action)
                .is_empty()
        );
    }

    #[test]
    fn the_menu_of_a_locked_page_unlocks_it() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);
        let mut words = words();
        words.lock_page = "Lock".to_owned();
        words.unlock_page = "Unlock".to_owned();
        let text = |preview: &Preview| {
            let entry = preview.lock_entry(0, &words, |action| action);
            entry.words().to_owned()
        };
        assert_eq!(text(&preview), "Lock");

        preview.set_page_marks(vec![0], Vec::new(), Vec::new());

        assert_eq!(text(&preview), "Unlock");
    }

    fn set_lasting_problem(preview: &mut Preview, problem: &str) {
        let action = preview.set_problem(Some(problem.to_owned())).unwrap();
        preview.perform(&action);
    }

    fn output(pages: usize) -> Output {
        Output {
            pages: Some(
                (0..pages)
                    .map(|_| PageImage {
                        width: 20,
                        height: 30,
                        rgba: vec![255; 20 * 30 * 4],
                        ..PageImage::default()
                    })
                    .collect(),
            ),
            ..Output::default()
        }
    }

    fn compiled(text: &str) -> Output {
        let world = std::sync::Mutex::new(presswork_typst::World::new(
            std::sync::Arc::new(presswork_typst::Fonts::embedded()),
            None,
        ));
        presswork_typst::analyze(&world, text)
    }

    fn small_pages(texts: &[&str]) -> Output {
        let body = texts.join("\n#pagebreak()\n");
        compiled(&format!(
            "#set page(width: 100pt, height: 50pt, bleed: 5pt)\n{body}"
        ))
    }

    #[test]
    fn pages_of_a_document_have_their_size_before_they_are_drawn() {
        let mut preview = Preview::default();

        preview.show(&small_pages(&["One.", "Two."]), 2.0);

        assert_eq!(preview.page_count(), 2);
        assert_eq!(
            (preview.pages[1].width, preview.pages[1].height),
            (100.0, 50.0)
        );
        assert_eq!(preview.drawn(), 0);
    }

    #[test]
    fn render_now_draws_only_the_pages_near_the_view() {
        let texts = vec!["Page."; 40];
        let mut preview = Preview::default();
        preview.show(&small_pages(&texts), 2.0);
        preview.perform(&Action::Scrolled(Viewport::new(0.0, 200.0, 400.0)));

        let drawn = preview.render_now();

        assert!(drawn > 0 && drawn < 40, "{drawn} pages drawn");
        assert!(preview.page_image(0).is_some());
        assert!(preview.page_image(39).is_none());
    }

    #[test]
    fn render_now_also_draws_the_pages_of_a_render_that_did_not_finish() {
        let mut preview = Preview::default();
        preview.show(&small_pages(&["One.", "Two."]), 2.0);
        drop(preview.render(|rendered| rendered));

        assert_eq!(preview.render_now(), 2);
        assert!(preview.page_image(0).is_some());
    }

    #[test]
    fn a_new_document_draws_only_the_pages_that_changed() {
        let mut preview = Preview::default();
        preview.show(&small_pages(&["One.", "Two.", "Three."]), 2.0);
        assert_eq!(preview.render_now(), 3);

        preview.show(&small_pages(&["One.", "Two.", "Four."]), 2.0);

        assert_eq!(preview.render_now(), 1);
        assert!(preview.page_image(2).is_some());
    }

    fn images_below(preview: &Preview) -> Vec<usize> {
        let mut below: Vec<usize> = preview.before.keys().map(|(index, _)| *index).collect();
        below.sort_unstable();
        below
    }

    #[test]
    fn a_changed_page_keeps_its_last_image_until_the_new_one_is_loaded() {
        let mut preview = Preview::default();
        preview.show(&small_pages(&["One.", "Two."]), 2.0);
        preview.render_now();
        let last = preview.page_image(1).unwrap().id();

        preview.show(&small_pages(&["One.", "Three."]), 2.0);
        assert!(preview.page_image(1).is_none());
        assert_eq!(images_below(&preview), [1]);
        preview.show(&small_pages(&["One.", "Four."]), 2.0);
        assert_eq!(preview.before[&(1, ImageSize::Page)][0].id(), last);
        preview.render_now();
        assert_eq!(images_below(&preview), [1]);

        let loaded = |drawing| Rendered {
            loaded: Some(drawing),
            ..Rendered::default()
        };
        preview.rendered(loaded(preview.drawings - 1));
        assert_eq!(images_below(&preview), [1]);
        preview.rendered(loaded(preview.drawings));
        assert_eq!(images_below(&preview), [0; 0]);
    }

    #[test]
    fn a_page_that_changes_fast_keeps_its_last_two_images() {
        let mut preview = Preview::default();
        let mut drawn = Vec::new();
        for text in ["One.", "Two.", "Three.", "Four."] {
            preview.show(&small_pages(&[text]), 2.0);
            preview.render_now();
            drawn.push(preview.page_image(0).unwrap().id());
        }

        let below = &preview.before[&(0, ImageSize::Page)];
        let below: Vec<_> = below.iter().map(image::Handle::id).collect();

        assert_eq!(below, drawn[1..3]);
    }

    #[test]
    fn the_last_images_go_away_after_the_new_ones_are_drawn() {
        let mut preview = Preview::default();
        preview.show(&small_pages(&["One."]), 2.0);
        preview.render_now();
        assert_eq!(preview.render(|_| ()).units(), 0);

        preview.show(&small_pages(&["Two."]), 2.0);
        preview.render_now();

        assert_eq!(preview.render(|_| ()).units(), 1);
    }

    #[test]
    fn the_guides_show_the_pages_with_their_bleed() {
        let mut preview = Preview::default();
        preview.show(&small_pages(&["One."]), 2.0);

        preview.perform(&Action::Guides);

        assert_eq!(
            (preview.pages[0].width, preview.pages[0].height),
            (110.0, 60.0)
        );
        assert_eq!(preview.render_now(), 1);
    }

    #[test]
    fn a_page_that_is_being_drawn_is_not_asked_for_again() {
        let mut preview = Preview::default();
        preview.show(&small_pages(&["One."]), 2.0);

        let first = preview.render(|_| ());
        let second = preview.render(|_| ());

        assert!(first.units() > 0);
        assert_eq!(second.units(), 0);
    }

    #[test]
    fn show_takes_the_pages_of_an_output() {
        let mut preview = Preview::default();

        preview.show(&output(2), 2.0);

        assert_eq!(preview.page_count(), 2);
    }

    #[test]
    fn an_output_without_pages_keeps_the_last_pages() {
        let mut preview = Preview::default();
        preview.show(&output(1), 2.0);

        preview.show(&Output::default(), 2.0);

        assert_eq!(preview.page_count(), 1);
    }

    #[test]
    fn zoom_steps_up_and_down_from_the_full_size() {
        let mut preview = Preview::default();

        preview.perform(&Action::ZoomIn);
        assert_eq!(preview.zoom(), Zoom::Percent(125));
        preview.perform(&Action::ZoomIn);
        assert_eq!(preview.zoom(), Zoom::Percent(150));
        preview.perform(&Action::ZoomOut);
        preview.perform(&Action::ZoomOut);
        assert_eq!(preview.zoom(), Zoom::Percent(100));
        preview.perform(&Action::FitWidth);
        assert_eq!(preview.zoom(), Zoom::FitWidth);
        preview.perform(&Action::ZoomOut);
        assert_eq!(preview.zoom(), Zoom::Percent(90));
        preview.perform(&Action::ZoomBy(0.5));
        assert_eq!(preview.zoom(), Zoom::Percent(45));
        preview.perform(&Action::ZoomTo(137));
        assert_eq!(preview.zoom(), Zoom::Percent(137));
        preview.perform(&Action::ZoomIn);
        assert_eq!(preview.zoom(), Zoom::Percent(150));
    }

    #[test]
    fn zoom_goes_on_from_the_size_that_fits_the_width() {
        let steps = |width: f32| {
            [Action::ZoomOut, Action::ZoomIn].map(|step| {
                let mut preview = Preview::default();
                preview.show(&a5_page(), 2.0);
                preview.perform(&Action::Scrolled(Viewport {
                    width,
                    ..Viewport::default()
                }));
                preview.perform(&step);
                preview.zoom()
            })
        };

        assert_eq!(steps(400.0), [Zoom::Percent(50), Zoom::Percent(67)]);
        assert_eq!(steps(200.0), [Zoom::FitWidth, Zoom::Percent(25)]);
    }

    #[test]
    fn zoom_stops_at_the_smallest_and_the_largest_step() {
        let mut preview = Preview::default();
        for _ in 0..20 {
            preview.perform(&Action::ZoomOut);
        }
        assert_eq!(preview.zoom(), Zoom::Percent(25));

        for _ in 0..20 {
            preview.perform(&Action::ZoomIn);
        }
        assert_eq!(preview.zoom(), Zoom::Percent(400));
    }

    fn a5_page() -> Output {
        Output {
            pages: Some(vec![PageImage {
                width: 840,
                height: 1190,
                rgba: vec![255; 840 * 1190 * 4],
                ..PageImage::default()
            }]),
            ..Output::default()
        }
    }

    #[test]
    fn a_zoomed_page_keeps_its_size_and_makes_the_content_wider() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);
        preview.perform(&Action::ZoomIn);
        preview.perform(&Action::ZoomIn);

        let frame = preview.frame(640.0);

        assert!((frame.scale - 1.5).abs() < 1e-6);
        assert!((frame.width - (420.0 * PX_PER_PT * 1.5 + 2.0 * PADDING)).abs() < 0.01);
    }

    #[test]
    fn fit_width_keeps_the_content_inside_the_available_width() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);

        let frame = preview.frame(640.0);

        assert!((frame.width - (640.0 - SCROLLBAR_SPACE)).abs() < 0.01);
        let page_width = 420.0 * PX_PER_PT * frame.scale;
        assert!((page_width + 2.0 * PADDING - frame.width).abs() < 0.01);
    }

    fn clicked(preview: &Preview, symbol: Icon) -> Vec<Action> {
        let mut ui = simulator(preview.view(words(), |action| action));
        ui.click(symbol.unicode().to_string()).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn the_toolbar_shows_each_button_in_a_narrow_pane() {
        let mut preview = Preview::default();
        preview.show(&output(1), 1.0);

        for width in [200.0, 280.0, 300.0, 600.0] {
            let mut ui = iced_test::Simulator::with_size(
                iced::Settings {
                    fonts: vec![font::LUCIDE.into(), font::JETBRAINS_MONO.into()],
                    ..iced::Settings::default()
                },
                (width, 400.0),
                preview.view(words(), |action| action),
            );
            for symbol in [
                Icon::PanelLeft,
                Icon::BookOpen,
                Icon::Frame,
                Icon::TriangleAlert,
                Icon::ZoomOut,
                Icon::ZoomIn,
                Icon::MoveHorizontal,
                Icon::ExternalLink,
            ] {
                let bounds = ui.find(symbol.unicode().to_string()).unwrap().bounds();
                assert!(
                    bounds.width > 8.0 && bounds.x + bounds.width <= width,
                    "{symbol:?} at {width}: {bounds:?}"
                );
            }
        }
    }

    #[test]
    fn the_toolbar_offers_its_own_window_for_the_preview() {
        let mut preview = Preview::default();
        preview.show(&output(1), 2.0);

        assert_eq!(clicked(&preview, Icon::ExternalLink), [Action::Detach]);
    }

    #[test]
    fn a_detached_preview_offers_to_go_back_beside_the_editor() {
        let mut preview = Preview::default();
        preview.show(&output(1), 2.0);
        preview.set_detached(true);

        assert_eq!(clicked(&preview, Icon::Columns2), [Action::Attach]);
    }

    #[test]
    fn the_view_tells_what_to_expect_before_the_first_compilation() {
        let preview = Preview::default();
        let mut ui = simulator(preview.view(words(), |action| action));

        assert!(ui.find(EMPTY).is_ok());
    }

    #[test]
    fn a_click_on_the_problem_asks_to_show_it() {
        let mut preview = Preview::default();
        set_lasting_problem(&mut preview, "Line 2: unknown variable");
        let mut ui = simulator(preview.view(words(), |action| action));

        ui.click("Line 2: unknown variable").unwrap();

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Action::ShowProblem]
        );
    }

    const OLD_PAGES: &str = "The pages are old.";

    fn shows(preview: &Preview, text: &str) -> bool {
        simulator(preview.view(words(), |action| action))
            .find(text)
            .is_ok()
    }

    #[test]
    fn a_new_problem_shows_only_when_it_lasts() {
        let mut preview = Preview::default();
        let first = preview.set_problem(Some("First".to_owned())).unwrap();
        assert!(!shows(&preview, "First"));

        assert_eq!(preview.set_problem(None), None);
        let second = preview.set_problem(Some("Second".to_owned())).unwrap();
        preview.perform(&first);
        assert!(!shows(&preview, "Second"));

        preview.perform(&second);
        assert!(shows(&preview, "Second"));
    }

    #[test]
    fn the_next_problem_replaces_a_shown_problem_at_once() {
        let mut preview = Preview::default();
        set_lasting_problem(&mut preview, "First");

        assert_eq!(preview.set_problem(Some("Second".to_owned())), None);

        assert!(shows(&preview, "Second"));
        assert!(!shows(&preview, "First"));
    }

    #[test]
    fn the_problem_tells_that_the_pages_are_old() {
        let mut preview = Preview::default();
        set_lasting_problem(&mut preview, "First");
        assert!(!shows(&preview, OLD_PAGES));

        preview.show(&output(1), 2.0);

        assert!(shows(&preview, OLD_PAGES));
    }

    #[test]
    fn the_problem_does_not_move_the_pages() {
        let mut preview = Preview::default();
        preview.show(&output(1), 2.0);
        let page = |preview: &Preview| {
            simulator(preview.view(words(), |action| action))
                .find(iced::widget::Id::from("page-0".to_owned()))
                .unwrap()
                .bounds()
        };
        let before = page(&preview);

        set_lasting_problem(&mut preview, "First");

        assert_eq!(page(&preview), before);
    }

    #[test]
    fn the_view_shows_the_problem_above_the_pages() {
        let mut preview = Preview::default();
        preview.show(&output(1), 2.0);
        set_lasting_problem(&mut preview, "Line 2: unknown variable");

        let mut ui = simulator(preview.view(words(), |action| action));

        assert!(ui.find("Line 2: unknown variable").is_ok());
        assert!(ui.find(EMPTY).is_err());
    }

    fn a5_pages(count: usize) -> Output {
        Output {
            pages: Some(
                (0..count)
                    .map(|_| PageImage {
                        width: 840,
                        height: 1190,
                        rgba: vec![255; 840 * 1190 * 4],
                        ..PageImage::default()
                    })
                    .collect(),
            ),
            ..Output::default()
        }
    }

    fn point(page: usize, x: f64, y: f64) -> PagePoint {
        PagePoint { page, x, y }
    }

    fn scrolled(top: f32, height: f32, width: f32) -> Action {
        Action::Scrolled(Viewport { top, height, width })
    }

    #[test]
    fn a_click_on_a_page_gives_the_point_on_the_page() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);
        for _ in 0..20 {
            preview.perform(&Action::ZoomOut);
        }
        let mut ui = simulator(preview.view(words(), |action| action));

        ui.click(iced::widget::Id::from("page-0".to_owned()))
            .unwrap();

        let clicks: Vec<PagePoint> = ui
            .into_messages()
            .filter_map(|action| match action {
                Action::Click(point) => Some(point),
                _ => None,
            })
            .collect();
        assert_eq!(clicks.len(), 1, "{clicks:?}");
        assert_eq!(clicks[0].page, 0);
        assert!((clicks[0].x - 210.0).abs() < 1.0, "{clicks:?}");
        assert!((clicks[0].y - 297.5).abs() < 1.0, "{clicks:?}");
    }

    #[test]
    fn a_point_below_the_view_scrolls_to_a_third_of_the_view() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        preview.perform(&scrolled(0.0, 600.0, 640.0));
        let scale = preview.frame(640.0).scale;
        let y = PADDING + 595.0 * PX_PER_PT * scale + PAGE_GAP + 100.0 * PX_PER_PT * scale;

        let target = preview.scroll_target(point(1, 50.0, 100.0)).unwrap();

        assert!((target - (y - 200.0)).abs() < 0.5, "{target} {y}");
    }

    #[test]
    fn a_point_in_the_view_does_not_scroll() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        preview.perform(&scrolled(0.0, 600.0, 640.0));

        assert_eq!(preview.scroll_target(point(0, 50.0, 200.0)), None);
    }

    #[test]
    fn without_a_known_view_the_preview_does_not_scroll() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);

        assert_eq!(preview.scroll_target(point(2, 50.0, 100.0)), None);
    }

    #[test]
    fn single_pages_have_one_page_in_each_row() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);

        assert_eq!(preview.rows(), [0..1, 1..2, 2..3]);
    }

    #[test]
    fn spreads_put_the_first_page_alone_and_then_two_pages_in_each_row() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(4), 2.0);

        preview.perform(&Action::Spreads);

        assert_eq!(preview.arrangement(), Arrangement::Spreads);
        assert_eq!(preview.rows(), [0..1, 1..3, 3..4]);
    }

    #[test]
    fn fit_width_in_spreads_fits_two_pages() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        preview.perform(&Action::Spreads);

        let frame = preview.frame(640.0);

        let spread = 2.0 * 420.0 * PX_PER_PT * frame.scale;
        assert!((spread + 2.0 * PADDING - frame.width).abs() < 0.01);
    }

    #[test]
    fn a_point_on_a_right_page_of_a_spread_scrolls_by_rows() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        preview.perform(&Action::Spreads);
        preview.perform(&scrolled(0.0, 300.0, 640.0));
        let scale = preview.frame(640.0).scale;
        let y = PADDING + 595.0 * PX_PER_PT * scale + PAGE_GAP + 100.0 * PX_PER_PT * scale;

        let target = preview.scroll_target(point(2, 50.0, 100.0)).unwrap();

        assert!((target - (y - 100.0)).abs() < 0.5, "{target} {y}");
    }

    #[test]
    fn the_toolbar_switches_between_pages_and_spreads() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);

        assert_eq!(clicked(&preview, Icon::BookOpen), [Action::Spreads]);
    }

    #[test]
    fn spreads_show_all_pages() {
        let mut preview = Preview::default();
        preview.show(&output(4), 2.0);
        preview.perform(&Action::Spreads);

        let mut ui = simulator(preview.view(words(), |action| action));

        for index in 0..4 {
            assert!(
                ui.find(iced::widget::Id::from(format!("page-{index}")))
                    .is_ok(),
                "page {index}"
            );
        }
    }

    #[test]
    fn the_toolbar_shows_and_hides_the_thumbnails() {
        let mut preview = Preview::default();
        preview.show(&output(3), 2.0);

        assert_eq!(clicked(&preview, Icon::PanelLeft), [Action::Thumbnails]);
        preview.perform(&Action::Thumbnails);
        let mut ui = simulator(preview.view(words(), |action| action));
        assert!(
            ui.find(iced::widget::Id::from("thumbnail-2".to_owned()))
                .is_ok()
        );
    }

    #[test]
    fn a_click_on_a_thumbnail_goes_to_its_page() {
        let mut preview = Preview::default();
        preview.show(&output(3), 2.0);
        preview.perform(&Action::Thumbnails);
        let mut ui = simulator(preview.view(words(), |action| action));

        ui.click(iced::widget::Id::from("thumbnail-1".to_owned()))
            .unwrap();

        assert!(
            ui.into_messages()
                .any(|action| action == Action::GoToPage(1))
        );
    }

    fn position(preview: &Preview, id: String) -> Option<f32> {
        let mut ui = simulator(preview.view(words(), |action| action));
        ui.find(iced::widget::Id::from(id))
            .ok()
            .map(|found| found.bounds().y)
    }

    #[test]
    fn a_long_book_builds_only_the_pages_near_the_view_at_their_usual_positions() {
        for arrangement in [Arrangement::Pages, Arrangement::Spreads] {
            let mut preview = Preview::default();
            preview.show(&output(200), 2.0);
            preview.arrangement = arrangement;
            let first = position(&preview, "page-0".to_owned()).unwrap();
            assert_eq!(position(&preview, "page-150".to_owned()), None);

            let Frame { scale, .. } = preview.frame(1024.0);
            let top = preview.row_top(150, scale).unwrap();
            preview.perform(&scrolled(top, 700.0, 1024.0));

            assert_eq!(position(&preview, "page-0".to_owned()), None);
            let page = position(&preview, "page-150".to_owned()).unwrap();
            assert!((page - first - (top - PADDING)).abs() < 1.0, "{page}");
        }
    }

    #[test]
    fn a_book_that_gets_shorter_shows_its_last_pages() {
        let mut preview = Preview::default();
        preview.show(&output(200), 2.0);
        preview.perform(&scrolled(90_000.0, 700.0, 1024.0));

        preview.show(&output(1), 2.0);

        assert!(position(&preview, "page-0".to_owned()).is_some());
    }

    #[test]
    fn many_thumbnails_build_only_the_ones_near_the_view() {
        let mut preview = Preview::default();
        preview.show(&output(200), 2.0);
        preview.perform(&Action::Thumbnails);
        let first = position(&preview, "thumbnail-0".to_owned()).unwrap();
        let second = position(&preview, "thumbnail-1".to_owned()).unwrap();
        assert_eq!(position(&preview, "thumbnail-150".to_owned()), None);

        let top = 150.0 * (second - first);
        preview.perform(&Action::ThumbnailsScrolled(top));

        assert_eq!(position(&preview, "thumbnail-0".to_owned()), None);
        let thumbnail = position(&preview, "thumbnail-150".to_owned()).unwrap();
        assert!((thumbnail - first - top).abs() < 1.0, "{thumbnail}");
    }

    fn with_thumbnails(pages: usize) -> Preview {
        let texts: Vec<String> = (0..pages).map(|page| format!("Page {page}.")).collect();
        let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
        let mut preview = Preview::default();
        preview.show(&small_pages(&texts), 2.0);
        preview.perform(&scrolled(0.0, 400.0, 600.0));
        preview.perform(&Action::Thumbnails);
        preview
    }

    fn scroll_thumbnails_to(preview: &mut Preview, page: usize) {
        let top = height_of(&preview.thumbnail_heights()[..page], gap::S) + gap::S;
        preview.perform(&Action::ThumbnailsScrolled(top));
    }

    #[test]
    fn the_thumbnails_open_with_the_current_page_in_the_middle() {
        for (page, middle) in [(0, false), (100, true), (199, false)] {
            let mut preview = with_thumbnails(200);
            preview.perform(&Action::Thumbnails);
            let Frame { scale, .. } = preview.frame(600.0);
            let top = preview.row_top(page, scale).unwrap();
            preview.perform(&scrolled(top, 100.0, 600.0));

            let shown = preview.toggle_thumbnails().unwrap();

            let heights = preview.thumbnail_heights();
            let above = height_of(&heights[..=page], gap::S) + gap::S - heights[page];
            let end = height_of(&heights, gap::S) + 2.0 * gap::S - 100.0;
            assert!((shown..=shown + 100.0).contains(&(above + heights[page] / 2.0)));
            assert!((0.0..=end).contains(&shown), "{page}: {shown}");
            let is_middle = (above + heights[page] / 2.0 - shown - 50.0).abs() < 1.0;
            assert_eq!(is_middle, middle, "{page}: {shown}");
        }
    }

    fn count(preview: &Preview, size: ImageSize) -> usize {
        preview.images.keys().filter(|key| key.size == size).count()
    }

    #[test]
    fn the_thumbnails_follow_the_current_page() {
        let mut preview = with_thumbnails(200);
        let Frame { scale, .. } = preview.frame(600.0);
        let mut show = |page: usize| {
            let top = preview.row_top(page, scale).unwrap();
            let before = preview.current_page();
            let _ = preview.restore_target(Viewport::new(top, 400.0, 600.0));
            let moved = preview.follow_in_thumbnails(before);
            let heights = preview.thumbnail_heights();
            let above = height_of(&heights[..page], gap::S) + gap::S;
            let shown = preview.thumbnails_top..=preview.thumbnails_top + 400.0;
            assert!(shown.contains(&above), "{page}: {shown:?}");
            assert!(
                shown.contains(&(above + heights[page])),
                "{page}: {shown:?}"
            );
            moved.is_some()
        };

        assert!(show(150));
        assert!(!show(150));
        assert!(show(20));
        assert!(!show(21));
    }

    #[test]
    fn a_thumbnail_far_from_the_current_page_shows_its_page_in_a_small_image() {
        let mut preview = with_thumbnails(200);
        scroll_thumbnails_to(&mut preview, 150);

        preview.render_now();

        assert!(preview.page_image(150).is_none());
        let Some(image::Handle::Rgba { width, height, .. }) = preview.thumbnail_image(150) else {
            panic!("the thumbnail has no image");
        };
        assert_eq!((width, height), (144, 72));
    }

    #[test]
    fn the_thumbnails_in_view_come_first_and_in_small_groups() {
        let mut preview = with_thumbnails(200);
        scroll_thumbnails_to(&mut preview, 150);
        let first = preview.thumbnails_near(400.0, 0.0).start;

        drop(preview.render(|_| ()));
        drop(preview.render(|_| ()));

        let asked: HashSet<ImageKey> = preview
            .pending
            .iter()
            .copied()
            .filter(|key| key.size == ImageSize::Thumbnail)
            .collect();
        let expected: HashSet<ImageKey> = (first..first + THUMBNAILS_AT_ONCE)
            .filter_map(|index| preview.image_key(index, ImageSize::Thumbnail))
            .collect();
        assert_eq!(asked, expected);
    }

    #[test]
    fn a_long_way_through_the_thumbnails_keeps_only_some_images() {
        let mut preview = with_thumbnails(400);
        for page in (0..400).step_by(10) {
            scroll_thumbnails_to(&mut preview, page);
            preview.render_now();
        }

        assert!(count(&preview, ImageSize::Thumbnail) <= KEPT_THUMBNAILS);
        assert_eq!(preview.render_now(), 0);
    }

    #[test]
    fn the_thumbnails_need_no_images_while_they_are_hidden() {
        let mut preview = with_thumbnails(20);
        preview.render_now();
        assert!(count(&preview, ImageSize::Thumbnail) > 0);

        preview.perform(&Action::Thumbnails);

        assert_eq!(count(&preview, ImageSize::Thumbnail), 0);
        assert_eq!(preview.render_now(), 0);
    }

    #[test]
    fn the_wheel_moves_the_thumbnails() {
        let mut preview = Preview::default();
        preview.show(&output(200), 2.0);
        preview.perform(&Action::Thumbnails);
        let mut ui = simulator(preview.view(words(), |action| action));

        ui.point_at(Point::new(THUMBNAIL_STRIP / 2.0, 400.0));
        ui.simulate([iced::Event::Mouse(iced::mouse::Event::WheelScrolled {
            delta: iced::mouse::ScrollDelta::Pixels { x: 0.0, y: -300.0 },
        })]);

        assert_eq!(
            ui.into_messages()
                .filter(|action| matches!(action, Action::ThumbnailsScrolled(_)))
                .last(),
            Some(Action::ThumbnailsScrolled(300.0))
        );
    }

    #[test]
    fn a_page_shows_at_the_top_of_the_view() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        preview.perform(&scrolled(0.0, 600.0, 640.0));
        let scale = preview.frame(640.0).scale;

        let target = preview.page_target(1).unwrap();

        let top = PADDING + 595.0 * PX_PER_PT * scale + PAGE_GAP / 2.0;
        assert!((target - top).abs() < 0.5, "{target} {top}");
    }

    #[test]
    fn the_current_page_is_in_the_middle_of_the_view() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let scale = preview.frame(640.0).scale;
        let page = 595.0 * PX_PER_PT * scale + PAGE_GAP;

        preview.perform(&scrolled(0.0, 200.0, 640.0));
        assert_eq!(preview.current_page(), Some(0));
        preview.perform(&scrolled(PADDING + page, 200.0, 640.0));
        assert_eq!(preview.current_page(), Some(1));
    }

    const BLEED: presswork_typst::Insets = presswork_typst::Insets {
        left: 10.0,
        top: 10.0,
        right: 10.0,
        bottom: 10.0,
    };

    fn a5_pages_with_bleed(count: usize) -> Output {
        Output {
            pages: Some(
                (0..count)
                    .map(|_| PageImage {
                        width: 840,
                        height: 1190,
                        rgba: vec![255; 840 * 1190 * 4],
                        bleed: BLEED,
                    })
                    .collect(),
            ),
            ..Output::default()
        }
    }

    #[test]
    fn the_toolbar_switches_the_guides() {
        let mut preview = Preview::default();
        preview.show(&output(1), 2.0);

        assert_eq!(clicked(&preview, Icon::Frame), [Action::Guides]);
        preview.perform(&Action::Guides);
        assert!(preview.guides());
    }

    #[test]
    fn a_click_on_a_page_with_bleed_gives_the_point_on_the_trimmed_page() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(1), 2.0);
        for _ in 0..20 {
            preview.perform(&Action::ZoomOut);
        }
        let mut ui = simulator(preview.view(words(), |action| action));

        ui.click(iced::widget::Id::from("page-0".to_owned()))
            .unwrap();

        let clicks: Vec<PagePoint> = ui
            .into_messages()
            .filter_map(|action| match action {
                Action::Click(point) => Some(point),
                _ => None,
            })
            .collect();
        assert!((clicks[0].x - 200.0).abs() < 1.0, "{clicks:?}");
        assert!((clicks[0].y - 287.5).abs() < 1.0, "{clicks:?}");
    }

    #[test]
    fn the_trim_line_is_inside_the_bleed() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(1), 2.0);
        preview.perform(&Action::Guides);

        let trim = preview.trim_on(0, 1.0).unwrap();

        let expected = Rectangle::new(
            Point::new(10.0 * PX_PER_PT, 10.0 * PX_PER_PT),
            Size::new(400.0 * PX_PER_PT, 575.0 * PX_PER_PT),
        );
        assert!(
            (trim.x - expected.x).abs() < 0.01
                && (trim.y - expected.y).abs() < 0.01
                && (trim.width - expected.width).abs() < 0.01
                && (trim.height - expected.height).abs() < 0.01,
            "{trim:?}"
        );
    }

    #[test]
    fn there_is_no_trim_line_without_guides_or_without_bleed() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(1), 2.0);
        assert_eq!(preview.trim_on(0, 1.0), None);

        preview.show(&output(1), 2.0);
        preview.perform(&Action::Guides);
        assert_eq!(preview.trim_on(0, 1.0), None);
    }

    #[test]
    fn a_mark_on_a_page_with_bleed_is_inside_the_bleed() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(1), 2.0);
        let now = Instant::now();

        let _ = preview.show_point::<Action>(point(0, 30.0, 60.0), now);

        let (mark, _) = preview.mark_on(0, 1.0).unwrap();
        assert!((mark.x - 40.0 * PX_PER_PT).abs() < 0.01, "{mark:?}");
        assert!((mark.y - 70.0 * PX_PER_PT).abs() < 0.01, "{mark:?}");
    }

    #[test]
    fn the_scroll_target_counts_the_bleed() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(3), 2.0);
        preview.perform(&scrolled(0.0, 600.0, 640.0));
        let scale = preview.frame(640.0).scale;
        let y = PADDING + 595.0 * PX_PER_PT * scale + PAGE_GAP + 110.0 * PX_PER_PT * scale;

        let target = preview.scroll_target(point(1, 50.0, 100.0)).unwrap();

        assert!((target - (y - 200.0)).abs() < 0.5, "{target} {y}");
    }

    #[test]
    fn a_place_that_is_already_in_the_pane_moves_to_its_height() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        preview.perform(&scrolled(0.0, 600.0, 640.0));
        let place = point(0, 50.0, 300.0);
        assert_eq!(preview.scroll_target(place), None);

        let _ = preview.go_to_point::<Action>(place, Instant::now());

        let y = preview.point_top(place).unwrap();
        let expected = preview.anchor_at(Viewport {
            top: y - 200.0,
            ..preview.viewport.unwrap()
        });
        assert_eq!(preview.anchor, expected);
        assert_eq!(preview.marked(), Some(place));
    }

    #[test]
    fn a_shown_point_is_marked_on_its_page() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(2), 2.0);
        let now = Instant::now();

        let _ = preview.show_point::<Action>(point(1, 30.0, 60.0), now);

        assert_eq!(preview.mark_on(0, 1.0), None);
        let (mark, since) = preview.mark_on(1, 1.0).unwrap();
        assert!((mark.x - 30.0 * PX_PER_PT).abs() < 0.01, "{mark:?}");
        assert!((mark.y - 60.0 * PX_PER_PT).abs() < 0.01, "{mark:?}");
        assert_eq!(since, now);
    }

    const SHORT_LINE: &str = "The last line of a paragraph has only 3 characters.";

    fn short_line(page: usize) -> ProblemMark {
        ProblemMark {
            page,
            area: presswork_typst::Area {
                x: 30.0,
                y: 60.0,
                width: 100.0,
                height: 12.0,
            },
            text: SHORT_LINE.to_owned(),
            severity: Severity::Warning,
        }
    }

    #[test]
    fn a_problem_mark_covers_its_area_on_its_page() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(2), 2.0);

        preview.set_problem_marks(vec![short_line(1)]);

        assert_eq!(preview.problem_marks_on(0, 1.0), []);
        let marks = preview.problem_marks_on(1, 1.0);
        assert_eq!(marks.len(), 1);
        let (bounds, mark) = marks[0];
        assert_eq!(mark, &short_line(1));
        let expected = Rectangle::new(
            Point::new(
                40.0 * PX_PER_PT - PROBLEM_PADDING,
                70.0 * PX_PER_PT - PROBLEM_PADDING,
            ),
            Size::new(
                100.0 * PX_PER_PT + 2.0 * PROBLEM_PADDING,
                12.0 * PX_PER_PT + 2.0 * PROBLEM_PADDING,
            ),
        );
        assert!(
            (bounds.x - expected.x).abs() < 0.01
                && (bounds.y - expected.y).abs() < 0.01
                && (bounds.width - expected.width).abs() < 0.01
                && (bounds.height - expected.height).abs() < 0.01,
            "{bounds:?}"
        );
    }

    #[test]
    fn the_toolbar_shows_and_hides_the_problem_marks() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(1), 2.0);
        preview.set_problem_marks(vec![short_line(0)]);

        assert_eq!(
            clicked(&preview, Icon::TriangleAlert),
            [Action::ProblemMarks]
        );
        preview.perform(&Action::ProblemMarks);
        assert!(!preview.shows_problem_marks());
        assert_eq!(preview.problem_marks_on(0, 1.0), []);
        preview.perform(&Action::ProblemMarks);
        assert_eq!(preview.problem_marks_on(0, 1.0).len(), 1);
    }

    fn comment(id: u128, page: usize, y: f64) -> CommentMark {
        CommentMark {
            id,
            point: point(page, 100.0, y),
            text: "Bob: Which number?".to_owned(),
        }
    }

    fn commented(marks: Vec<CommentMark>) -> Preview {
        let mut preview = Preview::default();
        preview.show(&a5_pages(1), 2.0);
        preview.set_comment_tool(Some("Comment on the page".to_owned()));
        preview.set_comment_marks(marks);
        preview
    }

    #[test]
    fn the_comment_tool_is_in_the_toolbar_only_with_a_server_document() {
        let mut preview = commented(Vec::new());
        assert_eq!(
            clicked(&preview, Icon::MessageSquarePlus),
            [Action::Comments]
        );

        preview.perform(&Action::Comments);
        assert!(preview.is_commenting());
        preview.set_comment_tool(None);
        assert!(!preview.is_commenting());
        preview.perform(&Action::Comments);

        assert!(!preview.is_commenting());
        let symbol = Icon::MessageSquarePlus.unicode().to_string();
        let mut ui = simulator(preview.view(words(), |action| action));
        assert!(ui.find(symbol).is_err());
    }

    #[test]
    fn the_note_of_a_free_space_has_its_words_and_two_buttons() {
        for height in [40.0, 120.0] {
            let mut preview = Preview::default();
            preview.show(&a5_pages(1), 2.0);
            preview.set_note(Some(PageNote {
                page: 0,
                area: presswork_typst::Area {
                    x: 40.0,
                    y: 200.0,
                    width: 300.0,
                    height,
                },
                text: "The next line needs 5 mm, and 4 mm are free.".to_owned(),
                show: Some("Show it in the source".to_owned()),
            }));

            assert_eq!(clicked(&preview, Icon::X), [Action::CloseNote]);
            let mut ui = simulator(preview.view(words(), |action| action));
            assert!(
                ui.find("The next line needs 5 mm, and 4 mm are free.")
                    .is_ok()
            );
            ui.click("Show it in the source").unwrap();
            assert_eq!(
                ui.into_messages().collect::<Vec<_>>(),
                [Action::ShowGapSource]
            );

            preview.show(&a5_pages(1), 2.0);
            assert_eq!(preview.note(), None);
        }
    }

    #[test]
    fn a_note_moves_into_the_visible_pages_but_stays_near_its_free_space() {
        let visible = Rectangle::new(Point::new(0.0, 100.0), Size::new(400.0, 500.0));
        let shift = |y: f32| {
            let note = Rectangle::new(Point::new(50.0, y), Size::new(300.0, 80.0));
            shift_into(note, visible, 60.0)
        };

        assert!(shift(300.0).abs() < f32::EPSILON);
        assert!((shift(60.0) - (40.0 + gap::S)).abs() < 0.01);
        assert!((shift(560.0) + 40.0 + gap::S).abs() < 0.01);
        assert!((shift(-900.0) - 140.0).abs() < 0.01);
        assert!((shift(1900.0) + 140.0).abs() < 0.01);
    }

    #[test]
    fn a_click_on_a_comment_of_the_page_opens_it() {
        let mut preview = commented(vec![comment(40, 0, 100.0)]);
        assert_eq!(
            preview.comment_marks_on(0, 1.0),
            [] as [(Point, &CommentMark); 0]
        );
        preview.perform(&Action::Comments);

        assert_eq!(
            clicked(&preview, Icon::MessageSquareText),
            [Action::OpenComment(40)]
        );
    }

    #[test]
    fn comments_on_one_line_do_not_cover_each_other() {
        let mut preview = commented(vec![
            comment(2, 0, 100.0),
            comment(1, 0, 90.0),
            comment(3, 1, 90.0),
        ]);
        preview.perform(&Action::Comments);

        let shown = preview.comment_marks_on(0, 1.0);

        assert_eq!(
            shown.iter().map(|(_, mark)| mark.id).collect::<Vec<_>>(),
            [1, 2]
        );
        assert!(shown[1].0.y >= shown[0].0.y + COMMENT_SIZE);
    }

    #[test]
    fn a_problem_mark_shows_over_the_page_in_its_color() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);
        preview.perform(&Action::ZoomIn);
        preview.perform(&Action::ZoomOut);
        preview.set_problem_marks(vec![short_line(0)]);
        let mut ui = simulator(preview.view(words(), |action| action));
        let page = ui
            .find(iced::widget::Id::from("page-0".to_owned()))
            .unwrap()
            .bounds();
        let folder = tempfile::tempdir().unwrap();
        let theme = presswork_ui::theme::light();
        let _ = ui.snapshot(&theme).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        ui.snapshot(&theme)
            .unwrap()
            .matches_image(folder.path().join("problem"))
            .unwrap();

        let left = page.x + 30.0 * PX_PER_PT - PROBLEM_PADDING + PROBLEM_BORDER / 2.0;
        let middle = page.y + 66.0 * PX_PER_PT;
        let [red, green, blue, _] =
            crate::testing::pixel(folder.path(), physical(left), physical(middle));
        let warning = presswork_ui::color::LIGHT.warning.into_rgba8();
        let near = |a: u8, b: u8| a.abs_diff(b) < 40;
        assert!(
            near(red, warning[0]) && near(green, warning[1]) && near(blue, warning[2]),
            "{:?}",
            [red, green, blue]
        );
    }

    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "test coordinates are small positive numbers"
    )]
    fn physical(logical: f32) -> usize {
        (logical * 2.0) as usize
    }

    const TWELVE_POINTS: Grid = Grid {
        start: 20.0,
        step: 12.0,
        from: BaselineFrom::Page,
    };

    #[test]
    fn the_guides_show_the_lines_of_the_baseline_grid() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(1), 2.0);
        preview.set_baseline_grid(Some(TWELVE_POINTS));
        preview.perform(&Action::Guides);

        let lines = preview.grid_on(0, 1.0);

        assert_eq!(lines.len(), 47);
        let first = lines[0];
        assert!((first.x - 10.0 * PX_PER_PT).abs() < 0.01, "{first:?}");
        assert!((first.y - 30.0 * PX_PER_PT).abs() < 0.01, "{first:?}");
        assert!((first.width - 400.0 * PX_PER_PT).abs() < 0.01, "{first:?}");
        assert!(
            (lines[1].y - first.y - 12.0 * PX_PER_PT).abs() < 0.01,
            "{lines:?}"
        );
    }

    const TWO_SIDES: &str = "#set page(width: 100pt, height: 60pt, bleed: 5pt, \
                             margin: (top: 10pt, bottom: 8pt, inside: 20pt, outside: 12pt))\n\
                             One.\n#pagebreak()\n#set page(margin: (top: 30pt, inside: 20pt, outside: 12pt))\nTwo.";

    fn assert_near(found: Rectangle, expected: Rectangle) {
        let near = |a: f32, b: f32| (a - b * PX_PER_PT).abs() < 0.01;
        assert!(
            near(found.x, expected.x)
                && near(found.y, expected.y)
                && near(found.width, expected.width)
                && near(found.height, expected.height),
            "{found:?}"
        );
    }

    #[test]
    fn the_guides_show_the_text_area_of_each_page() {
        let mut preview = Preview::default();
        preview.show(&compiled(TWO_SIDES), 2.0);
        preview.perform(&Action::Guides);

        let first = preview.text_area_on(0, 1.0).unwrap();
        let second = preview.text_area_on(1, 1.0).unwrap();

        assert_near(
            first,
            Rectangle::new(Point::new(25.0, 15.0), Size::new(68.0, 42.0)),
        );
        assert_near(
            second,
            Rectangle::new(Point::new(17.0, 35.0), Size::new(68.0, 22.0)),
        );
    }

    #[test]
    fn there_is_no_text_area_without_guides() {
        let mut preview = Preview::default();
        preview.show(&compiled(TWO_SIDES), 2.0);

        assert_eq!(preview.text_area_on(0, 1.0), None);
    }

    #[test]
    fn a_grid_from_the_margin_starts_at_the_top_margin_of_each_page() {
        let mut preview = Preview::default();
        preview.show(&compiled(TWO_SIDES), 2.0);
        preview.set_baseline_grid(Some(Grid {
            start: 4.0,
            step: 12.0,
            from: BaselineFrom::Margin,
        }));
        preview.perform(&Action::Guides);

        let first = |page| preview.grid_on(page, 1.0)[0].y / PX_PER_PT;

        assert!((first(0) - 19.0).abs() < 0.01, "{}", first(0));
        assert!((first(1) - 39.0).abs() < 0.01, "{}", first(1));
    }

    #[test]
    fn there_are_no_grid_lines_without_guides_or_without_a_grid() {
        let mut preview = Preview::default();
        preview.show(&a5_pages_with_bleed(1), 2.0);
        preview.set_baseline_grid(Some(TWELVE_POINTS));
        assert_eq!(preview.grid_on(0, 1.0), []);

        preview.perform(&Action::Guides);
        preview.set_baseline_grid(None);
        assert_eq!(preview.grid_on(0, 1.0), []);
    }

    fn view_at(top: f32, height: f32, width: f32) -> Viewport {
        Viewport { top, height, width }
    }

    fn assert_same_place(found: Option<Anchor>, expected: Option<Anchor>) {
        match (found, expected) {
            (
                Some(Anchor::Row { page, within }),
                Some(Anchor::Row {
                    page: expected_page,
                    within: expected_within,
                }),
            ) => assert!(
                page == expected_page && (within - expected_within).abs() < 1e-3,
                "{found:?} {expected:?}"
            ),
            _ => assert_eq!(found, expected),
        }
    }

    #[test]
    fn a_rebuilt_view_of_the_same_size_scrolls_back_to_its_place() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let _ = preview.restore_target(view_at(1000.0, 600.0, 640.0));

        preview.keep_position();
        let target = preview.restore_target(view_at(0.0, 600.0, 640.0));

        assert!(
            target.is_some_and(|top| (top - 1000.0).abs() < 0.5),
            "{target:?}"
        );
    }

    #[test]
    fn a_view_of_a_new_size_keeps_its_place_on_the_pages() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let _ = preview.restore_target(view_at(1200.0, 600.0, 640.0));
        let before = preview.anchor;

        let top = preview
            .restore_target(view_at(1200.0, 600.0, 900.0))
            .unwrap();

        assert!(matches!(before, Some(Anchor::Row { page: 1, .. })));
        assert_same_place(preview.anchor_at(view_at(top, 600.0, 900.0)), before);
    }

    #[test]
    fn a_scroll_in_a_view_of_the_same_size_does_not_move_the_view() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);

        assert_eq!(preview.restore_target(view_at(1000.0, 600.0, 640.0)), None);
        assert_eq!(preview.restore_target(view_at(0.0, 600.0, 640.0)), None);
    }

    #[test]
    fn a_kept_place_is_forgotten_after_the_layout_is_shown() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let _ = preview.restore_target(view_at(1000.0, 600.0, 640.0));

        preview.keep_position();
        preview.layout_shown();

        assert_eq!(preview.restore_target(view_at(0.0, 600.0, 640.0)), None);
    }

    #[test]
    fn a_zoom_keeps_the_place_on_the_pages() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let _ = preview.restore_target(view_at(1200.0, 600.0, 640.0));
        let before = preview.anchor;

        preview.perform(&Action::ZoomIn);
        let top = preview
            .restore_target(view_at(1200.0, 600.0, 640.0))
            .unwrap();

        assert_same_place(preview.anchor_at(view_at(top, 600.0, 640.0)), before);
    }

    #[test]
    fn a_view_at_the_top_stays_at_the_top() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let _ = preview.restore_target(view_at(0.0, 600.0, 640.0));

        assert_eq!(preview.restore_target(view_at(0.0, 600.0, 900.0)), None);
        assert_eq!(preview.anchor, Some(Anchor::Top));
    }

    #[test]
    fn a_shown_point_becomes_the_place_to_keep() {
        let mut preview = Preview::default();
        preview.show(&a5_pages(3), 2.0);
        let now = Instant::now();
        let _ = preview.restore_target(view_at(0.0, 600.0, 640.0));

        let _ = preview.show_point::<Action>(point(2, 50.0, 300.0), now);
        preview.keep_position();
        let top = preview.restore_target(view_at(0.0, 600.0, 900.0)).unwrap();

        assert!(
            matches!(
                preview.anchor_at(view_at(top, 600.0, 900.0)),
                Some(Anchor::Row { page: 2, .. })
            ),
            "{top}"
        );
    }

    fn picture(ui: &mut iced_test::Simulator<'_, Action>) -> crate::testing::Picture {
        let folder = tempfile::tempdir().unwrap();
        let theme = presswork_ui::theme::light();
        let _ = ui.snapshot(&theme).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(300));
        ui.snapshot(&theme)
            .unwrap()
            .matches_image(folder.path().join("view"))
            .unwrap();
        crate::testing::Picture::read(folder.path())
    }

    #[test]
    fn resting_on_a_problem_mark_shows_its_text_above_it() {
        let mut preview = Preview::default();
        preview.show(&a5_page(), 2.0);
        preview.set_problem_marks(vec![short_line(0)]);
        let mut ui = simulator(preview.view(words(), |action| action));
        let mark = ui
            .find(iced::widget::Id::from("problem-0-0".to_owned()))
            .unwrap()
            .bounds();
        let before = picture(&mut ui);
        let moved = iced::Event::Mouse(iced::mouse::Event::CursorMoved {
            position: mark.center(),
        });

        ui.point_at(mark.center());
        let _ = ui.simulate([moved.clone()]);
        std::thread::sleep(TIP_DELAY + std::time::Duration::from_millis(50));
        let _ = ui.simulate([moved]);
        let after = picture(&mut ui);

        let changed = (physical(mark.x)..physical(mark.x + mark.width))
            .flat_map(|x| (physical(mark.y - 30.0)..physical(mark.y)).map(move |y| (x, y)))
            .filter(|&(x, y)| before.pixel(x, y) != after.pixel(x, y))
            .count();
        assert!(changed > 100, "{changed}");
    }
}
