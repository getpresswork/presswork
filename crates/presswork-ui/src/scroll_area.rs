//! What a scroll area shows of its content, for a widget around the area.

use iced::advanced::Layout;
use iced::advanced::widget::operation::{Operation, Scrollable};
use iced::advanced::widget::{Id, Tree};
use iced::widget::scrollable::AbsoluteOffset;
use iced::{Element, Rectangle, Renderer, Size, Vector};

/// The part of the content that the area shows.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Shown {
    pub(crate) area: Size,
    pub(crate) content: Size,
    pub(crate) offset: Vector,
}

/// Finds the first scroll area. With a place, the area moves there from left to right.
#[derive(Default)]
struct Find {
    shown: Option<Shown>,
    left: Option<f32>,
}

impl Operation for Find {
    fn traverse(&mut self, operate: &mut dyn FnMut(&mut dyn Operation)) {
        if self.shown.is_none() {
            operate(self);
        }
    }

    fn scrollable(
        &mut self,
        _id: Option<&Id>,
        bounds: Rectangle,
        content_bounds: Rectangle,
        translation: Vector,
        state: &mut dyn Scrollable,
    ) {
        if self.shown.is_some() {
            return;
        }
        self.shown = Some(Shown {
            area: bounds.size(),
            content: content_bounds.size(),
            offset: translation,
        });
        if let Some(left) = self.left {
            state.scroll_to(AbsoluteOffset {
                x: Some(left),
                y: None,
            });
        }
    }
}

fn find<Message>(
    content: &mut Element<'_, Message>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
    left: Option<f32>,
) -> Option<Shown> {
    let mut find = Find { shown: None, left };
    content
        .as_widget_mut()
        .operate(tree, layout, renderer, &mut find);
    find.shown
}

pub(crate) fn shown<Message>(
    content: &mut Element<'_, Message>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
) -> Option<Shown> {
    find(content, tree, layout, renderer, None)
}

pub(crate) fn scroll_to_left<Message>(
    content: &mut Element<'_, Message>,
    tree: &mut Tree,
    layout: Layout<'_>,
    renderer: &Renderer,
    left: f32,
) {
    find(content, tree, layout, renderer, Some(left));
}
