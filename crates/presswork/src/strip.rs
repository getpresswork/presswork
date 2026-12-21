use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Id, button, column, container, space, stack, tooltip};
use iced::{Element, Fill};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::{size, space as gap, style};

use crate::app::Message;
use crate::chrome;

pub(crate) const FILES: &str = "strip-files";
pub(crate) const SEARCH: &str = "strip-search";
pub(crate) const OUTLINE: &str = "strip-outline";
pub(crate) const TICKETS: &str = "strip-tickets";
pub(crate) const RELATED: &str = "strip-related";
pub(crate) const LOGS: &str = "strip-logs";
pub(crate) const PREVIEW: &str = "strip-preview";
pub(crate) const DOCS: &str = "strip-docs";
pub(crate) const PACKAGES: &str = "strip-packages";
pub(crate) const HISTORY: &str = "strip-history";
pub(crate) const CHAT: &str = "strip-chat";
pub(crate) const INBOX: &str = "strip-inbox";

const MARK: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Side {
    Left,
    Right,
}

#[derive(Debug)]
pub(crate) struct Tool {
    pub(crate) id: &'static str,
    pub(crate) symbol: Icon,
    pub(crate) words: String,
    pub(crate) unread: usize,
    pub(crate) open: bool,
    pub(crate) message: Message,
}

pub(crate) fn mark_id(id: &str) -> String {
    format!("{id}-unread")
}

pub(crate) fn view<'a>(side: Side, top: Vec<Tool>, bottom: Vec<Tool>) -> Element<'a, Message> {
    if top.is_empty() && bottom.is_empty() {
        return space().width(size::ISLAND_GAP).into();
    }
    let group = |tools: Vec<Tool>| {
        column(tools.into_iter().map(|tool| tool_button(side, tool))).spacing(gap::XS)
    };
    column![group(top), space().height(Fill), group(bottom)]
        .width(size::STRIP)
        .height(Fill)
        .padding([size::ISLAND_GAP, 0.0])
        .align_x(Horizontal::Center)
        .into()
}

fn tool_button<'a>(side: Side, tool: Tool) -> Element<'a, Message> {
    let words = if tool.unread > 0 {
        format!("{} {}", tool.words, tool.unread)
    } else {
        tool.words
    };
    let control = button(container(icon(tool.symbol).size(size::ICON_STRIP)).center(Fill))
        .width(size::STRIP_BUTTON)
        .height(size::STRIP_BUTTON)
        .padding(0)
        .style(style::strip(tool.open))
        .on_press(tool.message);
    let mut layers = stack![control];
    if tool.unread > 0 && !tool.open {
        let mark = container(space().width(MARK).height(MARK))
            .id(Id::from(mark_id(tool.id)))
            .style(style::mark);
        layers = layers.push(
            container(mark)
                .width(size::STRIP_BUTTON)
                .height(size::STRIP_BUTTON)
                .padding(gap::XS)
                .align_x(Horizontal::Right)
                .align_y(Vertical::Top),
        );
    }
    let position = match side {
        Side::Left => tooltip::Position::Right,
        Side::Right => tooltip::Position::Left,
    };
    container(chrome::tip(layers, words, position))
        .id(tool.id)
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::selector::id;
    use iced_test::simulator;

    use super::*;

    fn tool(unread: usize, open: bool) -> Tool {
        Tool {
            id: INBOX,
            symbol: Icon::Inbox,
            words: "Inbox".to_owned(),
            unread,
            open,
            message: Message::ToggleMenu,
        }
    }

    #[test]
    fn a_click_on_a_tool_sends_its_message() {
        for unread in [0, 3] {
            let mut ui = simulator(view(Side::Left, vec![tool(unread, false)], Vec::new()));

            ui.click(id(INBOX)).unwrap();

            let messages: Vec<Message> = ui.into_messages().collect();
            assert!(
                matches!(messages.as_slice(), [Message::ToggleMenu]),
                "{messages:?}"
            );
        }
    }

    #[test]
    fn a_closed_tool_with_unread_items_has_a_mark() {
        for (unread, open, marked) in [(0, false, false), (3, false, true), (3, true, false)] {
            let mut ui = simulator(view(Side::Right, Vec::new(), vec![tool(unread, open)]));

            assert_eq!(ui.find(id(mark_id(INBOX))).is_ok(), marked);
        }
    }

    #[test]
    fn a_strip_without_tools_is_only_a_gap() {
        let mut ui = simulator(iced::widget::row![
            view(Side::Left, Vec::new(), Vec::new()),
            container("Editor").id("editor")
        ]);

        let editor = ui.find(id("editor")).unwrap().bounds();

        assert!((editor.x - size::ISLAND_GAP).abs() < 0.5, "{editor:?}");
    }
}
