use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Id, button, column, container, rule, space, stack, tooltip};
use iced::{Element, Event, Fill, keyboard};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::{size, space as gap, style};

use crate::app::Message;
use crate::chrome;

pub(crate) const FILES: &str = "strip-files";
pub(crate) const SEARCH: &str = "strip-search";
pub(crate) const OUTLINE: &str = "strip-outline";
pub(crate) const INDEX: &str = "strip-index";
pub(crate) const TESTS: &str = "strip-tests";
pub(crate) const TICKETS: &str = "strip-tickets";
pub(crate) const RELATED: &str = "strip-related";
pub(crate) const LOGS: &str = "strip-logs";
pub(crate) const BRIGHTNESS: &str = "strip-brightness";
pub(crate) const SETTINGS: &str = "strip-settings";
pub(crate) const PREVIEW: &str = "strip-preview";
pub(crate) const DOCS: &str = "strip-docs";
pub(crate) const PACKAGES: &str = "strip-packages";
pub(crate) const HISTORY: &str = "strip-history";
pub(crate) const SOURCE: &str = "strip-source";
pub(crate) const CHAT: &str = "strip-chat";
pub(crate) const INBOX: &str = "strip-inbox";
pub(crate) const NOTIFICATIONS: &str = "strip-notifications";

const MARK: f32 = 6.0;
const DIVIDER: f32 = 20.0;
/// The first button is in line with the first line of the islands.
const END: f32 = (size::HEADER - size::STRIP_BUTTON) / 2.0;
/// The space below the button for light and dark: the button of the settings.
pub(crate) const BELOW_BRIGHTNESS: f32 = END + size::STRIP_BUTTON + gap::XS;
const LOWER_GROUP: &str = OUTLINE;

pub(crate) const KEYS: [(&str, char); 10] = [
    (FILES, '1'),
    (TESTS, '2'),
    (SEARCH, '3'),
    (LOGS, '4'),
    (INDEX, '5'),
    (TICKETS, '6'),
    (OUTLINE, '7'),
    (RELATED, '8'),
    (CHAT, '9'),
    (INBOX, '0'),
];

pub(crate) fn jumps(modifiers: keyboard::Modifiers) -> bool {
    if cfg!(target_os = "macos") {
        modifiers.logo() && !modifiers.alt() && !modifiers.shift()
    } else {
        modifiers.alt() && !modifiers.control() && !modifiers.shift()
    }
}

/// The keys that open a tool window. A text field must not write their digits.
pub(crate) fn is_jump(event: &Event) -> bool {
    let Event::Keyboard(keyboard::Event::KeyPressed {
        key,
        physical_key,
        modifiers,
        ..
    }) = event
    else {
        return false;
    };
    let digit = key.to_latin(*physical_key);
    jumps(*modifiers) && KEYS.iter().any(|(_, key)| Some(*key) == digit)
}

fn shortcut(id: &str) -> Option<String> {
    let is_mac = cfg!(target_os = "macos");
    if id == SETTINGS {
        return Some(if is_mac { "⌘," } else { "Ctrl+," }.to_owned());
    }
    let (_, key) = KEYS.into_iter().find(|(tool, _)| *tool == id)?;
    Some(if is_mac {
        format!("⌘{key}")
    } else {
        format!("Alt+{key}")
    })
}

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
        let mut buttons = column![].spacing(gap::XS).align_x(Horizontal::Center);
        for (place, tool) in tools.into_iter().enumerate() {
            if place > 0 && tool.id == LOWER_GROUP {
                buttons = buttons
                    .push(container(rule::horizontal(1).style(style::hairline)).width(DIVIDER));
            }
            buttons = buttons.push(tool_button(side, tool));
        }
        buttons
    };
    column![group(top), space().height(Fill), group(bottom)]
        .width(size::STRIP)
        .height(Fill)
        .padding([END, 0.0])
        .align_x(Horizontal::Center)
        .into()
}

/// The tooltip of an open tool window covers its title.
fn tip_words(tool: &Tool) -> Option<String> {
    if tool.open {
        return None;
    }
    let mut words = if tool.unread > 0 {
        format!("{} {}", tool.words, tool.unread)
    } else {
        tool.words.clone()
    };
    if let Some(key) = shortcut(tool.id) {
        words = format!("{words} ({key})");
    }
    Some(words)
}

fn tool_button<'a>(side: Side, tool: Tool) -> Element<'a, Message> {
    let words = tip_words(&tool);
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
    let content = match words {
        Some(words) => chrome::tip(layers, words, position),
        None => layers.into(),
    };
    container(content).id(tool.id).into()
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
    fn only_a_closed_tool_has_a_tooltip() {
        assert_eq!(tip_words(&tool(0, true)), None);
        assert!(tip_words(&tool(3, false)).unwrap().starts_with("Inbox 3 ("));
    }

    #[test]
    fn each_shortcut_names_its_key() {
        let expected = if cfg!(target_os = "macos") {
            "⌘0"
        } else {
            "Alt+0"
        };

        assert_eq!(shortcut(INBOX).as_deref(), Some(expected));
        assert_eq!(shortcut(PREVIEW), None);
        let numbers: std::collections::HashSet<char> = KEYS.iter().map(|(_, key)| *key).collect();
        assert_eq!(numbers.len(), KEYS.len());
    }

    #[test]
    fn the_first_tool_is_in_line_with_the_title_of_an_island() {
        let mut ui = simulator(view(Side::Left, vec![tool(0, false)], Vec::new()));

        let button = ui.find(id(INBOX)).unwrap().bounds();

        assert!(
            (button.center_y() - size::HEADER / 2.0).abs() < 0.1,
            "{button:?}"
        );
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
