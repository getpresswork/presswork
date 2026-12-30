use std::sync::Arc;
use std::time::Duration;

use iced::Task;
use iced::widget::operation;
use presswork_api::{
    ClaudeAccess, LiftState, LiftedTable, NewPermissionRequest, Permission, TablePicture,
    TableReader,
};
use presswork_editor::Action;
use uuid::Uuid;

use super::reader_window::Reader;
use super::{App, EDITOR, Message};
use crate::library_view::{self, LibraryView};
use crate::lift_dialog::{self, LiftDialog, Place};
use crate::live_session::LiveSession;
use crate::pdf_frame::Cutout;
use crate::pdf_view::{self, PdfView};
use crate::server_dialog::{Connection, Problem, problem};
use crate::server_project::ServerProject;
use crate::workspace::Workspace;

const PAUSE: Duration = Duration::from_millis(if cfg!(test) { 1 } else { 1_000 });
/// A short loss of the connection does not lose a table that already has a cost.
const MOST_ERRORS: u32 = 15;

/// The frame that a person draws, until the dialog with its picture opens.
#[derive(Debug, Clone)]
pub(super) struct Lifting {
    reader: Reader,
    place: Place,
    access: Option<Result<ClaudeAccess, Problem>>,
}

impl App {
    /// The organization that pays for the table, and the open project if it is the same one's.
    fn lift_place(&self, reader: Reader) -> Option<Place> {
        self.live.as_ref()?;
        let server = self.server_project.as_ref();
        let own = server
            .and_then(ServerProject::organization)
            .map(|(id, _)| *id);
        let organization = match reader {
            Reader::Library => self.library.as_ref()?.organization(),
            Reader::Project => own.or_else(|| {
                let first = self.server_dialog.first_organization();
                first.map(|(id, _)| id)
            })?,
        };
        Some(Place {
            organization,
            project: server
                .filter(|_| own == Some(organization))
                .map(ServerProject::id),
        })
    }

    fn toggle_frame(&mut self, reader: Reader) -> Task<Message> {
        match reader {
            Reader::Project => match &mut self.beside.source {
                Some(source) => source.update(pdf_view::Message::Lift).map(Message::Source),
                None => Task::none(),
            },
            Reader::Library => {
                let edition = self.library.as_ref().and_then(LibraryView::reading_place);
                edition.map_or_else(Task::none, |(edition, _)| {
                    self.update_library(library_view::Message::Reader(
                        edition,
                        pdf_view::Message::Lift,
                    ))
                })
            }
        }
    }

    fn is_framing(&self, reader: Reader) -> bool {
        match reader {
            Reader::Project => self.beside.source.as_ref().is_some_and(PdfView::is_framing),
            Reader::Library => self.library.as_ref().is_some_and(LibraryView::is_framing),
        }
    }

    /// Starts the frame, and asks the server at the same time if the person can use Claude.
    pub(super) fn start_lift(&mut self, reader: Reader) -> Task<Message> {
        if self.is_framing(reader) {
            self.beside.lifting = None;
            return self.toggle_frame(reader);
        }
        let (Some(place), Some(live)) = (self.lift_place(reader), &self.live) else {
            return self.tell("lift-needs-server");
        };
        let Connection { api, token, .. } = live.connection().clone();
        self.beside.lifting = Some(Lifting {
            reader,
            place,
            access: None,
        });
        let access = Task::perform(
            async move {
                let state = api.claude(&token, place.organization, place.project).await;
                state.map(|state| state.access).map_err(problem)
            },
            |access| Message::Lift(lift_dialog::Message::Access(access)),
        );
        Task::batch([self.toggle_frame(reader), access])
    }

    pub(super) fn open_lift(&mut self, reader: Reader, cutout: Arc<Cutout>) -> Task<Message> {
        let lifting = self.beside.lifting.take();
        if let Some(lifting) = lifting.filter(|lifting| lifting.reader == reader) {
            let dialog = LiftDialog::new(lifting.place, Some(cutout), lifting.access);
            self.dialogs.lift = Some(dialog);
        }
        Task::none()
    }

