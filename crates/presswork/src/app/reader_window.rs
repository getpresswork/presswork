//! The pages of a source in their own window, for example on a second screen.

use iced::widget::{column, row, space};
use iced::{Element, Size, Task, window};
use presswork_ui::widget::text;
use presswork_ui::{font, space as gap};

use super::{App, Message, Pane, island, surface};
use crate::chrome::{self, Controls};
use crate::library_view::LibraryView;
use crate::pdf_view::{PdfView, Spot};

const WINDOW: Size = Size::new(900.0, 960.0);

/// A source is a file of the library or a file in the project folder. One of each can be open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reader {
    Library,
    Project,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ReaderWindow {
    id: window::Id,
    reader: Reader,
    /// The place of the pages before they moved. They go back there when the window closes.
    was_beside: bool,
}

impl App {
    pub(super) fn reader_window(&self) -> Option<window::Id> {
        self.beside.reader_window.map(|shown| shown.id)
    }

    pub(super) fn is_in_window(&self, reader: Reader) -> bool {
        self.beside
            .reader_window
            .is_some_and(|shown| shown.reader == reader)
    }

    fn is_open(&self, reader: Reader) -> bool {
        match reader {
            Reader::Project => self.beside.source.is_some(),
            Reader::Library => self.library.as_ref().is_some_and(LibraryView::has_reader),
        }
    }

    /// The source that the pane next to the text shows.
    pub(super) fn reader_in_pane(&self) -> Option<Reader> {
        [Reader::Project, Reader::Library]
            .into_iter()
            .find(|reader| self.is_open(*reader) && !self.is_in_window(*reader))
    }

    /// Without other pages for the pane, its button shows the window.
    pub(super) fn window_of_pane(&self, pane: Pane) -> Option<window::Id> {
        match pane {
            Pane::Preview => self.preview_window,
            Pane::Source if self.beside.picture.is_none() && self.reader_in_pane().is_none() => {
                self.reader_window()
            }
            _ => None,
        }
    }

    pub(super) fn reader_title(&self, reader: Reader) -> Option<&str> {
        match reader {
            Reader::Project => self.beside.source.as_ref().map(PdfView::title),
            Reader::Library => self.library.as_ref()?.reader_title(),
        }
    }

