//! The time of each action in a book of 300 pages, from the event to the new picture.
//!
//! The CI job Performance runs this test in a release build. It does not count the time in
//! which the graphics card draws.

use std::fmt::Write as _;
use std::fs;
use std::ops::Range;
use std::time::Duration;

use iced::Point;
use iced::advanced::widget::operation::focusable::focus;
use iced::keyboard::Modifiers;
use iced::keyboard::key::Named;
use iced::mouse::{self, ScrollDelta};
use iced::widget::text_editor;
use iced_test::simulator;
use presswork_api::ItemState;
use presswork_api::live::{Peer, Presence, Selection, ServerMessage};
use presswork_editor::Action::{Paste, Redo, Undo};
use presswork_editor::CompletionEvent;
use presswork_sync::TextDocument;
use presswork_text::{ChangeSet, Edit};

use super::tests::{
    SERVER_DOCUMENT, app, move_to, open, open_server_document, server_with, signed_in_at,
    subscribed, ticket_with,
};
use super::*;
use crate::archive::Message as ArchiveMessage;
use crate::books::Message as BooksMessage;
use crate::corrections_panel;
use crate::isbn_panel::{self, Message as IsbnMessage};
use crate::menu_bar;
use crate::pace::{self, ANSWER, FRAME};
use crate::scan_text::Message as ScanMessage;
use crate::search_everywhere;
use crate::testing::{Hands, key_press};
use crate::ticket_panel::{self, Message as TicketMessage};
use crate::wiki::Message as WikiMessage;

const CHAPTERS: usize = 30;
const PARAGRAPHS: usize = 30;
const WORDS: usize = 95;
const TIMES: usize = 40;
const CORRECTIONS: usize = 300;
const HEAD: &str = "#set page(\"a5\", numbering: \"1\")\n\
                    #set par(justify: true, first-line-indent: 1em)\n\
                    #set text(lang: \"en\")\n\
                    #set heading(numbering: \"1.1\")\n\
                    #show heading.where(level: 1): it => { pagebreak(weak: true); it }\n\
                    #outline()\n";
const SYLLABLES: [&str; 16] = [
    "pa", "per", "ink", "ma", "ter", "fo", "lio", "ble", "ra", "ton", "se", "ver", "li", "na",
    "dor", "mi",
];

fn word(seed: &mut u64) -> String {
    let mut next = || {
        *seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        usize::try_from(*seed >> 33).unwrap()
    };
    let count = 1 + next() % 4;
    (0..count).map(|_| SYLLABLES[next() % 16]).collect()
}

/// 40 lines with divided words, a different text for each number.
fn page_lines(number: usize) -> String {
    let lines = (0..40).map(|line| {
        format!("the ink number {number} of line {line} is dark and it dries in the pa-\nper,")
    });
    lines.collect::<Vec<_>>().join(" and then ") + " as usual.\n\n"
}

fn chapter(number: usize, seed: &mut u64) -> String {
    let mut text = format!("= Chapter {number}\n\n");
    for paragraph in 1..=PARAGRAPHS {
        if paragraph % 15 == 0 {
            let _ = write!(text, "== Section {paragraph}\n\n");
        }
        let words: Vec<String> = (0..WORDS).map(|_| word(seed)).collect();
        text.push_str(&words.join(" "));
        if paragraph % 10 == 0 {
            let _ = write!(text, "#footnote[{}]", word(seed));
        }
        text.push_str(".\n\n");
    }
    text
}

fn book() -> tempfile::TempDir {
    let folder = tempfile::tempdir().unwrap();
    let mut seed = 1455;
    let mut main = HEAD.to_owned();
    for number in 1..=CHAPTERS {
        let name = format!("chapter-{number:02}.typ");
        std::fs::write(folder.path().join(&name), chapter(number, &mut seed)).unwrap();
        let _ = writeln!(main, "#include \"{name}\"");
    }
    std::fs::write(folder.path().join("main.typ"), main).unwrap();
    std::fs::write(
        folder.path().join("presswork.toml"),
        "[project]\nname = \"The Book\"\n",
    )
    .unwrap();
    std::fs::write(folder.path().join("next-edition.toml"), corrections()).unwrap();
    presswork_python::write_cover(folder.path()).unwrap();
    folder
}

fn corrections() -> String {
    let mut list = String::new();
    for number in 0..CORRECTIONS {
        let page = number * 7 % 900 + 1;
        let _ = writeln!(
            list,
            "[[correction]]\nid = \"{number}\"\npage = \"{page}\"\nwords = \"the the\"\n\
             text = \"Delete one.\"\nfor = \"reprint\"\nby = \"Ann Lee\"\nadded = 2026-11-20\n"
        );
    }
    list
}

struct Bench {
    hands: Hands,
    slow: Vec<String>,
}

