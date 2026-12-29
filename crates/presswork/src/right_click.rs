//! The commands of the menus that open with a right-click.

use std::path::Path;

use presswork_ui::context_menu::Entry;
use presswork_ui::icon::Icon;

use crate::i18n::Localizer;

pub(crate) const COPY_PATH: &str = "right-click-copy-path";
pub(crate) const SHOW_FOLDER: &str = "right-click-show-folder";

pub(crate) fn entry<Message>(
    localizer: &Localizer,
    icon: Icon,
    id: &str,
    message: Message,
) -> Entry<Message> {
    Entry::new(icon, localizer.text(id), message)
}

/// The commands for each file that has a place on this computer or in a project.
pub(crate) fn path_entries<Message>(
    localizer: &Localizer,
    path: &Path,
    on_this_computer: bool,
    copy: fn(std::path::PathBuf) -> Message,
    show: fn(std::path::PathBuf) -> Message,
) -> Vec<Entry<Message>> {
    let mut entries =
        vec![entry(localizer, Icon::Copy, COPY_PATH, copy(path.to_path_buf())).group()];
    if on_this_computer {
        let show = show(path.to_path_buf());
        entries.push(entry(localizer, Icon::FolderOpen, SHOW_FOLDER, show));
    }
    entries
}
