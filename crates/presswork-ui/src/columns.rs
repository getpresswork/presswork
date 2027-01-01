//! A page with two columns: the content, and the details on gray at its right.

use iced::advanced::layout::Node;
use iced::widget::container;
use iced::{Element, Fill, Padding, Point, Size};

use crate::arranged::arranged;
use crate::{space, style};

/// The width of the column with the details.
pub const SIDE: f32 = 320.0;
const BETWEEN: f32 = space::XL;
/// From this width, the two columns are side by side.
const WIDE: f32 = 760.0;

/// The content, with a narrow column of details at its right. In a narrow window, the details
/// are below the content.
pub fn columns<'a, Message: 'a>(
    content: impl Into<Element<'a, Message>>,
    details: impl Into<Element<'a, Message>>,
) -> Element<'a, Message> {
    let details = container(details)
        .padding(Padding::new(space::M).horizontal(space::L))
        .width(Fill)
        .style(style::area);
    arranged(vec![content.into(), details.into()], |parts, limits| {
        let Size { width, height } = limits;
        let is_wide = width >= WIDE;
        let widths = if is_wide {
            [width - SIDE - BETWEEN, SIDE]
        } else {
            [width; 2]
        };
        let content = parts.layout(0, Size::new(widths[0], height));
        let details = parts.layout(1, Size::new(widths[1], height));
        let place = if is_wide {
            Point::new(widths[0] + BETWEEN, 0.0)
        } else {
            Point::new(0.0, content.size().height + BETWEEN)
        };
        let height = content.size().height.max(place.y + details.size().height);
        let parts = vec![content, details.move_to(place)];
        Node::with_children(Size::new(width, height), parts)
    })
}

#[cfg(test)]
mod tests {
    use iced::widget::button;
    use iced_test::simulator::Simulator;

    use super::*;
    use crate::widget::text;

    fn page(width: f32) -> Simulator<'static, &'static str> {
        let part = |words: &'static str| button(text(words)).on_press(words);
        let parts = columns(part("Activity"), part("Members"));
        Simulator::with_size(iced::Settings::default(), Size::new(width, 400.0), parts)
    }

    #[test]
    fn a_wide_page_has_the_details_at_the_right() {
        let mut ui = page(1000.0);
        let content = ui.find("Activity").unwrap().bounds();
        let details = ui.find("Members").unwrap().bounds();

        assert!(details.y - content.y < 1.5 * space::M);
        assert!((details.x - content.x - (1000.0 - SIDE) - space::L).abs() < 0.01);
    }

    #[test]
    fn a_narrow_page_has_the_details_below() {
        let mut ui = page(600.0);
        let content = ui.find("Activity").unwrap().bounds();
        let details = ui.find("Members").unwrap().bounds();

        assert!((details.x - content.x - space::L).abs() < 0.01);
        assert!(details.y > content.y + content.height);
    }

    #[test]
    fn the_controls_of_both_columns_operate() {
        for width in [600.0, 1000.0] {
            let mut ui = page(width);
            ui.click("Members").unwrap();
            ui.click("Activity").unwrap();

            let sent: Vec<_> = ui.into_messages().collect();
            assert_eq!(sent, ["Members", "Activity"]);
        }
    }
}
