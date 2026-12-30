use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use iced::alignment::Vertical;
use iced::keyboard::{self, key};
use iced::widget::{button, column, container, row, space, tooltip};
use iced::{Color, Element, Event, Fill, Padding, event, padding, window};
use presswork_project::MANIFEST;
use presswork_ui::color::Colors;
use presswork_ui::context_menu::{self, context_menu};
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap, theme as ui_theme};

use crate::chrome;
use crate::files::display_path;
use crate::i18n::{FluentArgs, Localizer};
use crate::right_click::{entry, path_entries};
use crate::tool_header;
use crate::window_places::Folds;
use presswork_ui::widget::Look;
use presswork_ui::widget::scrollable;

pub(crate) const LIST: &str = "files-list";
pub(crate) const ACTIVE: &str = "files-active";
pub(crate) const NAME_INPUT: &str = "files-name";
const NEW: &str = "files-new-button";
const ADD: &str = "files-add-button";
pub(crate) const RENAME: &str = "files-rename-button";
pub(crate) const DELETE: &str = "files-delete-button";
const INDENT: f32 = 12.0;
const MANY: usize = 20;
const IMAGES: [&str; 7] = ["avif", "gif", "jpeg", "jpg", "png", "svg", "webp"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Toggle,
    Open(PathBuf),
    Fold(PathBuf),
    New,
    /// Starts a new file in this folder.
    NewIn(PathBuf),
    Add,
    Rename(PathBuf),
    Delete(PathBuf),
    CopyPath(PathBuf),
    ShowFolder(PathBuf),
    Name(String),
    Submit,
    ConfirmDelete,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Editing {
    New,
    Rename(PathBuf),
}

#[derive(Debug)]
pub(crate) struct FilePanel {
    open: bool,
    editing: Option<Editing>,
    name: String,
    error: Option<String>,
    deleting: Option<PathBuf>,
    selected: Option<PathBuf>,
    folds: Folds,
    followed: Option<PathBuf>,
}

impl Default for FilePanel {
    fn default() -> Self {
        Self {
            open: true,
            editing: None,
            name: String::new(),
            error: None,
            deleting: None,
            selected: None,
            folds: Folds::new(),
            followed: None,
        }
    }
}

#[derive(Debug, PartialEq, Eq)]
enum Entry<'a> {
    Folder {
        path: PathBuf,
        name: String,
        depth: usize,
    },
    File {
        path: &'a Path,
        name: String,
        depth: usize,
    },
}