impl Bench {
    /// Does an action many times. Nine of ten must be within the limit.
    fn act(&mut self, name: &str, limit: Duration, mut act: impl FnMut(&mut Hands, usize)) {
        let mut times: Vec<Duration> = (0..TIMES)
            .map(|index| {
                self.hands.take_time();
                act(&mut self.hands, index);
                self.hands.take_time()
            })
            .collect();
        times.sort();
        let (time, median) = (times[times.len() * 9 / 10], times[times.len() / 2]);
        eprintln!("{name}: {time:?}, median {median:?} (limit {limit:?})");
        if time > limit {
            self.slow.push(format!("{name} took {time:?}"));
        }
    }
}

impl Bench {
    /// The part for the cover script in the Publish workspace.
    fn acts_on_the_cover(&mut self, root: &std::path::Path) {
        use presswork_python::{Change, State};

        use crate::cover_panel::Message as CoverMessage;

        self.act("ask before a build of the cover", ANSWER, |hands, index| {
            let message = if index % 2 == 0 {
                CoverMessage::Build
            } else {
                CoverMessage::Trust(false)
            };
            hands.does(Message::PythonCover(message));
        });
        self.act("show the state of the cover", FRAME, |hands, index| {
            let pages = Change::Pages {
                recorded: 300,
                now: 300 + index,
            };
            let state = State::Changed(vec![pages]);
            let stood = CoverMessage::Stood(root.to_path_buf(), Ok(state));
            hands.does(Message::PythonCover(stood));
        });
        // The book has no ISBN, so the export reads the pages and writes no file.
        self.act("export the data for shops", ANSWER, |hands, _| {
            hands.does(Message::Shops(crate::shop_panel::Message::Export));
        });
        self.act("copy a problem of an export", ANSWER, |hands, index| {
            let copy = crate::publish_view::Message::Copy(format!("Page {index}"));
            hands.does(Message::Publish(copy));
        });
        // The book is on this computer, so no request goes to a server.
        self.act("take a number for the book", ANSWER, |hands, _| {
            let take = crate::book_details::Message::Take(presswork_api::IsbnForm::Print);
            hands.does(Message::Details(take));
        });
        self.act("show the numbers of the server", FRAME, |hands, index| {
            let free = u32::try_from(index).unwrap_or_default();
            let numbers = presswork_api::ProjectIsbns {
                free,
                isbns: Vec::new(),
            };
            let project = uuid::Uuid::from_u128(u128::from(free));
            hands.does(Message::BookNumbers(project, Ok(numbers)));
        });
    }
}

impl Bench {
    /// The menu bar of macOS asks for the state of all its commands after each action.
    fn compares_the_menu_bar(&mut self) {
        let limit = FRAME / 16;
        let started = Instant::now();
        for _ in 0..TIMES {
            let server = self.hands.app.server_items();
            let offered = menu_bar::items(&server)
                .into_iter()
                .filter(|item| self.hands.app.offers(*item));
            assert!(offered.count() > 20);
        }
        let time = started.elapsed() / u32::try_from(TIMES).unwrap();
        eprintln!("compare the menu bar: {time:?} (limit {limit:?})");
        if time > limit {
            self.slow
                .push(format!("compare the menu bar took {time:?}"));
        }
    }

    fn opens_and_closes(&mut self) {
        for button in [
            Message::ToggleMenu,
            Message::ToggleBrightness,
            Message::Logs(log_panel::Message::Toggle),
            Message::ProjectSearch(project_search::Message::Toggle),
            Message::Notifications(notifications::Message::Toggle),
            Message::Corrections(corrections_panel::Message::Toggle),
        ] {
            let name = format!("open and close: {}", pace::name(&button));
            self.act(&name, ANSWER, |hands, _| hands.does(button.clone()));
        }
        for dialog in [
            Message::DoubleShift,
            Message::MenuItem(menu::Item::Settings),
            Message::MenuItem(menu::Item::Find),
        ] {
            let name = format!("open and close: {}", pace::name(&dialog));
            self.act(&name, ANSWER, |hands, index| {
                hands.does(if index % 2 == 0 {
                    dialog.clone()
                } else {
                    Message::Escape
                });
            });
        }
        for pane in Pane::ALL {
            self.act(&format!("show the pane {pane:?}"), ANSWER, |hands, _| {
                hands.does(Message::Pane(pane));
            });
        }
        for workspace in [
            Workspace::Home,
            Workspace::Plan,
            Workspace::Research,
            Workspace::Typeset,
            Workspace::Publish,
        ] {
            let name = format!("go to {workspace:?} and back");
            self.act(&name, ANSWER, |hands, index| {
                hands.does(Message::SelectWorkspace(if index % 2 == 0 {
                    workspace
                } else {
                    Workspace::Write
                }));
            });
        }
    }
}

fn press() -> iced::Event {
    iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left))
}

fn release() -> iced::Event {
    iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left))
}

fn wheel(lines: f32) -> iced::Event {
    iced::Event::Mouse(mouse::Event::WheelScrolled {
        delta: ScrollDelta::Lines { x: 0.0, y: lines },
    })
}

