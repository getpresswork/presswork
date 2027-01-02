//! The packages of the team: a package with the design of the books, and its next version.

use std::path::Path;
use std::sync::Arc;

use iced::keyboard::{Modifiers, key::Named};
use presswork_api::TeamPackage;
use presswork_toolchain::{PackageIndex, TeamPackages};
use uuid::Uuid;

use super::Course;
use super::book::{MAIN, first_lecture, lecture, team_book_with};
use crate::app::{App, Message, send};
use crate::editor_tabs::Message as TabMessage;
use crate::file_panel::Message as FilesMessage;
use crate::film::{PREVIEW_PAGES, Script, Stage, Target, film_folder};
use crate::film_scenes::{EDITOR, FIRST_LECTURE};
use crate::film_stages::{SERVER, TEAM, USER_NAME, copy_folder};
use crate::film_team::at;
use crate::packages_view::Message as PackagesMessage;
use crate::screens::{package, select};
use crate::strip;
use crate::team_packages::Organization;

const NAME: &str = "series";
const RULE: &str = "#show: series.book";
const FIRST: &str = "1.0.0";
const NEXT: &str = "1.1.0";
/// The next version writes the number of each lecture above its title.
const CHANGES: [(&str, &str, &str); 2] = [
    ("typst.toml", FIRST, NEXT),
    ("lib.typ", "numbering: none)", "numbering: \"I\")"),
];

fn package_folder() -> std::path::PathBuf {
    film_folder().join("training/package")
}

fn package_file(name: &str) -> String {
    std::fs::read_to_string(package_folder().join(name)).unwrap()
}

/// The computer has the two versions, so the recorder does not use a server.
fn keep_versions(root: &Path) {
    let team = root.join(SERVER).join(TEAM.to_string());
    for version in [FIRST, NEXT] {
        let folder = team.join("local").join(NAME).join(version);
        copy_folder(&package_folder(), &folder, Path::new(""), &mut Vec::new());
    }
    let next = team.join("local").join(NAME).join(NEXT);
    for (file, old, new) in CHANGES {
        let text = package_file(file);
        assert!(text.contains(old), "{file} has no {old}");
        std::fs::write(next.join(file), text.replacen(old, new, 1)).unwrap();
    }
}

fn versions(numbers: &[(u128, &str, &str)]) -> Message {
    let packages = numbers.iter().map(|(id, version, time)| TeamPackage {
        id: Uuid::from_u128(*id),
        organization_id: TEAM,
        name: NAME.to_owned(),
        version: (*version).to_owned(),
        description: Some("The design of the books in our series.".to_owned()),
        authors: vec![USER_NAME.to_owned()],
        license: Some("MIT".to_owned()),
        repository: None,
        compiler: None,
        size: 1_200,
        sha256: String::new(),
        published_by_name: Some(USER_NAME.to_owned()),
        published_at: at(time),
        is_archived: false,
    });
    let loaded = PackagesMessage::TeamLoaded(TEAM, Ok(packages.collect()));
    Message::Packages(loaded)
}

const OLD: (u128, &str, &str) = (1, FIRST, "2025-08-20T10:00:00Z");
const NEW: (u128, &str, &str) = (2, NEXT, "2025-09-08T08:20:00Z");

pub(super) fn stage() -> Stage {
    let text = lecture("I purpose, in return", "so good.");
    let main = "\n#include \"chapters/1-the-flame.typ\"\n".to_owned();
    let mut stage = team_book_with(&first_lecture(&text), &[(MAIN, main)], &[]);
    let root = stage
        .folder
        .as_ref()
        .unwrap()
        .path()
        .join(TeamPackages::FOLDER);
    keep_versions(&root);
    stage.app.keep_team_packages_in(root);
    for message in [
        Message::Files(FilesMessage::Open(MAIN.into())),
        Message::Tabs(TabMessage::Close(FIRST_LECTURE.into())),
    ] {
        send(&mut stage.app, message);
    }
    select(&mut stage.app, 0, 0);
    // The names of the public packages are invented.
    let index = PackageIndex::new(vec![
        package(
            "sketch",
            "0.3.4",
            "Draw figures with lines, circles, and arcs.",
        ),
        package("tables", "0.0.9", "Tables with more control."),
    ]);
    let index = PackagesMessage::Loaded(Ok(Arc::new(index)));
    send(&mut stage.app, Message::Packages(index));
    stage
}

fn list(app: &mut App) {
    app.show_teams(vec![Organization {
        id: TEAM,
        name: crate::film_stages::TEAM_NAME.to_owned(),
        manages: false,
    }]);
    send(app, versions(&[OLD]));
}

fn load_readme(app: &mut App) {
    let text = package_file("README.md");
    let loaded = PackagesMessage::TeamReadme(Uuid::from_u128(OLD.0), Ok(Some(text)));
    send(app, Message::Packages(loaded));
}

fn publish(app: &mut App) {
    send(app, versions(&[NEW, OLD]));
}

pub(super) fn course(course: Course, _: &Path) -> Course {
    let insert = course.words("packages-insert");
    // The rule is below this button, in the description.
    let rule = Target::Near {
        words: course.name("packages-insert"),
        x: 70.0,
        y: 132.0,
    };
    let edge = || Target::Window { x: 1.0, y: 0.5 };
    course
        .says("This book is still without a design. Your team has a package with one.")
        .near_text_and_pages()
        .points_at(Target::Id(PREVIEW_PAGES))
        .says("Click **{pane-packages}** at the right edge of the window.")
        .far()
        .clicks_tool(strip::PACKAGES)
        .with(|script| script.works(list))
        .says(&format!("Click the package **{NAME}** of your team."))
        .near([Target::Id(EDITOR), edge()])
        .clicks(Target::Words(NAME.to_owned()))
        .with(|script| script.works(load_readme))
        .says("The description of the package shows how to use it.")
        .points_at(rule)
        .waits(600)
        .says("Click **{packages-insert}**. The line goes into your text.")
        .clicks(insert)
        .says("Write the rule from the description. [Esc] closes the list of names.")
        .with(Script::holds_pages)
        .writes(RULE)
        .pushes(Named::Escape.into(), Modifiers::empty())
        .with(Script::shows_pages)
        .says("Click **{pane-preview}** to see the new design.")
        .far()
        .clicks_tool(strip::PREVIEW)
        .near_text_and_pages()
        .points_at(Target::Id(PREVIEW_PAGES))
        .waits(1000)
        .says("Later, your team publishes a new version. A notice shows it.")
        .far()
        .reads()
        .with(|script| script.works(publish))
        .waits(700)
        .says("Click **{draft-use-version}**.")
        .clicks_on("draft-use-version")
        .says("The number in your text changes, and the pages change.")
        .near_text_and_pages()
        .points_at(Target::InText(NEXT.to_owned()))
        .sees_on_the_pages("LECTURE I")
}