impl FilePanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
        self.cancel();
    }

    pub(crate) fn start(&mut self, editing: Editing, name: String) {
        self.open = true;
        self.editing = Some(editing);
        self.name = name;
        self.error = None;
        self.deleting = None;
    }

    pub(crate) fn set_name(&mut self, name: String) {
        self.name = name;
        self.error = None;
    }

    pub(crate) fn editing(&self) -> Option<(&Editing, &str)> {
        self.editing
            .as_ref()
            .map(|editing| (editing, self.name.as_str()))
    }

    pub(crate) fn fail(&mut self, error: String) {
        self.error = Some(error);
    }

    pub(crate) fn ask_delete(&mut self, path: PathBuf) {
        self.cancel();
        self.deleting = Some(path);
    }

    pub(crate) fn deleting(&self) -> Option<&Path> {
        self.deleting.as_deref()
    }

    pub(crate) fn take_deleting(&mut self) -> Option<PathBuf> {
        self.deleting.take()
    }

    pub(crate) fn cancel(&mut self) {
        self.editing = None;
        self.name.clear();
        self.error = None;
        self.deleting = None;
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.editing.is_some() || self.deleting.is_some()
    }

    pub(crate) fn set_folds(&mut self, folds: Folds) {
        self.folds = folds;
        self.followed = None;
    }

    pub(crate) fn folds(&self) -> &Folds {
        &self.folds
    }

    pub(crate) fn fold(&mut self, folder: &Path, files: &[PathBuf]) {
        let is_folded = self.folded(files).contains(folder);
        self.folds.insert(folder.to_path_buf(), !is_folded);
    }

    fn folded(&self, files: &[PathBuf]) -> BTreeSet<PathBuf> {
        let mut folded = long_folders(files);
        for (folder, is_folded) in &self.folds {
            if *is_folded {
                folded.insert(folder.clone());
            } else {
                folded.remove(folder);
            }
        }
        folded
    }

    /// Opens the folders of the file. Returns `true` if the file is new here.
    pub(crate) fn follow(&mut self, file: Option<&Path>, files: &[PathBuf]) -> bool {
        if self.followed.as_deref() == file {
            return false;
        }
        self.followed = file.map(Path::to_path_buf);
        let Some(file) = file else {
            return false;
        };
        let folded = self.folded(files);
        for folder in file
            .ancestors()
            .skip(1)
            .filter(|path| folded.contains(*path))
        {
            self.folds.insert(folder.to_path_buf(), false);
        }
        true
    }

    pub(crate) fn select(&mut self, path: PathBuf) {
        self.selected = Some(path);
    }

    pub(crate) fn selected(&self) -> Option<&Path> {
        self.selected.as_deref()
    }

    pub(crate) fn unselect(&mut self) {
        self.selected = None;
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        files: &'a [PathBuf],
        main: &Path,
        active: Option<&Path>,
        changed: &[PathBuf],
        on_this_computer: bool,
    ) -> Element<'a, Message> {
        let folded = self.folded(files);
        let rows = shown(tree(files), &folded).map(|entry| match entry {
            Entry::Folder { path, name, depth } => {
                let is_folded = folded.contains(&path);
                let localizer = localizer.clone();
                let row = folder_row(path.clone(), name, depth, is_folded);
                context_menu(row, path.clone(), move || {
                    folder_entries(&localizer, &path, on_this_computer)
                })
                .into()
            }
            Entry::File { path, name, depth } => {
                let active = active == Some(path);
                let actions = (active && !is_fixed(path, main)).then(|| actions(localizer, path));
                let row = file_row(
                    path,
                    name,
                    depth,
                    active,
                    changed.iter().any(|changed| changed == path),
                    actions,
                );
                let localizer = localizer.clone();
                let fixed = is_fixed(path, main);
                let row = context_menu(row, path, move || {
                    file_entries(&localizer, path, fixed, on_this_computer)
                });
                if active {
                    container(row).id(ACTIVE).into()
                } else {
                    row.into()
                }
            }
        });
        // The name field is below the buttons, so a tooltip would cover it.
        let words = |id| self.editing.is_none().then(|| localizer.text(id));
        let header = tool_header::view(
            localizer,
            "files",
            localizer.text("files-title"),
            vec![
                icon_button(Icon::Paperclip, words("files-add"), Message::Add, ADD),
                icon_button(Icon::FilePlus, words("files-new"), Message::New, NEW),
            ],
            Message::Toggle,
        );
        let mut content = column![tool_header::inset(header)].spacing(gap::S);
        if self.editing.is_some() {
            content = content.push(tool_header::inset(self.name_field(localizer)));
        }
        let list = scrollable(column(rows).spacing(gap::XXS))
            .id(LIST)
            .height(Fill);
        let words = localizer.clone();
        let list = context_menu(list, LIST, move || {
            vec![
                entry(&words, Icon::FilePlus, "files-new", Message::New),
                entry(&words, Icon::Paperclip, "files-add", Message::Add),
            ]
        })
        .without_mark();
        container(content.push(list))
            .padding(tool_header::AROUND_LISTS)
            .width(Fill)
            .height(Fill)
            .style(style::panel)
            .into()
    }

    fn name_field(&self, localizer: &Localizer) -> Element<'_, Message> {
        let field = text_input(&localizer.text("files-name-placeholder"), &self.name)
            .id(NAME_INPUT)
            .on_input(Message::Name)
            .on_submit(Message::Submit)
            .size(font_size::SMALL)
            .padding([gap::XS, gap::S])
            .style(style::field);
        let error = self.error.clone().map(|error| {
            text(error)
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger))
        });
        column![field].push(error).spacing(gap::XS).into()
    }
}

pub(crate) fn is_fixed(path: &Path, main: &Path) -> bool {
    path == main || path == Path::new(MANIFEST)
}

