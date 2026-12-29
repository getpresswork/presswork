use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use iced::advanced::layout::{self, Layout};
use iced::advanced::renderer;
use iced::advanced::text::{self, Paragraph as _, Renderer as _, Shaping, Wrapping};
use iced::advanced::widget::{Operation, Tree, Widget, tree};
use iced::widget::{container, tooltip};
use iced::{Element, Font, Length, Pixels, Rectangle, Renderer, Size, Theme, mouse};
use unicode_segmentation::UnicodeSegmentation;

use crate::{font_size, line_height, space, style};

const TIP_DELAY: Duration = Duration::from_millis(500);
const SIGN: char = '…';
const TOLERANCE: f32 = 0.5;
const MOST_KNOWN: usize = 256;

type Paragraph = <Renderer as text::Renderer>::Paragraph;
type Look<'a> = Box<dyn Fn(&Theme) -> iced::widget::text::Style + 'a>;

/// One line of text. If the text is too long, the line ends with an ellipsis
/// and a tooltip shows the full text.
pub struct Line<'a> {
    words: Cow<'a, str>,
    size: f32,
    font: Option<Font>,
    width: Length,
    look: Option<Look<'a>>,
    is_cut: Rc<Cell<bool>>,
}

pub fn line<'a>(words: impl Into<Cow<'a, str>>) -> Line<'a> {
    Line {
        words: words.into(),
        size: font_size::BODY,
        font: None,
        width: Length::Shrink,
        look: None,
        is_cut: Rc::default(),
    }
}

impl<'a> Line<'a> {
    #[must_use]
    pub fn size(mut self, size: f32) -> Self {
        self.size = size;
        self
    }

    #[must_use]
    pub fn font(mut self, font: Font) -> Self {
        self.font = Some(font);
        self
    }

    #[must_use]
    pub fn width(mut self, width: impl Into<Length>) -> Self {
        self.width = width.into();
        self
    }

    #[must_use]
    pub fn style(mut self, look: impl Fn(&Theme) -> iced::widget::text::Style + 'a) -> Self {
        self.look = Some(Box::new(look));
        self
    }
}

impl<'a, Message: 'a> From<Line<'a>> for Element<'a, Message> {
    fn from(line: Line<'a>) -> Self {
        let card = container(
            crate::widget::text(line.words.to_string())
                .size(font_size::CAPTION)
                .line_height(line_height::CAPTION),
        )
        .padding([space::XXS, space::S])
        .style(style::popup);
        let hint = Hint {
            card: card.into(),
            shows: Rc::clone(&line.is_cut),
        };
        tooltip(
            Element::new(line),
            Element::new(hint),
            tooltip::Position::Bottom,
        )
        .gap(space::XS)
        .delay(TIP_DELAY)
        .into()
    }
}

struct State {
    words: String,
    size: f32,
    font: Font,
    room: f32,
    is_cut: bool,
    paragraph: Paragraph,
}

fn paragraph(words: &str, size: f32, font: Font) -> Paragraph {
    Paragraph::with_text(text::Text {
        content: words,
        bounds: Size::INFINITE,
        size: Pixels(size),
        line_height: line_height::BODY,
        font,
        align_x: text::Alignment::Left,
        align_y: iced::alignment::Vertical::Top,
        shaping: Shaping::Auto,
        wrapping: Wrapping::None,
    })
}

/// The width of a short text in one line. The first call for a text measures it, and later calls
/// use the result, because a bar asks for the same labels at each layout.
#[must_use]
pub fn width_of(words: &str, size: f32, font: Font) -> f32 {
    thread_local! {
        static KNOWN: RefCell<HashMap<(String, u32, Font), f32>> = RefCell::default();
    }
    let key = (words.to_owned(), size.to_bits(), font);
    KNOWN.with_borrow_mut(|known| {
        if known.len() >= MOST_KNOWN && !known.contains_key(&key) {
            known.clear();
        }
        *known
            .entry(key)
            .or_insert_with(|| paragraph(words, size, font).min_width())
    })
}

fn fits(paragraph: &Paragraph, room: f32) -> bool {
    paragraph.min_width() <= room + TOLERANCE
}

fn cut(words: &str, fits: impl Fn(&str) -> bool) -> String {
    let ends: Vec<usize> = words
        .grapheme_indices(true)
        .map(|(start, _)| start)
        .collect();
    let shortened = |end: usize| format!("{}{SIGN}", words[..end].trim_end());
    let kept = ends.partition_point(|end| fits(&shortened(*end)));
    shortened(ends.get(kept.saturating_sub(1)).copied().unwrap_or(0))
}

impl Line<'_> {
    fn fit(&self, room: f32, font: Font) -> State {
        let whole = paragraph(&self.words, self.size, font);
        let is_cut = !fits(&whole, room);
        let paragraph = if is_cut {
            let shown = cut(&self.words, |words| {
                fits(&paragraph(words, self.size, font), room)
            });
            paragraph(&shown, self.size, font)
        } else {
            whole
        };
        State {
            words: self.words.to_string(),
            size: self.size,
            font,
            room,
            is_cut,
            paragraph,
        }
    }
}

