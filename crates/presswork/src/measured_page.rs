//! The page that a Python test measured, with marks on the measured lines.

use iced::widget::scrollable::RelativeOffset;
use iced::widget::{Id, column, container, image, operation, pin, responsive, space, stack};
use iced::{Border, ContentFit, Element, Fill, Point, Size, Task, Theme};
use presswork_python::{Mark, MeasuredPage};
use presswork_ui::style;
use presswork_ui::theme::colors;
use presswork_ui::widget::{scrollable, text};
use presswork_ui::{radius, space as gap};

/// The space between a line and its mark, in points of the page.
const AROUND: f32 = 3.0;
/// A label is only a point, so its mark has a size of its own.
const SMALLEST: f32 = 8.0;
const LINE: f32 = 1.5;

/// The page of one failed test, in the pane next to the text.
#[derive(Debug)]
pub(crate) struct MeasuredView {
    pages: Id,
    picture: image::Handle,
    size: Size,
    marks: Vec<Mark>,
    /// What the test measured and what it wants.
    words: String,
}

impl MeasuredView {
    pub(crate) fn new(page: &MeasuredPage, words: String) -> Self {
        Self {
            pages: Id::unique(),
            picture: image::Handle::from_bytes(page.picture.clone()),
            size: Size::new(page.width, page.height),
            marks: page.marks.clone(),
            words,
        }
    }

    /// Scrolls to the first mark. The mark is then as far down in the pane as it is on the page.
    pub(crate) fn go_to_mark<M: Send + 'static>(&self) -> Task<M> {
        let top = self
            .marks
            .iter()
            .map(|mark| mark.top)
            .fold(f32::MAX, f32::min);
        let part = if self.marks.is_empty() {
            0.0
        } else {
            top / self.size.height
        };
        let place = RelativeOffset {
            x: None,
            y: Some(part.clamp(0.0, 1.0)),
        };
        operation::snap_to(self.pages.clone(), place)
    }

    pub(crate) fn view<'a, M: 'a>(&'a self) -> Element<'a, M> {
        let words = text(self.words.clone()).width(Fill);
        let page = responsive(|size| {
            let width = (size.width - 2.0 * gap::L - 2.0).max(1.0);
            let page = container(self.page(width / self.size.width)).padding(gap::L);
            scrollable(page).id(self.pages.clone()).height(Fill).into()
        });
        column![container(words).padding([gap::S, gap::M]), page].into()
    }

    fn page<'a, M: 'a>(&self, scale: f32) -> Element<'a, M> {
        let size = Size::new(self.size.width * scale, self.size.height * scale);
        let picture = image(self.picture.clone())
            .width(size.width)
            .height(size.height)
            .content_fit(ContentFit::Fill);
        let marks = self.marks.iter().map(|mark| {
            let area = around(*mark);
            let shape = container(space())
                .width(area.width * scale)
                .height(area.height * scale)
                .style(outline);
            pin(shape)
                .position(Point::new(area.x * scale, area.y * scale))
                .into()
        });
        let content = stack(std::iter::once(picture.into()).chain(marks));
        // The border is around the picture, which would else cover it.
        container(content).padding(1).style(style::paper).into()
    }
}

fn around(mark: Mark) -> iced::Rectangle {
    let width = (mark.right - mark.left + 2.0 * AROUND).max(SMALLEST);
    let height = (mark.bottom - mark.top + 2.0 * AROUND).max(SMALLEST);
    iced::Rectangle {
        x: (mark.left + mark.right - width) / 2.0,
        y: (mark.top + mark.bottom - height) / 2.0,
        width,
        height,
    }
}

fn outline(theme: &Theme) -> container::Style {
    container::Style {
        border: Border {
            color: colors(theme).danger,
            width: LINE,
            radius: radius::SMALL.into(),
        },
        ..container::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    const LINE_ON_PAGE: Mark = Mark {
        left: 82.0,
        top: 70.0,
        right: 200.0,
        bottom: 80.0,
    };

    fn view(marks: Vec<Mark>) -> MeasuredView {
        let page = MeasuredPage {
            width: 420.0,
            height: 595.0,
            marks,
            picture: Vec::new(),
        };
        MeasuredView::new(&page, "Black ink starts too far left.".to_owned())
    }

    #[test]
    fn the_page_has_the_words_of_the_failure() {
        let page = view(vec![LINE_ON_PAGE]);

        let mut ui = simulator(page.view::<()>());

        assert!(ui.find("Black ink starts too far left.").is_ok());
    }

    #[test]
    fn a_mark_has_space_around_its_line() {
        let area = around(LINE_ON_PAGE);

        assert_eq!((area.x, area.y), (79.0, 67.0));
        assert_eq!((area.width, area.height), (124.0, 16.0));
    }

    #[test]
    fn the_mark_of_a_label_can_be_seen() {
        let label = Mark {
            left: 100.0,
            top: 50.0,
            right: 100.0,
            bottom: 50.0,
        };

        let area = around(label);

        assert_eq!((area.x, area.y), (96.0, 46.0));
        assert_eq!((area.width, area.height), (SMALLEST, SMALLEST));
    }
}