pub(crate) fn delete_view<'a>(
    localizer: &Localizer,
    path: &Path,
    shared: bool,
) -> Element<'a, Message> {
    let body = if shared {
        "files-delete-body-shared"
    } else {
        "files-delete-body"
    };
    let mut args = FluentArgs::new();
    args.set("file", display_path(path));
    let buttons = row![
        space::horizontal(),
        dialog_button(
            localizer.text("files-cancel"),
            Message::Cancel,
            style::secondary
        ),
        dialog_button(
            localizer.text("files-delete-confirm"),
            Message::ConfirmDelete,
            style::danger
        ),
    ]
    .spacing(gap::S);
    let card = container(
        column![
            text(localizer.format("files-delete-title", &args))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            text(localizer.text(body)).style(style::muted),
            space().height(gap::XS),
            buttons,
        ]
        .spacing(gap::S),
    )
    .padding(gap::L)
    .width(size::DIALOG)
    .style(style::popup);
    presswork_ui::widget::dialog(card)
}

pub(crate) fn panel_key(
    event: Event,
    _status: event::Status,
    _window: window::Id,
) -> Option<Message> {
    let Event::Keyboard(keyboard::Event::KeyPressed { key: pressed, .. }) = event else {
        return None;
    };
    (pressed == keyboard::Key::Named(key::Named::Escape)).then_some(Message::Cancel)
}

fn actions<'a>(localizer: &Localizer, path: &Path) -> Element<'a, Message> {
    row![
        icon_button(
            Icon::Pencil,
            Some(localizer.text("files-rename")),
            Message::Rename(path.to_path_buf()),
            RENAME
        ),
        icon_button(
            Icon::Trash2,
            Some(localizer.text("files-delete")),
            Message::Delete(path.to_path_buf()),
            DELETE
        ),
    ]
    .spacing(gap::XXS)
    .into()
}

fn file_entries(
    localizer: &Localizer,
    path: &Path,
    fixed: bool,
    on_this_computer: bool,
) -> Vec<context_menu::Entry<Message>> {
    let file = path.to_path_buf();
    let folder = path.parent().map_or_else(PathBuf::new, Path::to_path_buf);
    let mut entries = vec![
        entry(
            localizer,
            Icon::FileText,
            "files-open",
            Message::Open(file.clone()),
        ),
        entry(
            localizer,
            Icon::FilePlus,
            "files-new",
            Message::NewIn(folder),
        )
        .group(),
        entry(
            localizer,
            Icon::Pencil,
            "files-rename",
            Message::Rename(file.clone()),
        )
        .enabled(!fixed),
        entry(
            localizer,
            Icon::Trash2,
            "files-delete",
            Message::Delete(file),
        )
        .enabled(!fixed),
    ];
    entries.extend(path_commands(localizer, path, on_this_computer));
    entries
}

fn folder_entries(
    localizer: &Localizer,
    folder: &Path,
    on_this_computer: bool,
) -> Vec<context_menu::Entry<Message>> {
    let new = Message::NewIn(folder.to_path_buf());
    let mut entries = vec![entry(localizer, Icon::FilePlus, "files-new", new)];
    entries.extend(path_commands(localizer, folder, on_this_computer));
    entries
}

fn path_commands(
    localizer: &Localizer,
    path: &Path,
    on_this_computer: bool,
) -> Vec<context_menu::Entry<Message>> {
    path_entries(
        localizer,
        path,
        on_this_computer,
        Message::CopyPath,
        Message::ShowFolder,
    )
}

fn icon_button<'a>(
    shape: Icon,
    words: Option<String>,
    message: Message,
    id: &'static str,
) -> Element<'a, Message> {
    let button = button(icon(shape).size(size::ICON_SMALL))
        .padding(gap::XXS)
        .style(style::ghost)
        .on_press(message);
    let button = match words {
        Some(words) => chrome::tip(button, words, tooltip::Position::Bottom),
        None => button.into(),
    };
    container(button).id(id).into()
}

fn dialog_button<'a>(words: String, message: Message, look: Look) -> Element<'a, Message> {
    presswork_ui::widget::dialog_button(words, look)
        .on_press(message)
        .with_keys()
}

