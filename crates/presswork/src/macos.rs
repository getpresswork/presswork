//! The commands and the files that macOS sends to the app while it operates.

use futures::channel::mpsc::unbounded;
use iced::Task;
use winit::platform::macos::{Opened, set_open_handler};

use crate::instance::Request;
use crate::menu_bar::MenuBar;
use crate::windows::Message;

/// The files from the Finder and the links from a browser.
pub(crate) fn requests() -> Task<Message> {
    let (sender, receiver) = unbounded();
    set_open_handler(move |opened| {
        for item in opened {
            let request = match item {
                Opened::File(path) => Request::Open(path),
                Opened::Link(link) => Request::Link(link),
            };
            // The app does not receive files after its end.
            let _ = sender.unbounded_send(request);
        }
    });
    Task::run(receiver, Message::Instance)
}

/// The commands from the menu bar.
pub(crate) fn commands() -> Task<Message> {
    Task::run(MenuBar::chosen(), Message::Menu)
}