    /// A person who cannot use Claude gets the reason at once, not after the frame.
    fn lift_access(&mut self, access: Result<ClaudeAccess, Problem>) -> Task<Message> {
        let is_ready = matches!(access, Ok(ClaudeAccess::Ready | ClaudeAccess::Unknown));
        let Some(lifting) = &mut self.beside.lifting else {
            return Task::none();
        };
        if is_ready {
            lifting.access = Some(access);
            return Task::none();
        }
        let (reader, place) = (lifting.reader, lifting.place);
        if !self.is_framing(reader) {
            self.beside.lifting = None;
            return Task::none();
        }
        self.dialogs.lift = Some(LiftDialog::new(place, None, Some(access)));
        self.toggle_frame(reader)
    }

    pub(super) fn lift_message(&mut self, message: lift_dialog::Message) -> Task<Message> {
        let message = match message {
            lift_dialog::Message::Access(access) if self.dialogs.lift.is_none() => {
                return self.lift_access(access);
            }
            lift_dialog::Message::Read(reader) => return self.read_table(reader),
            lift_dialog::Message::Ask => return self.ask_for_claude(),
            lift_dialog::Message::Insert => return self.insert_table(),
            lift_dialog::Message::Asked(Ok(state)) if state.allowed => return self.start_again(),
            lift_dialog::Message::Cancel => {
                self.dialogs.lift = None;
                self.beside.lifting = None;
                return Task::none();
            }
            message => message,
        };
        match &mut self.dialogs.lift {
            Some(dialog) => dialog.update(message).map(Message::Lift),
            None => Task::none(),
        }
    }

    /// An administrator permitted it in the meantime.
    fn start_again(&mut self) -> Task<Message> {
        self.dialogs.lift = None;
        match self.beside.lifting.take() {
            Some(lifting) => self.start_lift(lifting.reader),
            None => Task::none(),
        }
    }

    fn read_table(&mut self, reader: TableReader) -> Task<Message> {
        let connection = self.live.as_ref().map(LiveSession::connection).cloned();
        let Some(dialog) = &mut self.dialogs.lift else {
            return Task::none();
        };
        let Some(cutout) = dialog.picture().map(Arc::clone) else {
            return Task::none();
        };
        let request = dialog.start();
        let place = dialog.place();
        let answered = move |answer| Message::Lift(lift_dialog::Message::Answered(request, answer));
        let Some(connection) = connection else {
            return Task::done(answered(Err(Problem::Unreachable)));
        };
        let picture = TablePicture {
            picture: cutout.png.clone(),
            text: cutout.text.clone(),
            reader,
            project_id: place.project,
        };
        Task::perform(
            read(connection, place.organization, picture, PAUSE),
            answered,
        )
    }

    fn ask_for_claude(&self) -> Task<Message> {
        let (Some(dialog), Some(live)) = (&self.dialogs.lift, &self.live) else {
            return Task::none();
        };
        let Some(project) = dialog.place().project else {
            return Task::none();
        };
        let Connection { api, token, .. } = live.connection().clone();
        let request = NewPermissionRequest {
            permission: Permission::UseClaude,
            reason: dialog.reason().to_owned(),
        };
        Task::perform(
            async move {
                let asked = api.request_permission(&token, project, &request).await;
                asked.map_err(problem)
            },
            |asked| Message::Lift(lift_dialog::Message::Asked(asked)),
        )
    }

    fn insert_table(&mut self) -> Task<Message> {
        let edits_typst = self.edits_typst();
        let has_project = self.project.is_some();
        let Some(dialog) = &mut self.dialogs.lift else {
            return Task::none();
        };
        let Some(code) = dialog.code() else {
            return Task::none();
        };
        if !edits_typst {
            dialog.set_insert_problem("design-needs-typst");
            return Task::none();
        }
        let cites = dialog.cites();
        if cites && !has_project {
            dialog.set_insert_problem("library-cite-needs-document");
            return Task::none();
        }
        self.dialogs.lift = None;
        let words = format!("{}{code}", self.new_lines(true));
        let inserted = if cites {
            self.cite(&words)
        } else {
            self.show_workspace(Workspace::Write);
            let inserted = self.edit(Action::Insert(words));
            Task::batch([inserted, self.request_compile()])
        };
        Task::batch([inserted, operation::focus(EDITOR)])
    }
}