fn tree(files: &[PathBuf]) -> Vec<Entry<'_>> {
    let mut entries = Vec::new();
    let mut folders: Vec<String> = Vec::new();
    for path in files {
        let parts: Vec<String> = path
            .components()
            .map(|part| part.as_os_str().to_string_lossy().into_owned())
            .collect();
        let Some((name, parents)) = parts.split_last() else {
            continue;
        };
        let common = folders
            .iter()
            .zip(parents)
            .take_while(|(open, parent)| open == parent)
            .count();
        folders.truncate(common);
        for (depth, folder) in parents.iter().enumerate().skip(common) {
            entries.push(Entry::Folder {
                path: parents[..=depth].iter().collect(),
                name: folder.clone(),
                depth,
            });
            folders.push(folder.clone());
        }
        entries.push(Entry::File {
            path,
            name: name.clone(),
            depth: parents.len(),
        });
    }
    entries
}

fn shown<'a>(
    entries: Vec<Entry<'a>>,
    folded: &BTreeSet<PathBuf>,
) -> impl Iterator<Item = Entry<'a>> {
    entries.into_iter().filter(|entry| {
        let path = match entry {
            Entry::Folder { path, .. } => path.as_path(),
            Entry::File { path, .. } => path,
        };
        !path
            .ancestors()
            .skip(1)
            .any(|folder| folded.contains(folder))
    })
}

fn long_folders(files: &[PathBuf]) -> BTreeSet<PathBuf> {
    let mut folders: BTreeMap<&Path, (usize, bool)> = BTreeMap::new();
    for file in files {
        let is_text = file.extension().is_some_and(|extension| extension == "typ");
        for folder in file.ancestors().skip(1) {
            let (count, has_text) = folders.entry(folder).or_default();
            *count += 1;
            *has_text |= is_text;
        }
    }
    folders
        .into_iter()
        .filter(|(folder, (count, has_text))| {
            *count > MANY && !has_text && !folder.as_os_str().is_empty()
        })
        .map(|(folder, _)| folder.to_path_buf())
        .collect()
}

fn is_image(path: &Path) -> bool {
    path.extension().is_some_and(|extension| {
        IMAGES
            .iter()
            .any(|image| extension.eq_ignore_ascii_case(image))
    })
}

fn file_icon(path: &Path) -> Icon {
    if is_image(path) {
        Icon::FileImage
    } else {
        Icon::FileText
    }
}

/// The icon of a file. Its color shows the kind of the file.
pub(crate) fn file_mark<'a, M: 'a>(path: &Path) -> Element<'a, M> {
    let path_of_color = path.to_owned();
    icon(file_icon(path))
        .size(size::ICON_SMALL)
        .style(move |theme| iced::widget::text::Style {
            color: Some(file_color(&path_of_color, ui_theme::colors(theme))),
        })
        .into()
}

/// The colors of the source text, because the status colors are only for a status.
fn file_color(path: &Path, colors: &Colors) -> Color {
    let extension = path.extension().map(std::ffi::OsStr::to_ascii_lowercase);
    match extension.as_deref().and_then(std::ffi::OsStr::to_str) {
        Some("typ") => colors.editor.function,
        Some("py") => colors.editor.keyword,
        Some("bib" | "yml" | "yaml" | "csv" | "json") => colors.editor.string,
        _ if is_image(path) => colors.editor.number,
        _ => colors.ink_muted,
    }
}

fn indent(depth: usize) -> f32 {
    f32::from(u16::try_from(depth).unwrap_or(u16::MAX)) * INDENT
}

fn folder_row<'a>(
    path: PathBuf,
    name: String,
    depth: usize,
    is_folded: bool,
) -> Element<'a, Message> {
    let chevron = if is_folded {
        Icon::ChevronRight
    } else {
        Icon::ChevronDown
    };
    let content = row![
        icon(chevron).size(size::ICON_SMALL).style(style::muted),
        line(name).style(style::muted).width(Fill)
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    button(content)
        .width(Fill)
        .height(size::ROW)
        .padding(row_padding(depth))
        .style(style::list_item(false))
        .on_press(Message::Fold(path))
        .into()
}