fn pixels(number: usize) -> f32 {
    u16::try_from(number).map_or(0.0, f32::from)
}

const OVER_TEXT: Point = Point::new(520.0, 400.0);
const OVER_PAGES: Point = Point::new(1050.0, 400.0);

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn each_action_in_a_book_of_three_hundred_pages_is_fast() {
    let folder = book();
    let mut app = app();
    open(&mut app, &folder);
    let chapter = |number: usize| {
        folder
            .path()
            .join(format!("chapter-{:02}.typ", 1 + number % 30))
    };
    send(&mut app, Message::ShowSource(chapter(14)));
    app.compile_now();
    let pages = app.preview.page_count();
    assert!((280..330).contains(&pages), "the book has {pages} pages");
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();
    let middle = bench.hands.app.editor.document().buffer().len() / 2;

    bench.act("move the cursor", FRAME, |hands, index| {
        hands.does(move_to(middle + index * 70));
    });
    bench.act("type a letter", FRAME, |hands, _| {
        hands.frame(simulator::typewrite("a").collect());
    });
    bench.act("delete a letter", FRAME, |hands, _| {
        hands.frame(vec![key_press(Named::Backspace)]);
    });
    bench.act("undo", FRAME, |hands, _| hands.does(Message::Editor(Undo)));
    bench.act("redo", FRAME, |hands, _| hands.does(Message::Editor(Redo)));
    bench.act("paste a page of a PDF file", FRAME, |hands, index| {
        hands.does(Message::Editor(Paste(page_lines(index))));
    });
    bench.act("join the lines of a page", FRAME, |hands, index| {
        hands.does(Message::Editor(Paste(page_lines(TIMES + index))));
        assert!(hands.app.page_lines_offer().is_some());
        hands.take_time();
        hands.does(Message::Complete(CompletionEvent::Correct));
        assert!(hands.app.page_lines_offer().is_none());
    });
    bench.hands.moves_to(OVER_TEXT);
    bench.act("move the pointer over the text", FRAME, |hands, index| {
        hands.moves_to(OVER_TEXT + iced::Vector::new(0.0, pixels(index)));
    });
    bench.act("scroll the text", FRAME, |hands, index| {
        hands.frame(vec![wheel(if index % 20 < 10 { -3.0 } else { 3.0 })]);
    });
    bench.hands.moves_to(OVER_PAGES);
    bench.act("scroll the pages", FRAME, |hands, index| {
        hands.frame(vec![wheel(if index % 20 < 10 { -3.0 } else { 3.0 })]);
    });
    bench.act("change the size of the pages", FRAME, |hands, index| {
        let keys = |keys| iced::Event::Keyboard(keyboard::Event::ModifiersChanged(keys));
        hands.frame(vec![
            keys(Modifiers::COMMAND),
            wheel(if index % 20 < 10 { -0.5 } else { 0.5 }),
            keys(Modifiers::empty()),
        ]);
    });
    let divider = (560..1000)
        .map(|x| Point::new(pixels(x), 400.0))
        .find(|place| {
            bench.hands.moves_to(*place);
            bench.hands.pointer() == mouse::Interaction::ResizingColumn
        })
        .unwrap();
    bench.hands.frame(vec![press()]);
    bench.act("drag the edge between two panes", FRAME, |hands, index| {
        hands.moves_to(divider - iced::Vector::new(pixels(index) * 4.0, 0.0));
    });
    bench.hands.frame(vec![release()]);
    bench.act("change the size of the window", FRAME, |hands, index| {
        hands.resizes_to(iced::Size::new(1280.0 - pixels(index) * 4.0, 800.0));
    });
    bench.act("maximize the window", ANSWER, |hands, index| {
        hands.resizes_to(if index % 2 == 0 {
            iced::Size::new(1920.0, 1080.0)
        } else {
            iced::Size::new(1280.0, 800.0)
        });
    });
    bench.act("show another file", ANSWER, |hands, index| {
        hands.does(Message::ShowSource(chapter(index)));
    });
    bench.opens_and_closes();
    bench
        .hands
        .does(Message::Corrections(corrections_panel::Message::Toggle));
    bench.act("mark a correction", ANSWER, |hands, index| {
        let mark = corrections_panel::Message::Done("7".to_owned(), index % 2 == 0);
        hands.does(Message::Corrections(mark));
    });
    bench.acts_on_the_cover(folder.path());
    bench.compares_the_menu_bar();

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

const SCANNED_PAGES: usize = 300;

/// A page of a scan: 44 lines, and some words have a wrong letter.
fn scanned_page(seed: &mut u64, words: &mut HashSet<String>) -> String {
    let lines: Vec<String> = (0..44)
        .map(|line| {
            let of_line = (0..9).map(|place| {
                let word = word(seed);
                words.insert(word.clone());
                if (line + place) % 40 == 7 {
                    format!("{word}rn")
                } else {
                    word
                }
            });
            of_line.collect::<Vec<_>>().join(" ")
        })
        .collect();
    let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
    presswork_ocr::testing::lines(&lines).replacen("Td\n", "Td 3 Tr\n", 1)
}

fn scan_fixes(count: usize) -> String {
    let mut text = String::new();
    for number in 0..count {
        let page = 200 + number % 90;
        let start = 10 * (1 + number / 90);
        let _ = write!(
            text,
            "[[fix]]\nfile = \"scan.pdf\"\npage = {page}\nstart = {start}\nwas = \"a\"\n\
             words = \"b\"\n\n"
        );
    }
    text
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn the_recognized_text_of_a_long_scan_is_fast() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    fs::write(root.join("presswork.toml"), "[project]\nname = \"Scan\"\n").unwrap();
    fs::write(root.join("main.typ"), "Text.").unwrap();
    fs::write(root.join("scan-fixes.toml"), scan_fixes(600)).unwrap();
    let mut seed = 11;
    let mut words = HashSet::new();
    let pages: Vec<String> = (0..SCANNED_PAGES)
        .map(|_| scanned_page(&mut seed, &mut words))
        .collect();
    fs::write(root.join("scan.pdf"), presswork_ocr::testing::pdf(&pages)).unwrap();
    let mut list = format!("{}\n", words.len());
    for word in &words {
        let _ = writeln!(list, "{word}");
    }
    let mut dictionaries = presswork_language::Dictionaries::default();
    let dictionary = presswork_language::Dictionary::new(b"SET UTF-8\n", list.as_bytes());
    dictionaries.insert("en", dictionary.unwrap());
    let mut app = app();
    send(&mut app, Message::FolderPicked(Some(root.to_path_buf())));
    let loaded = proofreading::Message::Loaded(Arc::new(dictionaries));
    send(&mut app, Message::Proofreading(loaded));
    let scan = |message| Message::Source(pdf_view::Message::Scan(message));
    let mut waiting = vec![Message::Files(crate::file_panel::Message::Open(
        PathBuf::from("scan.pdf"),
    ))];
    while let Some(message) = waiting.pop() {
        waiting.extend(crate::testing::run_task(app.update(message)));
    }
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();

    bench.act("show and hide the recognized text", FRAME, |hands, _| {
        hands.does(scan(ScanMessage::Toggle));
    });
    bench.hands.tell(scan(ScanMessage::Toggle));
    bench.hands.redraw();
    let source = |hands: &Hands| hands.app.beside.source.as_ref().unwrap().doubtful_words();
    assert!(source(&bench.hands) > 5);
    bench.act("go to the next doubtful word", FRAME, |hands, _| {
        hands.does(scan(ScanMessage::Next));
    });
    bench.act("write the correct words", FRAME, |hands, index| {
        hands.does(scan(ScanMessage::Input(format!("paper{index}"))));
    });
    bench.act("correct a doubtful word", ANSWER, |hands, _| {
        hands.does(scan(ScanMessage::Change));
    });
    bench.act(
        "read a change of the corrections",
        ANSWER,
        |hands, index| {
            let file = hands
                .app
                .project
                .as_ref()
                .unwrap()
                .root()
                .join("scan-fixes.toml");
            fs::write(file, scan_fixes(600 + index)).unwrap();
            hands.app.beside.scan_fixes = None;
            hands.take_time();
            hands.does(scan(ScanMessage::Input(String::new())));
        },
    );

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn the_archive_of_a_large_press_is_fast() {
    let press = crate::server_dialog::Organization {
        id: uuid::Uuid::from_u128(1),
        name: "Field Press".to_owned(),
    };
    let removal = presswork_api::Removal {
        state: ItemState::Archived,
        at: jiff::Timestamp::UNIX_EPOCH,
        by_name: Some("Ann".to_owned()),
        until: None,
    };
    let items = presswork_api::RemovedItems {
        projects: (0..500)
            .map(|number| presswork_api::RemovedProject {
                id: uuid::Uuid::from_u128(100 + number),
                name: format!("Book {number}"),
                removal: removal.clone(),
                is_draft: false,
            })
            .collect(),
        ..presswork_api::RemovedItems::default()
    };
    let archive = Message::Archive;
    let loaded = archive(ArchiveMessage::Loaded(press.id, Ok(items)));
    let mut app = app();
    signed_in_at(&mut app, "https://press.example.com");
    send(&mut app, Message::SelectWorkspace(Workspace::Home));
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();

    bench.act("open and close the archive", ANSWER, |hands, index| {
        hands.does(if index % 2 == 0 {
            archive(ArchiveMessage::Open(press.clone()))
        } else {
            Message::Escape
        });
    });
    bench
        .hands
        .does(archive(ArchiveMessage::Open(press.clone())));
    bench.act("show 500 archived books", ANSWER, |hands, _| {
        hands.does(loaded.clone());
    });
    bench.hands.moves_to(Point::new(640.0, 400.0));
    bench.act("scroll the archive", FRAME, |hands, index| {
        hands.frame(vec![wheel(if index % 20 < 10 { -3.0 } else { 3.0 })]);
    });

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn a_letter_in_a_long_scratchpad_is_fast() {
    let data = tempfile::tempdir().unwrap();
    let file = data.path().join("scratchpad.typ");
    fs::write(
        &file,
        "A line of plain words for the scratchpad.\n".repeat(16_000),
    )
    .unwrap();
    let mut app = app();
    app.scratchpad = Scratchpad::new(Some(file.clone()));
    send(&mut app, Message::OpenScratchpad);
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();
    let middle = bench.hands.app.editor.document().buffer().len() / 2;
    bench.hands.does(move_to(middle));

    bench.act("type a letter in a long scratchpad", FRAME, |hands, _| {
        hands.frame(simulator::typewrite("a").collect());
    });

    bench.hands.app.scratchpad.settle();
    let kept = fs::read_to_string(&file).unwrap();
    assert!(
        kept.contains(&"a".repeat(TIMES)),
        "the file has all typed letters"
    );
    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn a_new_name_for_a_project_of_a_large_press_is_fast() {
    use crate::server_dialog::{Listed, Message as ServerMessage, Shelf};

    let press = uuid::Uuid::from_u128(1);
    let book = |number: u128| Shelf {
        organization: "Field Press".to_owned(),
        project: presswork_api::Project {
            id: uuid::Uuid::from_u128(100 + number),
            organization_id: press,
            name: format!("Book {number}"),
            draft: None,
        },
        documents: Vec::new(),
    };
    let listed = Listed {
        memberships: vec![presswork_api::Membership {
            organization_id: press,
            name: "Field Press".to_owned(),
            role: presswork_api::Role::Administrator,
            role_name: None,
            permissions: None,
        }],
        shelves: (0..300).map(book).collect(),
        me: None,
    };
    let mut app = app();
    signed_in_at(&mut app, "https://press.example.com");
    send(&mut app, Message::Server(ServerMessage::Loaded(Ok(listed))));
    send(&mut app, Message::SelectWorkspace(Workspace::Home));
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();
    let first = uuid::Uuid::from_u128(100);

    bench.act("ask for a new name and leave", ANSWER, |hands, index| {
        hands.does(if index % 2 == 0 {
            Message::Server(ServerMessage::Rename(first))
        } else {
            Message::Escape
        });
    });
    bench
        .hands
        .does(Message::Server(ServerMessage::Rename(first)));
    bench.act("type the new name", FRAME, |hands, index| {
        let name = format!("Book {index}");
        hands.does(Message::Server(ServerMessage::NewName(name)));
    });

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn the_board_of_a_large_press_is_fast() {
    let today = jiff::civil::date(2026, 11, 23);
    let book = |number: usize| {
        let id = uuid::Uuid::from_u128(100 + u128::try_from(number).unwrap());
        let project = presswork_api::Project {
            id,
            organization_id: uuid::Uuid::from_u128(1),
            name: format!("Book {number}"),
            draft: None,
        };
        let stage = presswork_api::ProjectStage {
            project_id: id,
            stage: presswork_api::Stage::ALL[number % 6],
            due_date: Some(today),
            updated_at: jiff::Timestamp::UNIX_EPOCH,
        };
        (project, stage)
    };
    let mut app = app();
    signed_in_at(&mut app, "https://press.example.com");
    send(&mut app, Message::SelectWorkspace(Workspace::Plan));
    send(&mut app, Message::ShowPlan(PlanList::Books));
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();

    let loaded = (0..300).map(book).unzip();
    let loaded = BooksMessage::Loaded(uuid::Uuid::from_u128(1), today, Ok(loaded));
    bench.act("show 300 books on the board", ANSWER, |hands, _| {
        hands.does(Message::Books(loaded.clone()));
    });
    let first = uuid::Uuid::from_u128(100);
    bench.act(
        "open and close the details of a book",
        ANSWER,
        |hands, _| {
            hands.does(Message::Books(BooksMessage::Edit(first)));
        },
    );
    let card = (150..400)
        .map(|y| Point::new(100.0, pixels(y)))
        .find(|place| {
            bench.hands.moves_to(*place);
            bench.hands.pointer() == mouse::Interaction::Grab
        })
        .unwrap();
    bench.hands.frame(vec![press()]);
    bench.act("drag a book over the board", FRAME, |hands, index| {
        hands.moves_to(card + iced::Vector::new(pixels(index) * 20.0, 10.0));
    });
    assert_eq!(bench.hands.pointer(), mouse::Interaction::Grabbing);
    bench.hands.frame(vec![release()]);

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

fn page_id(number: usize) -> uuid::Uuid {
    uuid::Uuid::from_u128(1_000 + u128::try_from(number).unwrap())
}

/// The list of the pages `Page 0` to `Page 599`.
fn wiki_pages() -> WikiMessage {
    let page = |number: usize| presswork_api::WikiPage {
        id: page_id(number),
        parent: (number % 20 != 0).then(|| page_id(number - number % 20)),
        title: format!("Page {number}"),
        number: i64::try_from(number).unwrap() + 1,
        created_by: None,
        changed_at: jiff::Timestamp::UNIX_EPOCH,
        changed_by_name: Some("Ann Lee".to_owned()),
    };
    let pages = (0..600).map(page).collect();
    WikiMessage::Loaded(super::wiki::tests::PRESS, Ok(pages))
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn the_links_to_the_pages_of_a_large_wiki_are_fast() {
    let mut app = super::wiki::tests::app(true);
    send(&mut app, Message::ShowPlan(PlanList::Wiki));
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.does(Message::Wiki(wiki_pages()));
    bench
        .hands
        .does(Message::Wiki(WikiMessage::Open(page_id(1))));
    let text = "See #40 and #80. ".repeat(900);
    bench
        .hands
        .tell(Message::Live(subscribed_to(page_id(1), &text)));
    let mention = |number| presswork_api::Mention {
        place: presswork_api::MentionPlace::Task {
            number,
            title: "Order the paper".to_owned(),
            project_name: "Field Notes".to_owned(),
        },
        excerpt: "See #2 first.".to_owned(),
        author_name: None,
        at: jiff::Timestamp::UNIX_EPOCH,
    };
    let mentions = WikiMessage::Mentions(page_id(1), Ok((700..800).map(mention).collect()));
    bench.act("show 100 places that mention a page", ANSWER, |hands, _| {
        hands.does(Message::Wiki(mentions.clone()));
    });
    bench.act("follow a link to a page", ANSWER, |hands, index| {
        let number = i64::try_from(index).unwrap() + 40;
        let reference = presswork_api::Reference {
            number,
            target: presswork_api::ReferenceTarget::Page {
                page: page_id(index + 39),
                title: format!("Page {}", index + 39),
            },
            backlinks: Vec::new(),
            mentions: Vec::new(),
        };
        let press = super::wiki::tests::PRESS;
        hands.does(Message::LinkFound(press, number, Ok(Some(reference))));
    });
    bench
        .hands
        .does(Message::Wiki(WikiMessage::Edit(page_id(1))));
    bench.act("name a page in the editor", FRAME, |hands, _| {
        for letter in ["\n", "#", "P", "a"] {
            hands.types(letter);
            hands.redraw();
        }
    });
    bench.hands.press_letter("k", Modifiers::COMMAND);
    bench.act("search for a page", FRAME, |hands, index| {
        let words = search_everywhere::Message::Query(format!("page {index}"));
        hands.does(Message::Search(words));
        hands.redraw();
    });

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn the_wiki_of_a_large_press_is_fast() {
    let id = page_id;
    let wiki = Message::Wiki;
    let loaded = wiki_pages();
    // Without a connection, each change also goes to the disk.
    let folder = tempfile::tempdir().unwrap();
    let mut app = super::wiki::tests::app_in(Some(folder.path()), true);
    send(&mut app, Message::ShowPlan(PlanList::Wiki));
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.redraw();

    bench.act("show a wiki of 600 pages", ANSWER, |hands, _| {
        hands.does(wiki(loaded.clone()));
    });
    bench.act("open a page of the wiki", ANSWER, |hands, index| {
        hands.does(wiki(WikiMessage::Open(id(20 * (index % 30)))));
    });
    bench.hands.does(wiki(WikiMessage::Open(id(1))));
    bench.hands.tell(Message::Live(subscribed_to(
        id(1),
        &"A rule for the press. ".repeat(900),
    )));
    bench.act(
        "start and close the editor of a page",
        ANSWER,
        |hands, _| {
            hands.press(Named::F4, Modifiers::empty());
            hands.redraw();
        },
    );
    bench.hands.does(wiki(WikiMessage::Edit(id(1))));
    let words = presswork_editor::Action::Insert("A long time offline. ".repeat(900));
    bench.hands.does(wiki(WikiMessage::Editor(words)));
    bench.act("write in a page of the wiki", FRAME, |hands, _| {
        hands.types("a");
        hands.redraw();
    });
    assert!(
        bench
            .hands
            .app
            .live
            .as_ref()
            .unwrap()
            .text(id(1))
            .unwrap()
            .0
            .contains("aaaa")
    );
    bench.hands.moves_to(Point::new(120.0, 300.0));
    bench.hands.frame(vec![press()]);
    bench.act("drag a page over the tree", FRAME, |hands, index| {
        hands.moves_to(Point::new(120.0, 310.0 + pixels(index) * 8.0));
    });
    bench.hands.frame(vec![release()]);

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

fn subscribed_to(document: uuid::Uuid, text: &str) -> live_session::Event {
    let mut server = TextDocument::new();
    let change = ChangeSet::new(0, [Edit::insert(Position::new(0), text)]).unwrap();
    server.apply(&change, None).unwrap();
    live_session::Event::Received(ServerMessage::Subscribed {
        document,
        version: server.version(),
        data: server
            .updates_since(&TextDocument::new().version())
            .unwrap(),
    })
}

/// A person at another computer.
struct Other {
    document: TextDocument,
    connection: u64,
    place: usize,
}

impl Other {
    fn types(&mut self, letter: &str) -> Vec<u8> {
        let place = Position::new(self.place);
        let changes = ChangeSet::new(self.document.text().len(), [Edit::insert(place, letter)]);
        self.place += letter.len();
        self.document.apply(&changes.unwrap(), None).unwrap()
    }

    fn receives(&mut self, updates: &[Vec<u8>]) {
        let cursor = self.document.cursor(Position::new(self.place)).unwrap();
        for update in updates {
            self.document.merge(update).unwrap();
        }
        self.place = self.document.position(&cursor).unwrap().offset();
    }

    fn messages(&self, data: Vec<u8>) -> Vec<Message> {
        let cursor = self.document.cursor(Position::new(self.place)).unwrap();
        let messages = [
            ServerMessage::Updates {
                document: SERVER_DOCUMENT,
                data,
            },
            ServerMessage::Presence {
                document: SERVER_DOCUMENT,
                peer: Peer {
                    connection: self.connection,
                    user: uuid::Uuid::from_u128(u128::from(self.connection)),
                    name: format!("Reader {}", self.connection),
                },
                presence: Box::new(Presence {
                    selections: vec![Selection {
                        anchor: cursor.clone(),
                        head: cursor.clone(),
                    }],
                    view: Some(cursor),
                    following: None,
                }),
            },
        ];
        messages
            .map(|message| Message::Live(live_session::Event::Received(message)))
            .into()
    }
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn each_action_with_twenty_persons_in_one_file_is_fast() {
    let mut seed = 1751;
    let text: String = (1..=10).map(|number| chapter(number, &mut seed)).collect();
    let mut app = app();
    let _receiver = open_server_document(&mut app);
    let server = server_with(&text);
    subscribed(&mut app, &server);
    let start = server
        .updates_since(&TextDocument::new().version())
        .unwrap();
    let mut others: Vec<Other> = (1..20)
        .map(|connection| Other {
            document: TextDocument::load(&start).unwrap(),
            connection: 100 + connection,
            place: 1000 + 60 * usize::try_from(connection).unwrap(),
        })
        .collect();
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    bench.hands.does(move_to(1000));
    let arrive = |hands: &mut Hands, others: &mut [Other], writers: Range<usize>| {
        let updates: Vec<Vec<u8>> = others[writers]
            .iter_mut()
            .map(|other| {
                let update = other.types("a");
                for message in other.messages(update.clone()) {
                    hands.tell(message);
                }
                update
            })
            .collect();
        hands.does(Message::CloseMenu);
        for other in others {
            other.receives(&updates);
        }
    };
    for _ in 0..50 {
        arrive(&mut bench.hands, &mut others, 0..19);
    }

    // When 19 persons type fast, about two letters come in the time of one frame.
    bench.act("take in the letters of 3 persons", FRAME, |hands, index| {
        let first = index * 3 % 18;
        arrive(hands, &mut others, first..first + 3);
    });
    bench.act("take in one letter of each person", ANSWER, |hands, _| {
        arrive(hands, &mut others, 0..19);
    });
    bench.act("type a letter beside 19 persons", FRAME, |hands, _| {
        hands.frame(simulator::typewrite("a").collect());
    });
    bench.act("undo beside 19 persons", FRAME, |hands, _| {
        hands.does(Message::Editor(Undo));
    });
    let list = Message::People(people::Message::ToggleList);
    bench.act("open the list of 19 persons", ANSWER, |hands, _| {
        hands.does(list.clone());
    });

    assert_eq!(bench.hands.app.people.cursors().len(), 19);
    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn the_tickets_of_a_long_text_are_fast() {
    let mut seed = 1751;
    let text: String = (1..=10).map(|number| chapter(number, &mut seed)).collect();
    let mut app = app();
    let _receiver = open_server_document(&mut app);
    subscribed(&mut app, &server_with(&text));
    let live = app.live.as_ref().unwrap();
    let tickets = (0..100).map(|number| {
        let start = 1_000 + 400 * number;
        let place = Position::new(start)..Position::new(start + 5);
        let mut ticket = ticket_with(
            live.anchor(place, "paper").unwrap(),
            &"Which paper is this? ".repeat(8),
        );
        ticket.id = page_id(number);
        ticket
    });
    let tickets = tickets.collect();
    let persons = (0..60).map(|number| presswork_api::Member {
        id: page_id(number),
        name: format!("Person {number}"),
    });
    let persons = persons.collect();
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };
    for message in [
        TicketMessage::Loaded(Ok(tickets)),
        TicketMessage::MembersLoaded(Ok(persons)),
        TicketMessage::Toggle,
        TicketMessage::Select(page_id(1)),
    ] {
        bench.hands.does(Message::Tickets(message));
    }
    let reply = iced::advanced::widget::Id::new(ticket_panel::REPLY_INPUT);
    bench.hands.operate(Box::new(focus(reply)));

    bench.act("type a letter in a comment", FRAME, |hands, _| {
        hands.frame(simulator::typewrite("a").collect());
    });
    bench.act("start a new line in a comment", FRAME, |hands, _| {
        hands.press(Named::Enter, Modifiers::SHIFT);
        hands.redraw();
    });
    let words = TicketMessage::ReplyDraft("Hand-made.".repeat(40));
    bench.act("show and remove a long comment", FRAME, |hands, index| {
        hands.does(Message::Tickets(if index % 2 == 0 {
            words.clone()
        } else {
            TicketMessage::ReplyDraft(String::new())
        }));
    });
    bench.hands.press(Named::Tab, Modifiers::empty());
    bench.act(
        "open and close a list of 60 persons",
        FRAME,
        |hands, index| {
            hands.press(
                if index % 2 == 0 {
                    Named::Enter
                } else {
                    Named::Escape
                },
                Modifiers::empty(),
            );
            hands.redraw();
        },
    );
    bench.hands.press(Named::Enter, Modifiers::empty());
    bench.act("go down in a list of 60 persons", FRAME, |hands, _| {
        hands.press(Named::ArrowDown, Modifiers::empty());
        hands.redraw();
    });
    bench.act("show and hide 100 tickets", ANSWER, |hands, _| {
        hands.does(Message::Tickets(TicketMessage::Toggle));
    });

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}

#[test]
#[ignore = "a performance limit, which the CI job Performance checks in a release build"]
fn a_long_list_of_isbns_is_fast() {
    let mut app = app();
    let organization = page_id(9);
    let connection = crate::server_dialog::Connection {
        api: presswork_client::Api::new("http://127.0.0.1:1").unwrap(),
        token: "pws_ann".to_owned(),
        user_name: "Ann".to_owned(),
    };
    let press = vec![(organization, "Field Press".to_owned())];
    app.admin = Some(AdminPanel::open(connection, press, Some(organization), false).0);
    let isbns = |message| Message::Admin(admin_panel::Message::Isbns(message));
    let numbers = presswork_trade::read_numbers("978-3-16-148").unwrap();
    let listed = |taken: bool| {
        let numbers = numbers.iter().skip(if taken { 0 } else { 500 }).take(400);
        numbers.map(move |isbn| presswork_api::ListedIsbn {
            digits: isbn.digits().to_owned(),
            number: isbn.text().to_owned(),
            book: taken.then(|| presswork_api::IsbnBook {
                title: format!("The book with the number {}", isbn.digits()),
                form: presswork_api::IsbnForm::Print,
                project_id: None,
                person_id: Some(page_id(1)),
                person_name: "Ann Lee".to_owned(),
                taken_at: jiff::Timestamp::UNIX_EPOCH,
            }),
        })
    };
    let show = admin_panel::Message::Show(admin_panel::Section::Isbns);
    let _ = app.update(Message::Admin(show));
    for taken in [true, false] {
        let part = isbn_panel::Part {
            organization,
            taken,
            words: String::new(),
            skip: 0,
        };
        let list = presswork_api::IsbnList {
            free: 500,
            taken: 500,
            isbns: listed(taken).collect(),
            more: true,
        };
        let _ = app.update(isbns(IsbnMessage::Loaded(part, Ok(list))));
    }
    let mut bench = Bench {
        hands: Hands::on(app),
        slow: Vec::new(),
    };

    bench.act(
        "change between 400 used and free ISBNs",
        FRAME,
        |hands, index| {
            hands.does(isbns(IsbnMessage::ShowTaken(index % 2 == 0)));
        },
    );
    bench.act("open and close the row of an ISBN", FRAME, |hands, _| {
        hands.does(isbns(IsbnMessage::Open(numbers[510].digits().to_owned())));
    });
    bench.act(
        "type a letter in the search of the ISBNs",
        FRAME,
        |hands, _| {
            hands.does(isbns(IsbnMessage::Words("candle".to_owned())));
        },
    );
    bench.hands.does(isbns(IsbnMessage::Adding(true)));
    bench.act("paste a prefix with 10,000 ISBNs", FRAME, |hands, index| {
        let words = if index % 2 == 0 { "978-3-16-14" } else { "\n" };
        let paste = text_editor::Edit::Paste(Arc::new(words.to_owned()));
        hands.does(isbns(IsbnMessage::Edit(text_editor::Action::SelectAll)));
        hands.does(isbns(IsbnMessage::Edit(text_editor::Action::Edit(paste))));
    });

    assert!(bench.slow.is_empty(), "{}", bench.slow.join("\n"));
}