/// Sends the picture and waits for the table.
async fn read(
    connection: Connection,
    organization: Uuid,
    picture: TablePicture,
    pause: Duration,
) -> Result<LiftedTable, Problem> {
    let Connection { api, token, .. } = connection;
    let sent = api.lift_table(&token, organization, &picture).await;
    let mut table = sent.map_err(problem)?;
    let mut errors = 0;
    while table.state == LiftState::Runs {
        tokio::time::sleep(pause).await;
        match api.lifted_table(&token, table.id).await {
            Ok(next) => {
                errors = 0;
                table = next;
            }
            Err(error) => {
                errors += 1;
                if errors > MOST_ERRORS {
                    return Err(problem(error));
                }
            }
        }
    }
    Ok(table)
}

#[cfg(test)]
impl App {
    /// Shows this answer in the dialog, with its table typeset.
    pub(crate) fn lift_now(&mut self, table: LiftedTable) {
        if let Some(dialog) = &mut self.dialogs.lift {
            let request = dialog.start();
            let _ = dialog.update(lift_dialog::Message::Answered(request, Ok(table)));
            dialog.draw_now();
        }
    }
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced_test::Simulator;
    use presswork_client::Api;
    use serde_json::{Value, json};

    use super::super::sources::tests::{opened, reader, text};
    use super::*;
    use crate::pdf_page::Gesture;
    use crate::testing::{Route, run_task, serve};

    const PRESS: &str = "/api/v1/organizations/00000000-0000-0000-0000-000000000001/claude";
    const TABLE: &str = "00000000-0000-0000-0000-000000000077";

    fn access(name: &str) -> Route {
        Route::json(&format!("GET {PRESS}"), &json!({ "access": name }))
    }

    fn sent() -> Route {
        let table = json!({ "id": TABLE, "state": "runs", "reader": "quick" });
        Route::json(&format!("POST {PRESS}/tables"), &table)
    }

    fn weights() -> Value {
        json!({
            "id": TABLE, "state": "done", "reader": "quick", "cost": 1_200_000,
            "second": { "name": "Opus", "cost": 41_000_000 },
            "table": {
                "caption": "Paper weights", "columns": ["left", "right"], "header_rows": 0,
                "rows": [["Text", "80"], ["Cover", "300"]],
                "merged": [], "lines": [0, 2], "notes": [],
            },
        })
    }

    fn with_server(routes: Vec<Route>) -> (App, tempfile::TempDir) {
        let (mut app, folder) = opened("Paper has a weight.");
        app.live = Some(LiveSession::new(Connection {
            api: Api::new(&serve(routes)).unwrap(),
            token: "pws_ann".to_owned(),
            user_name: "Ann".to_owned(),
        }));
        let page = presswork_ocr::testing::lines(&["Paper weights", "Text 80", "Cover 200"]);
        let file = presswork_ocr::testing::pdf(&[page]);
        let pages = presswork_ocr::PdfReader::open(file).unwrap();
        reader(&mut app, pdf_view::Message::Opened(Ok(pages)));
        (app, folder)
    }

    fn draws_a_frame(app: &mut App) {
        for gesture in [
            Gesture::Press(Point::ORIGIN),
            Gesture::Drag(Point::new(2_000.0, 2_000.0)),
            Gesture::Release,
        ] {
            reader(app, pdf_view::Message::Gesture(0, gesture));
        }
    }

    fn does(app: &mut App, message: lift_dialog::Message) {
        let mut waiting = vec![Message::Lift(message)];
        while let Some(message) = waiting.pop() {
            waiting.extend(run_task(app.update(message)));
        }
    }

    fn shows(app: &App, words: &str) -> bool {
        app.dialog()
            .is_some_and(|dialog| Simulator::new(dialog).find(words).is_ok())
    }