fn row_padding(depth: usize) -> Padding {
    padding::left(indent(depth) + gap::S)
        .right(gap::S)
        .top(gap::XS)
        .bottom(gap::XS)
}

fn file_row<'a>(
    path: &Path,
    name: String,
    depth: usize,
    active: bool,
    changed: bool,
    actions: Option<Element<'a, Message>>,
) -> Element<'a, Message> {
    let mut content = row![file_mark(path), line(name).width(Fill)]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
    if changed {
        content = content.push(text("•").size(font_size::BODY).style(style::muted));
    }
    if let Some(actions) = actions {
        content = content.push(actions);
    }
    button(content)
        .width(Fill)
        .height(size::ROW)
        .padding(row_padding(depth))
        .style(style::list_item(active))
        .on_press(Message::Open(path.to_path_buf()))
        .into()
}

#[cfg(test)]
mod tests {
    use iced::keyboard::key;
    use iced_test::{Simulator, selector, simulator};

    use super::*;
    use crate::testing::key_press;
    use crate::testing::right_click;

    fn files() -> Vec<PathBuf> {
        [
            "chapters/one.typ",
            "chapters/two.typ",
            "main.typ",
            "presswork.toml",
        ]
        .into_iter()
        .map(PathBuf::from)
        .collect()
    }

