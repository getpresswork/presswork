use std::path::{Path, PathBuf};

use iced::alignment::Vertical;
use iced::widget::scrollable::{Direction, Scrollbar};
use iced::widget::{button, container, row, scrollable, tooltip};
use iced::{Element, Fill};
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::entrance::Ground;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::soft_edges::soft_edges;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::{font_size, size, space as gap};

use crate::app::Pane;
use crate::chrome;
use crate::file_panel::file_mark;
use crate::files;
use crate::i18n::Localizer;
use crate::right_click::{entry, path_entries};
use crate::room::Room;
use crate::workspace::Workspace;

pub(crate) const LIST: &str = "editor-tabs";
pub(crate) const ACTIVE: &str = "editor-tab-active";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 3] = ["tab-close", "tab-menu-close", "tab-menu-close-others"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Select(PathBuf),
    Close(PathBuf),
    CloseOthers(PathBuf),
    CopyPath(PathBuf),
    ShowFolder(PathBuf),
}

#[derive(Debug, Default, PartialEq)]
pub(crate) struct TabPlace {
    pub(crate) file: Option<PathBuf>,
    pub(crate) workspace: Workspace,
    pub(crate) room: Room,
    pub(crate) pane: Pane,
    pub(crate) tools: usize,
    pub(crate) alone: bool,
}

#[derive(Debug, Default)]
pub(crate) struct EditorTabs {
    open: Vec<PathBuf>,
    used: Vec<PathBuf>,
    place: Option<(usize, TabPlace)>,
}

impl EditorTabs {
    /// The active tab comes into view again, because the strip has a new
    /// width.
    pub(crate) fn resized(&mut self) {
        self.place = None;
    }

    pub(crate) fn add(&mut self, path: &Path) {
        if !self.open.iter().any(|open| open == path) {
            self.open.push(path.to_path_buf());
        }
        self.used.retain(|used| used != path);
        self.used.insert(0, path.to_path_buf());
    }

    pub(crate) fn remove(&mut self, path: &Path) {
        self.open.retain(|open| open != path);
    }

    pub(crate) fn set(&mut self, open: Vec<PathBuf>) {
        self.open = open;
    }

    pub(crate) fn go_to(&mut self, place: TabPlace) -> bool {
        let place = Some((self.open.len(), place));
        let moved = self.place != place;
        self.place = place;
        moved
    }

    pub(crate) fn clear(&mut self) {
        self.open.clear();
        self.used.clear();
    }

    pub(crate) fn recent(&self, active: Option<&Path>, files: &[PathBuf]) -> Vec<PathBuf> {
        let mut recent: Vec<PathBuf> = active.map(Path::to_path_buf).into_iter().collect();
        recent.extend(
            self.used
                .iter()
                .filter(|used| files.contains(used) && Some(used.as_path()) != active)
                .cloned(),
        );
        recent
    }

    pub(crate) fn shown(&self, active: Option<&Path>, files: &[PathBuf]) -> Vec<PathBuf> {
        let mut shown: Vec<PathBuf> = self
            .open
            .iter()
            .filter(|open| files.contains(open))
            .cloned()
            .collect();
        if let Some(active) = active
            && !shown.iter().any(|open| open == active)
        {
            shown.push(active.to_path_buf());
        }
        shown
    }

    pub(crate) fn close(
        &mut self,
        path: &Path,
        active: Option<&Path>,
        files: &[PathBuf],
    ) -> Option<PathBuf> {
        let shown = self.shown(active, files);
        let position = shown.iter().position(|open| open == path)?;
        if shown.len() < 2 {
            return None;
        }
        self.open.retain(|open| open != path);
        if active != Some(path) {
            return None;
        }
        let next = shown
            .get(position + 1)
            .or_else(|| position.checked_sub(1).and_then(|before| shown.get(before)));
        next.cloned()
    }
}

pub(crate) fn view<'a>(
    shown: Vec<PathBuf>,
    active: Option<&Path>,
    unsaved: &[PathBuf],
    on_this_computer: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let closable = shown.len() > 1;
    let tabs = shown.into_iter().map(|path| {
        let selected = active == Some(path.as_path());
        let marked = unsaved.contains(&path);
        let tab = tab(path.clone(), selected, marked, closable, localizer);
        let localizer = localizer.clone();
        let tab = context_menu(tab, path.clone(), move || {
            entries(&localizer, &path, closable, on_this_computer)
        })
        .without_mark();
        if selected {
            container(tab).id(ACTIVE).into()
        } else {
            tab.into()
        }
    });
    let tabs = scrollable(row(tabs).spacing(gap::XXS).align_y(Vertical::Center))
        .direction(Direction::Horizontal(
            Scrollbar::new().width(0).scroller_width(0),
        ))
        .id(LIST)
        .width(Fill);
    soft_edges(tabs, Ground::Island)
}

fn entries(
    localizer: &Localizer,
    path: &Path,
    closable: bool,
    on_this_computer: bool,
) -> Vec<Entry<Message>> {
    let close = Message::Close(path.to_path_buf());
    let others = Message::CloseOthers(path.to_path_buf());
    let mut entries = vec![
        entry(localizer, Icon::X, "tab-menu-close", close)
            .keys(chrome::shortcut(localizer, 'W'))
            .enabled(closable),
        entry(localizer, Icon::CopyX, "tab-menu-close-others", others).enabled(closable),
    ];
    entries.extend(path_entries(
        localizer,
        path,
        on_this_computer,
        Message::CopyPath,
        Message::ShowFolder,
    ));
    entries
}