impl<Message> Widget<Message, Theme, Renderer> for Line<'_> {
    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<Option<State>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(None::<State>)
    }

    fn size(&self) -> Size<Length> {
        Size::new(self.width, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        let limits = limits.width(self.width);
        let room = limits.max().width;
        let font = self.font.unwrap_or_else(|| renderer.default_font());
        let known = tree.state.downcast_mut::<Option<State>>();
        #[expect(clippy::float_cmp, reason = "The same input gives the same numbers")]
        let is_same = known.as_ref().is_some_and(|state| {
            state.words == self.words
                && state.size == self.size
                && state.font == font
                && state.room == room
        });
        if !is_same {
            *known = Some(self.fit(room, font));
        }
        let (width, is_cut) = known.as_ref().map_or((Size::ZERO, false), |state| {
            (state.paragraph.min_bounds(), state.is_cut)
        });
        self.is_cut.set(is_cut);
        layout::Node::new(limits.resolve(self.width, Length::Shrink, width))
    }

    fn operate(
        &mut self,
        _tree: &mut Tree,
        layout: Layout<'_>,
        _renderer: &Renderer,
        operation: &mut dyn Operation,
    ) {
        operation.text(None, layout.bounds(), &self.words);
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let Some(state) = tree.state.downcast_ref::<Option<State>>() else {
            return;
        };
        let color = self.look.as_ref().and_then(|look| look(theme).color);
        renderer.fill_paragraph(
            &state.paragraph,
            layout.position(),
            color.unwrap_or(style.text_color),
            *viewport,
        );
    }
}

struct Hint<'a, Message> {
    card: Element<'a, Message>,
    shows: Rc<Cell<bool>>,
}

impl<Message> Widget<Message, Theme, Renderer> for Hint<'_, Message> {
    fn children(&self) -> Vec<Tree> {
        vec![Tree::new(&self.card)]
    }

    fn diff(&self, tree: &mut Tree) {
        tree.diff_children(std::slice::from_ref(&self.card));
    }

    fn size(&self) -> Size<Length> {
        Size::new(Length::Shrink, Length::Shrink)
    }

    fn layout(
        &mut self,
        tree: &mut Tree,
        renderer: &Renderer,
        limits: &layout::Limits,
    ) -> layout::Node {
        if !self.shows.get() {
            return layout::Node::new(Size::ZERO);
        }
        self.card
            .as_widget_mut()
            .layout(&mut tree.children[0], renderer, limits)
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut Renderer,
        theme: &Theme,
        style: &renderer::Style,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        if self.shows.get() {
            self.card.as_widget().draw(
                &tree.children[0],
                renderer,
                theme,
                style,
                layout,
                cursor,
                viewport,
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::container;
    use iced_test::simulator;

    use super::*;

    fn at_most(count: usize) -> impl Fn(&str) -> bool {
        move |words| words.chars().count() <= count
    }

    #[test]
    fn a_cut_text_ends_with_a_sign_and_keeps_what_fits() {
        assert_eq!(cut("Triangular operations", at_most(8)), "Triangu…");
        assert_eq!(cut("Order the paper", at_most(7)), "Order…");
        assert_eq!(cut("Order", at_most(0)), "…");
    }

    #[test]
    fn a_letter_with_its_accents_stays_whole() {
        assert_eq!(cut("ae\u{301}\u{302}xyz", at_most(4)), "a…");
    }

    fn width_in(words: &str, room: f32) -> (f32, bool) {
        let line = line(words.to_owned());
        let is_cut = Rc::clone(&line.is_cut);
        let mut ui = simulator::<(), Theme, Renderer>(container(line).max_width(room));
        let width = ui.find(words).unwrap().bounds().width;
        (width, is_cut.get())
    }

    #[test]
    fn only_a_text_that_is_too_long_is_cut() {
        let words = "The tympan and the frisket of a hand press";

        let (whole, is_cut) = width_in(words, 1000.0);
        assert!(!is_cut);

        let (short, is_cut) = width_in(words, 90.0);
        assert!(is_cut);
        assert!(whole > 150.0 && short <= 90.5, "{whole} {short}");
    }

    #[test]
    fn a_text_has_the_width_that_its_label_gets() {
        let words = "Illustration";

        let label = container(line(words).font(crate::font::UI));
        let mut ui = simulator::<(), Theme, Renderer>(label);
        let shown = ui.find(words).unwrap().bounds().width;

        let measured = width_of(words, font_size::BODY, crate::font::UI);
        assert!((measured - shown).abs() < 1.0, "{measured} {shown}");
        assert!(width_of(words, font_size::SMALL, crate::font::UI) < measured);
    }
}