    fn panel_view<'a>(
        panel: &'a FilePanel,
        files: &'a [PathBuf],
        active: &str,
    ) -> Element<'a, Message> {
        panel.view(
            &Localizer::english(),
            files,
            Path::new("main.typ"),
            Some(Path::new(active)),
            &[],
            true,
        )
    }

    fn messages(ui: Simulator<'_, Message>) -> Vec<Message> {
        ui.into_messages().collect()
    }

    #[test]
    fn the_tree_puts_each_file_under_its_folder() {
        let files = files();

        let names: Vec<(String, usize)> = tree(&files)
            .into_iter()
            .map(|entry| match entry {
                Entry::Folder { name, depth, .. } => (format!("{name}/"), depth),
                Entry::File { name, depth, .. } => (name, depth),
            })
            .collect();

        assert_eq!(
            names,
            [
                ("chapters/".to_owned(), 0),
                ("one.typ".to_owned(), 1),
                ("two.typ".to_owned(), 1),
                ("main.typ".to_owned(), 0),
                ("presswork.toml".to_owned(), 0),
            ]
        );
    }

    fn book() -> Vec<PathBuf> {
        let tables = (0..=MANY).map(|number| format!("data/tables/table{number}.csv"));
        ["chapters/one.typ", "data/notes.csv"]
            .into_iter()
            .map(str::to_owned)
            .chain(tables)
            .chain(["main.typ".to_owned()])
            .map(PathBuf::from)
            .collect()
    }

    fn sees(panel: &FilePanel, files: &[PathBuf], words: &str) -> bool {
        simulator::simulator(panel_view(panel, files, "main.typ"))
            .find(words)
            .is_ok()
    }

    #[test]
    fn a_long_folder_without_text_starts_folded() {
        let files = book();
        let mut panel = FilePanel::default();
        assert!(sees(&panel, &files, "one.typ"));
        assert!(sees(&panel, &files, "data"));
        assert!(!sees(&panel, &files, "notes.csv"));

        panel.fold(Path::new("data"), &files);
        assert!(sees(&panel, &files, "notes.csv"));
        assert!(!sees(&panel, &files, "table1.csv"));

        panel.fold(Path::new("data/tables"), &files);
        assert!(sees(&panel, &files, "table1.csv"));
    }

    #[test]
    fn a_click_on_a_folder_folds_it() {
        let files = files();
        let mut panel = FilePanel::default();
        let mut ui = simulator::simulator(panel_view(&panel, &files, "main.typ"));
        ui.click("chapters").unwrap();
        assert_eq!(messages(ui), [Message::Fold(PathBuf::from("chapters"))]);

        panel.fold(Path::new("chapters"), &files);

        assert!(sees(&panel, &files, "chapters"));
        assert!(!sees(&panel, &files, "one.typ"));
    }

    #[test]
    fn a_file_that_opens_opens_its_folders_once() {
        let files = files();
        let chapters = Path::new("chapters");
        let one = Some(Path::new("chapters/one.typ"));
        let mut panel = FilePanel::default();
        panel.fold(chapters, &files);

        assert!(panel.follow(one, &files));
        assert!(sees(&panel, &files, "one.typ"));

        panel.fold(chapters, &files);
        assert!(!panel.follow(one, &files));
        assert!(!sees(&panel, &files, "one.typ"));
    }

    #[test]
    fn a_click_on_a_file_opens_it() {
        let files = files();
        let panel = FilePanel::default();
        let mut ui = simulator::simulator(panel_view(&panel, &files, "main.typ"));

        assert!(ui.find("chapters").is_ok());
        ui.click("one.typ").unwrap();

        assert_eq!(
            messages(ui),
            [Message::Open(PathBuf::from("chapters/one.typ"))]
        );
    }

    fn chosen(on: &str, command: &str) -> Vec<Message> {
        let files = files();
        let panel = FilePanel::default();
        let mut ui = simulator::simulator(panel_view(&panel, &files, "main.typ"));
        assert!(right_click(&mut ui, on), "{on} has no menu");
        ui.click(command).unwrap();
        messages(ui)
    }

    #[test]
    fn a_right_click_on_a_file_gives_its_commands() {
        let file = || PathBuf::from("chapters/one.typ");
        for (command, message) in [
            ("Open", Message::Open(file())),
            ("New file", Message::NewIn(PathBuf::from("chapters"))),
            ("Rename", Message::Rename(file())),
            ("Delete", Message::Delete(file())),
            ("Copy the path", Message::CopyPath(file())),
            ("Show in folder", Message::ShowFolder(file())),
        ] {
            assert_eq!(chosen("one.typ", command), [message], "{command}");
        }
    }

    #[test]
    fn a_right_click_on_a_folder_gives_its_commands() {
        let folder = PathBuf::from("chapters");

        assert_eq!(chosen("chapters", "New file"), [Message::NewIn(folder)]);
    }

    #[test]
    fn the_menu_of_the_main_file_cannot_delete_it() {
        assert_eq!(chosen("main.typ", "Delete"), []);
    }

    #[test]
    fn the_menu_of_a_server_project_has_no_folder_to_show() {
        let files = files();
        let panel = FilePanel::default();
        let view = panel.view(
            &Localizer::english(),
            &files,
            Path::new("main.typ"),
            None,
            &[],
            false,
        );
        let mut ui = simulator::simulator(view);

        assert!(right_click(&mut ui, "one.typ"));

        assert!(ui.find("Copy the path").is_ok());
        assert!(ui.find("Show in folder").is_err());
    }

    #[test]
    fn the_new_file_button_starts_a_new_file() {
        let files = files();
        let panel = FilePanel::default();
        let mut ui = simulator::simulator(panel_view(&panel, &files, "main.typ"));

        ui.click(selector::id(NEW)).unwrap();

        assert_eq!(messages(ui), [Message::New]);
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let files = files();
        let panel = FilePanel::default();
        let mut ui = simulator::simulator(panel_view(&panel, &files, "main.typ"));

        ui.click(selector::id(tool_header::hide_id("files")))
            .unwrap();

        assert_eq!(messages(ui), [Message::Toggle]);
    }

    #[test]
    fn the_open_file_has_buttons_to_rename_and_delete_it() {
        let files = files();
        let panel = FilePanel::default();
        let path = PathBuf::from("chapters/one.typ");

        for (button, message) in [
            (RENAME, Message::Rename(path.clone())),
            (DELETE, Message::Delete(path.clone())),
        ] {
            let mut ui = simulator::simulator(panel_view(&panel, &files, "chapters/one.typ"));

            ui.click(selector::id(button)).unwrap();

            assert_eq!(messages(ui), [message]);
        }
    }

    #[test]
    fn the_main_file_and_the_manifest_have_no_buttons_to_rename_or_delete() {
        let files = files();
        let panel = FilePanel::default();

        for active in ["main.typ", "presswork.toml"] {
            let mut ui = simulator::simulator(panel_view(&panel, &files, active));

            assert!(ui.find(selector::id(RENAME)).is_err(), "{active}");
            assert!(ui.find(selector::id(DELETE)).is_err(), "{active}");
        }
    }

    #[test]
    fn the_name_field_shows_with_its_problem() {
        let files = files();
        let mut panel = FilePanel::default();
        panel.start(Editing::New, "chapters/".to_owned());
        panel.fail("A problem.".to_owned());

        let mut ui = simulator::simulator(panel_view(&panel, &files, "main.typ"));

        assert!(ui.find(selector::id(NAME_INPUT)).is_ok());
        assert!(ui.find("A problem.").is_ok());
    }

    #[test]
    fn a_new_name_removes_the_problem() {
        let mut panel = FilePanel::default();
        panel.start(Editing::New, String::new());
        panel.fail("A problem.".to_owned());

        panel.set_name("two.typ".to_owned());

        assert_eq!(panel.error, None);
        assert_eq!(panel.editing(), Some((&Editing::New, "two.typ")));
    }

    #[test]
    fn closing_the_panel_stops_the_name_field() {
        let mut panel = FilePanel::default();
        panel.start(Editing::New, String::new());

        panel.toggle();

        assert!(!panel.is_busy());
    }

    #[test]
    fn each_kind_of_file_has_its_own_color() {
        for scheme in presswork_ui::theme::Scheme::ALL {
            let theme = scheme.theme(iced::theme::Mode::Dark);
            let colors = ui_theme::colors(&theme);
            let color = |path| file_color(Path::new(path), colors);

            assert_eq!(color("chapters/one.typ"), color("main.TYP"));
            assert_eq!(color("weights.csv"), color("library.yml"));
            assert_eq!(color("LICENSE"), colors.ink_muted);
            for (one, other) in [
                ("main.typ", "tests/test_book.py"),
                ("main.typ", "library.yml"),
                ("main.typ", "cover.png"),
                ("cover.png", "library.yml"),
            ] {
                assert_ne!(color(one), color(other), "{one} and {other}, {scheme:?}");
            }
        }
    }

    #[test]
    fn an_image_has_an_image_icon() {
        for (path, shape) in [
            ("images/cover.PNG", Icon::FileImage),
            ("figure.svg", Icon::FileImage),
            ("chapters/one.typ", Icon::FileText),
            ("LICENSE", Icon::FileText),
        ] {
            assert_eq!(
                file_icon(Path::new(path)).unicode(),
                shape.unicode(),
                "{path}"
            );
        }
    }

    #[test]
    fn a_selected_file_stays_until_another_file_opens() {
        let mut panel = FilePanel::default();

        panel.select(PathBuf::from("cover.png"));
        panel.cancel();
        assert_eq!(panel.selected(), Some(Path::new("cover.png")));

        panel.unselect();
        assert_eq!(panel.selected(), None);
    }

    #[test]
    fn the_delete_question_names_the_file_and_sends_the_answers() {
        for (label, message) in [
            ("Delete", Message::ConfirmDelete),
            ("Cancel", Message::Cancel),
        ] {
            let mut ui = simulator::simulator(delete_view(
                &Localizer::english(),
                Path::new("chapters/one.typ"),
                false,
            ));

            assert!(ui.find("Delete chapters/one.typ?").is_ok());
            assert!(
                ui.find(
                    "Presswork moves the file to the trash of the system. \
                     You can restore it from there."
                )
                .is_ok()
            );
            ui.click(label).unwrap();

            assert_eq!(messages(ui), [message], "{label}");
        }
    }

    #[test]
    fn the_delete_question_for_a_server_project_tells_that_the_file_goes_away_for_all() {
        let mut ui = simulator::simulator(delete_view(
            &Localizer::english(),
            Path::new("chapters/one.typ"),
            true,
        ));

        assert!(
            ui.find("The file goes away for each person in the project.")
                .is_ok()
        );
    }

    #[test]
    fn escape_cancels_the_name_field_and_the_question() {
        let id = window::Id::unique();

        assert_eq!(
            panel_key(key_press(key::Named::Escape), event::Status::Captured, id),
            Some(Message::Cancel)
        );
        assert_eq!(
            panel_key(key_press(key::Named::Enter), event::Status::Ignored, id),
            None
        );
    }
}
