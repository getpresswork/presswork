use std::fs;

use iced::mouse::{self, Button};
use iced::{Event, Point, Rectangle};
use iced_test::simulator;
use presswork_log::LogStore;
use presswork_ui::size;

use super::{App, EDITOR, Message, send};
use crate::workspace::Workspace;

fn opened() -> (App, tempfile::TempDir) {
    let folder = tempfile::tempdir().unwrap();
    let manifest = "[project]\nname = \"Field Notes\"\n";
    fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
    fs::write(folder.path().join("main.typ"), "= Book\n").unwrap();
    let mut app = App::with_toolchains(LogStore::with_capacity(10), None);
    let picked = Some(folder.path().to_path_buf());
    send(&mut app, Message::FolderPicked(picked));
    (app, folder)
}

fn bounds(app: &App, id: &'static str) -> Rectangle {
    simulator(app.view())
        .find(iced::widget::Id::from(id))
        .unwrap()
        .bounds()
}

fn drag(app: &mut App, from: Point, to: Point) {
    let messages: Vec<Message> = {
        let mut window = simulator(app.view());
        window.point_at(from);
        let _ = window.simulate([Event::Mouse(mouse::Event::ButtonPressed(Button::Left))]);
        window.point_at(to);
        let _ = window.simulate([
            Event::Mouse(mouse::Event::CursorMoved { position: to }),
            Event::Mouse(mouse::Event::ButtonReleased(Button::Left)),
        ]);
        window.into_messages().collect()
    };
    for message in messages {
        send(app, message);
    }
}

#[test]
fn a_drag_of_the_edge_makes_the_side_panels_wider() {
    let (mut app, _folder) = opened();
    let before = bounds(&app, EDITOR);
    let edge = Point::new(size::STRIP + size::PANEL + 3.0, before.center_y());

    drag(&mut app, edge, Point::new(edge.x + 50.0, edge.y));

    let after = bounds(&app, EDITOR);
    assert!(
        (after.x - before.x - 50.0).abs() < 1.5,
        "{before:?} {after:?}"
    );
}

#[test]
fn a_drag_of_the_edge_gives_the_editor_the_room_of_the_preview() {
    let (mut app, _folder) = opened();
    let before = bounds(&app, EDITOR);
    let edge = Point::new(before.x + before.width + 3.0, before.center_y());

    drag(&mut app, edge, Point::new(edge.x - 40.0, edge.y));

    let after = bounds(&app, EDITOR);
    assert!(
        (before.width - after.width - 40.0).abs() < 1.5,
        "{before:?} {after:?}"
    );
}

#[test]
fn the_panes_of_the_typeset_workspace_keep_their_own_width() {
    let (mut app, _folder) = opened();
    let editor = bounds(&app, EDITOR);
    send(&mut app, Message::SelectWorkspace(Workspace::Typeset));
    let edge = Point::new(size::STRIP + 343.0, 400.0);

    drag(&mut app, edge, Point::new(edge.x + 40.0, 400.0));

    let problems = app.beside.panes.problems();
    assert!((problems - 380.0).abs() < 1.5, "{problems}");
    send(&mut app, Message::SelectWorkspace(Workspace::Write));
    assert_eq!(bounds(&app, EDITOR), editor);
}