fn tab<'a>(
    path: PathBuf,
    selected: bool,
    marked: bool,
    closable: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let name = path.file_name().map_or_else(
        || files::display_path(&path),
        |name| name.to_string_lossy().into_owned(),
    );
    let mut label = row![file_mark(&path), text(name).size(font_size::SMALL),]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
    if marked {
        label = label.push(
            text("\u{2022}")
                .size(font_size::SMALL)
                .style(style::tone(Tone::Accent)),
        );
    }
    if closable {
        let close = button(icon(Icon::X).size(size::ICON_SMALL))
            .padding(0)
            .style(style::ghost)
            .on_press(Message::Close(path.clone()));
        label = label.push(chrome::tip(
            close,
            localizer.text("tab-close"),
            tooltip::Position::Bottom,
        ));
    }
    let words = files::display_path(&path);
    chrome::tip(
        button(label)
            .padding([gap::XXS, gap::S])
            .style(style::tab(selected))
            .on_press(Message::Select(path)),
        words,
        tooltip::Position::Bottom,
    )
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::testing::right_click;

    fn paths(names: &[&str]) -> Vec<PathBuf> {
        names.iter().map(PathBuf::from).collect()
    }

    fn files() -> Vec<PathBuf> {
        paths(&[
            "main.typ",
            "chapters/one.typ",
            "chapters/two.typ",
            "notes.md",
        ])
    }

    fn tabs(names: &[&str]) -> EditorTabs {
        let mut tabs = EditorTabs::default();
        for name in names {
            tabs.add(Path::new(name));
        }
        tabs
    }

    #[test]
    fn each_text_of_the_tabs_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_tabs_keep_the_order_of_opening_and_show_the_active_file() {
        let tabs = tabs(&["chapters/two.typ", "main.typ", "chapters/two.typ"]);

        assert_eq!(
            tabs.shown(Some(Path::new("notes.md")), &files()),
            paths(&["chapters/two.typ", "main.typ", "notes.md"])
        );
    }

    #[test]
    fn the_recent_files_start_with_the_active_file_then_the_last_used() {
        let tabs = tabs(&["main.typ", "notes.md", "chapters/one.typ", "notes.md"]);

        assert_eq!(
            tabs.recent(Some(Path::new("main.typ")), &files()),
            paths(&["main.typ", "notes.md", "chapters/one.typ"])
        );
    }

    #[test]
    fn a_deleted_file_has_no_tab() {
        let tabs = tabs(&["main.typ", "gone.typ"]);

        assert_eq!(
            tabs.shown(Some(Path::new("main.typ")), &files()),
            paths(&["main.typ"])
        );
    }

    #[test]
    fn closing_the_active_tab_shows_the_next_tab_or_the_one_before() {
        let mut middle = tabs(&["main.typ", "chapters/one.typ", "notes.md"]);
        let mut last = tabs(&["main.typ", "chapters/one.typ", "notes.md"]);

        assert_eq!(
            middle.close(
                Path::new("chapters/one.typ"),
                Some(Path::new("chapters/one.typ")),
                &files()
            ),
            Some(PathBuf::from("notes.md"))
        );
        assert_eq!(
            last.close(Path::new("notes.md"), Some(Path::new("notes.md")), &files()),
            Some(PathBuf::from("chapters/one.typ"))
        );
        assert_eq!(
            middle.shown(Some(Path::new("notes.md")), &files()),
            paths(&["main.typ", "notes.md"])
        );
    }

    #[test]
    fn closing_another_tab_keeps_the_active_file_and_the_last_tab_stays() {
        let mut tabs = tabs(&["main.typ", "notes.md"]);

        assert_eq!(
            tabs.close(Path::new("notes.md"), Some(Path::new("main.typ")), &files()),
            None
        );
        assert_eq!(
            tabs.close(Path::new("main.typ"), Some(Path::new("main.typ")), &files()),
            None
        );
        assert_eq!(
            tabs.shown(Some(Path::new("main.typ")), &files()),
            paths(&["main.typ"])
        );
    }

    #[test]
    fn a_click_selects_or_closes_a_tab() {
        let localizer = Localizer::english();
        let shown = paths(&["main.typ", "notes.md"]);
        let mut ui = simulator(view(
            shown,
            Some(Path::new("main.typ")),
            &[PathBuf::from("notes.md")],
            true,
            &localizer,
        ));

        ui.click("notes.md").unwrap();

        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Message::Select(PathBuf::from("notes.md"))]
        );
    }

    fn chosen(shown: &[&str], command: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let shown = paths(shown);
        let mut ui = simulator(view(
            shown,
            Some(Path::new("main.typ")),
            &[],
            true,
            &localizer,
        ));
        assert!(right_click(&mut ui, "main.typ"));
        ui.click(command).unwrap();
        ui.into_messages().collect()
    }

    #[test]
    fn a_right_click_on_a_tab_gives_its_commands() {
        let file = || PathBuf::from("main.typ");
        for (command, message) in [
            ("Close", Message::Close(file())),
            ("Close the others", Message::CloseOthers(file())),
            ("Copy the path", Message::CopyPath(file())),
            ("Show in folder", Message::ShowFolder(file())),
        ] {
            let messages = chosen(&["main.typ", "notes.md"], command);
            assert_eq!(messages, [message], "{command}");
        }
    }

    #[test]
    fn the_only_tab_stays_open() {
        assert_eq!(chosen(&["main.typ"], "Close"), []);
    }

    #[test]
    fn the_active_tab_comes_into_view_again_after_a_resize() {
        let mut tabs = tabs(&["main.typ"]);
        assert!(tabs.go_to(TabPlace::default()));
        assert!(!tabs.go_to(TabPlace::default()));

        tabs.resized();

        assert!(tabs.go_to(TabPlace::default()));
    }
}