    #[test]
    fn a_table_goes_from_the_page_of_a_book_into_the_text() {
        let table = Route::json(&format!("GET /api/v1/claude/tables/{TABLE}"), &weights());
        let (mut app, _folder) = with_server(vec![access("ready"), sent(), table]);
        reader(&mut app, pdf_view::Message::Lift);
        assert!(app.dialogs.lift.is_none());

        draws_a_frame(&mut app);
        assert!(shows(&app, "Read the table"));
        assert!(!app.is_framing(Reader::Library));
        does(&mut app, lift_dialog::Message::Read(TableReader::Quick));

        assert!(shows(&app, "Row 2, column 2"));
        assert!(shows(&app, "On the page, but not in the table: 200"));
        assert!(shows(&app, "Cost: 0.12 cents"));
        does(&mut app, lift_dialog::Message::Cell(1, 1, "200".to_owned()));
        does(&mut app, lift_dialog::Message::Insert);

        assert!(app.dialogs.lift.is_none());
        assert_eq!(app.workspace, Workspace::Write);
        let text = text(&app);
        assert!(text.contains("[Cover], [200],"), "{text}");
        assert!(
            text.contains("caption: [Paper weights @field-notes[p. 1]],"),
            "{text}"
        );
    }

    #[test]
    fn a_person_without_the_permission_gets_the_reason_before_the_frame() {
        let (mut app, _folder) = with_server(vec![access("not_permitted")]);

        reader(&mut app, pdf_view::Message::Lift);

        assert!(shows(&app, &app.localizer.text("lift-not-permitted")));
        assert!(!app.is_framing(Reader::Library));
        does(&mut app, lift_dialog::Message::Cancel);
        assert!(app.dialogs.lift.is_none());
    }

    #[test]
    fn a_permission_that_came_in_the_meantime_starts_the_frame() {
        let (mut app, _folder) = with_server(vec![access("not_permitted")]);
        reader(&mut app, pdf_view::Message::Lift);
        let state = presswork_api::PermissionState {
            permission: Permission::UseClaude,
            allowed: true,
            until: None,
            requested: false,
        };

        let _ = app.update(Message::Lift(lift_dialog::Message::Asked(Ok(state))));

        assert!(app.dialogs.lift.is_none());
        assert!(app.is_framing(Reader::Library));
    }

    #[test]
    fn a_server_without_this_function_is_too_old() {
        let (mut app, _folder) = with_server(Vec::new());

        reader(&mut app, pdf_view::Message::Lift);

        assert!(shows(&app, &app.localizer.text("lift-old-server")));
    }

    #[test]
    fn without_a_server_the_frame_does_not_start() {
        let (mut app, _folder) = with_server(Vec::new());
        app.live = None;

        let _ = app.start_lift(Reader::Library);

        assert_eq!(app.notice, Some(app.localizer.text("lift-needs-server")));
        assert!(!app.is_framing(Reader::Library));
    }

    #[test]
    fn a_second_click_on_the_tool_stops_the_frame() {
        let (mut app, _folder) = with_server(vec![access("ready")]);
        reader(&mut app, pdf_view::Message::Lift);
        assert!(app.is_framing(Reader::Library));

        reader(&mut app, pdf_view::Message::Lift);

        assert!(!app.is_framing(Reader::Library));
        assert!(app.beside.lifting.is_none());
    }

    #[test]
    fn a_table_stays_in_the_dialog_if_the_open_file_cannot_take_it() {
        let table = Route::json(&format!("GET /api/v1/claude/tables/{TABLE}"), &weights());
        let (mut app, folder) = with_server(vec![access("ready"), sent(), table]);
        std::fs::write(folder.path().join("notes.md"), "Notes").unwrap();
        reader(&mut app, pdf_view::Message::Lift);
        draws_a_frame(&mut app);
        does(&mut app, lift_dialog::Message::Read(TableReader::Quick));
        let notes = crate::file_panel::Message::Open("notes.md".into());
        super::super::send(&mut app, Message::Files(notes));

        does(&mut app, lift_dialog::Message::Insert);

        assert!(shows(&app, &app.localizer.text("design-needs-typst")));
        assert_eq!(text(&app), "Notes");
    }

    #[test]
    fn a_connection_that_stays_away_ends_the_wait() {
        let connection = Connection {
            api: Api::new(&serve(vec![sent()])).unwrap(),
            token: String::new(),
            user_name: String::new(),
        };
        let picture = TablePicture {
            picture: String::new(),
            text: String::new(),
            reader: TableReader::Quick,
            project_id: None,
        };
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap();

        let answer = runtime.block_on(read(connection, Uuid::from_u128(1), picture, PAUSE));

        assert_eq!(answer, Err(Problem::Status(404)));
    }
}
