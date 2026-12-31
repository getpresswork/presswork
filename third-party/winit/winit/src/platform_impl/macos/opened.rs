// Presswork changed this file. Refer to third-party/winit/README.md.
//! The files and the links that the system gives to this application.

use std::path::PathBuf;
use std::sync::OnceLock;

use objc2::rc::Retained;
use objc2::{msg_send, msg_send_id};
use objc2_foundation::{NSObject, NSString};

use crate::platform::macos::Opened;

type Handler = Box<dyn Fn(Vec<Opened>) + Send + Sync>;

static HANDLER: OnceLock<Handler> = OnceLock::new();

/// Keeps the first handler only.
pub(crate) fn set_handler(handler: Handler) -> bool {
    HANDLER.set(handler).is_ok()
}

pub(super) fn open(opened: Vec<Opened>) {
    if let Some(handler) = HANDLER.get().filter(|_| !opened.is_empty()) {
        handler(opened);
    }
}

/// Reads an object of the class `NSURL`.
pub(super) fn read(url: &NSObject) -> Option<Opened> {
    // SAFETY: The object is an `NSURL`, and these are methods of this class.
    unsafe {
        if msg_send![url, isFileURL] {
            let path: Option<Retained<NSString>> = msg_send_id![url, path];
            path.map(|path| Opened::File(PathBuf::from(path.to_string())))
        } else {
            let link: Option<Retained<NSString>> = msg_send_id![url, absoluteString];
            link.map(|link| Opened::Link(link.to_string()))
        }
    }
}

#[cfg(test)]
mod tests {
    use objc2::class;

    use super::*;

    fn url(text: &str) -> Retained<NSObject> {
        let text = NSString::from_str(text);
        unsafe { msg_send_id![class!(NSURL), URLWithString: &*text] }
    }

    #[test]
    fn a_file_is_a_path_and_other_addresses_are_links() {
        let file = url("file:///Users/ann/A%20book/main.typ");
        let link = url("example://book/7?page=3");

        assert_eq!(read(&file), Some(Opened::File("/Users/ann/A book/main.typ".into())));
        assert_eq!(read(&link), Some(Opened::Link("example://book/7?page=3".to_owned())));
    }
}