    pub(super) fn reader_pages(&self, reader: Reader, spot: Spot) -> Option<Element<'_, Message>> {
        match reader {
            Reader::Project => {
                let source = self.beside.source.as_ref()?;
                Some(source.view_at(spot, &self.localizer).map(Message::Source))
            }
            Reader::Library => {
                let pages = self.library.as_ref()?.view_pages(spot, &self.localizer)?;
                Some(pages.map(Message::Library))
            }
        }
    }

    fn keep_reader_place(&mut self, reader: Reader) {
        match reader {
            Reader::Project => {
                if let Some(source) = &mut self.beside.source {
                    source.keep_place();
                }
            }
            Reader::Library => {
                if let Some(library) = &mut self.library {
                    library.keep_place();
                }
            }
        }
    }

    pub(super) fn move_reader(&mut self, reader: Reader, spot: Spot) -> Task<Message> {
        match spot {
            Spot::Research => Task::none(),
            Spot::Beside => self.show_beside(reader),
            Spot::Window => self.show_in_window(reader),
        }
    }

    fn show_beside(&mut self, reader: Reader) -> Task<Message> {
        self.beside.picture = None;
        if reader == Reader::Library && !self.is_in_window(Reader::Project) {
            self.beside.source = None;
        }
        self.keep_reader_place(reader);
        let window = self
            .beside
            .reader_window
            .take_if(|shown| shown.reader == reader);
        let close = window.map_or_else(Task::none, |shown| window::close(shown.id));
        Task::batch([close, self.show_pane(Pane::Source)])
    }

    fn show_in_window(&mut self, reader: Reader) -> Task<Message> {
        let was_beside = self.shows_pane(Pane::Source) && self.reader_in_pane() == Some(reader);
        self.keep_reader_place(reader);
        let (id, open) = if let Some(shown) = self.beside.reader_window {
            self.keep_reader_place(shown.reader);
            (shown.id, window::gain_focus(shown.id))
        } else {
            let (id, open) = window::open(chrome::settings(WINDOW, Controls::CURRENT));
            tracing::debug!("Source window opened");
            (id, open.discard())
        };
        self.beside.reader_window = Some(ReaderWindow {
            id,
            reader,
            was_beside,
        });
        if was_beside && self.window_of_pane(Pane::Source).is_some() {
            self.preview.keep_position();
            self.pane = Pane::Preview;
        }
        open
    }

    /// A different file of the project folder opens where the last one shows.
    pub(super) fn show_project_file(&mut self) -> Task<Message> {
        match self.reader_window() {
            Some(id) if self.is_in_window(Reader::Project) => window::gain_focus(id),
            _ => self.show_pane(Pane::Source),
        }
    }

    /// A different file of the library opens in the window, so that window comes to the front.
    pub(super) fn focus_library_window(&self) -> Task<Message> {
        match self.reader_window() {
            Some(id) if self.is_in_window(Reader::Library) => window::gain_focus(id),
            _ => Task::none(),
        }
    }

    /// The window has no function after its source closes, for example with the project.
    pub(super) fn close_empty_reader_window(&self) -> Task<Message> {
        match self.beside.reader_window {
            Some(shown) if !self.is_open(shown.reader) => window::close(shown.id),
            _ => Task::none(),
        }
    }

    pub(super) fn reader_window_closed(&mut self, id: window::Id) -> bool {
        let Some(shown) = self.beside.reader_window.take_if(|shown| shown.id == id) else {
            return false;
        };
        self.keep_reader_place(shown.reader);
        if shown.was_beside && self.is_open(shown.reader) && self.pane == Pane::Preview {
            self.preview.keep_position();
            self.pane = Pane::Source;
        }
        true
    }

    pub(super) fn view_reader_window(&self, id: window::Id) -> Option<Element<'_, Message>> {
        let shown = self.beside.reader_window.filter(|shown| shown.id == id)?;
        let frame = self.frame(id);
        let title = row![
            space().width(gap::S),
            text(self.window_title(id)).font(font::UI_MEDIUM)
        ];
        let pages = self.reader_pages(shown.reader, Spot::Window);
        let content = column![
            chrome::bar(frame, &self.localizer, title),
            surface(island(pages.unwrap_or_else(|| space().into())))
        ];
        Some(chrome::window(frame, content))
    }

    pub(super) fn reader_window_title(&self, id: window::Id) -> Option<String> {
        let shown = self.beside.reader_window.filter(|shown| shown.id == id)?;
        self.reader_title(shown.reader).map(str::to_owned)
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::super::send;
    use super::super::sources::tests::{opened, reader, text, with_pages};
    use super::*;
    use crate::library_view;
    use crate::pdf_view;
    use crate::workspace::Workspace;

    fn detach(app: &mut App) -> window::Id {
        reader(app, pdf_view::Message::Show(Spot::Window));
        app.reader_window().unwrap()
    }

    fn shows(content: Element<'_, Message>, words: &str) -> bool {
        simulator(content).find(words).is_ok()
    }

    fn project_file(app: &mut App) {
        let page = presswork_ocr::testing::lines(&["A page of the folder."]);
        let file = presswork_ocr::testing::pdf(&[page]);
        let pages = presswork_ocr::PdfReader::open(file).unwrap();
        app.beside.source = Some(PdfView::local("scan.pdf".to_owned()));
        let opened = app.update(Message::Source(pdf_view::Message::Opened(Ok(pages))));
        for message in crate::testing::run_task(opened) {
            send(app, message);
        }
    }

    #[test]
    fn the_source_moves_into_its_own_window_and_research_shows_the_list() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        assert!(!shows(app.view(), "Find in the pages"));

        let window = detach(&mut app);

        assert!(app.owns(window));
        assert_eq!(app.window_title(window), "Field Notes");
        assert!(shows(app.view_window(window), "Insert the page"));
        assert!(shows(app.view(), "Find in the pages"));
    }

    #[test]
    fn the_pages_go_back_to_research_when_the_window_closes() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));
        let window = detach(&mut app);

        assert!(!app.window_closed(window));

        assert_eq!(app.reader_window(), None);
        assert!(!shows(app.view(), "Find in the pages"));
    }

    #[test]
    fn the_preview_shows_next_to_the_text_while_the_source_is_in_its_window() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        reader(&mut app, pdf_view::Message::Show(Spot::Beside));
        assert_eq!(app.pane, Pane::Source);

        let window = detach(&mut app);
        assert_eq!(app.pane, Pane::Preview);
        assert!(app.shows_pane(Pane::Preview));

        app.window_closed(window);
        assert_eq!(app.pane, Pane::Source);
        assert!(app.shows_pane(Pane::Source));
    }

    #[test]
    fn the_button_of_the_pane_brings_the_window_to_the_front() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let _ = detach(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Write));

        let front = app.toggle_pane(Pane::Source);

        assert!(front.units() > 0);
        assert_eq!(app.pane, Pane::Preview);
    }

    #[test]
    fn the_window_can_give_its_pages_to_the_pane() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let _ = detach(&mut app);

        reader(&mut app, pdf_view::Message::Show(Spot::Beside));

        assert_eq!(app.reader_window(), None);
        assert_eq!((app.workspace, app.pane), (Workspace::Write, Pane::Source));
    }

    #[test]
    fn a_file_of_the_folder_shows_next_to_a_source_in_its_window() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let window = detach(&mut app);

        project_file(&mut app);

        assert_eq!(app.reader_in_pane(), Some(Reader::Project));
        assert_eq!(app.source_title(), Some("scan.pdf"));
        assert_eq!(app.window_title(window), "Field Notes");
    }

    #[test]
    fn each_source_inserts_its_own_text() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let _ = detach(&mut app);
        project_file(&mut app);

        send(&mut app, Message::Source(pdf_view::Message::Insert));
        assert!(text(&app).contains("A page of the folder."));
        assert!(!text(&app).contains("start with good paper"));

        reader(&mut app, pdf_view::Message::Insert);
        assert!(text(&app).contains("start with good paper"));
    }

    #[test]
    fn a_different_work_opens_in_the_same_window() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let window = detach(&mut app);
        let edition = app.library.as_ref().unwrap().reading_place().unwrap().0;

        let read = library_view::Message::Read(edition, None);
        send(&mut app, Message::Library(read));

        assert_eq!(app.reader_window(), Some(window));
        assert!(app.is_in_window(Reader::Library));
        assert!(app.focus_library_window().units() > 0);
    }

    #[test]
    fn escape_in_research_does_not_close_the_source_in_its_window() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let window = detach(&mut app);
        send(&mut app, Message::SelectWorkspace(Workspace::Research));

        for message in crate::testing::run_task(app.escape()) {
            send(&mut app, message);
        }

        assert_eq!(app.window_title(window), "Field Notes");
    }

    #[test]
    fn the_window_closes_when_its_source_is_gone() {
        let (mut app, _folder) = opened("");
        with_pages(&mut app);
        let window = detach(&mut app);
        assert_eq!(app.close_empty_reader_window().units(), 0);

        app.library = None;

        assert!(app.close_empty_reader_window().units() > 0);
        let _ = simulator(app.view_window(window));
    }
}
