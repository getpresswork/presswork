mod account_panel;
mod admin_panel;
mod app;
mod appearance;
mod archive;
mod assist;
mod author;
mod autosave;
mod background;
mod board;
mod book_details;
mod book_rows;
mod books;
mod busy;
#[cfg(test)]
mod button_sizes;
mod chat_files;
mod chat_panel;
mod chrome;
mod claude_panel;
mod clipboard_image;
mod closed_offers;
mod compiler;
mod confirm;
mod corrections_panel;
mod cover_dialog;
mod cover_panel;
mod crash;
mod data_file;
mod date_field;
mod design_dialog;
mod dictionary_list;
mod disk;
mod docs_view;
mod double_shift;
mod draft_view;
mod editor_tabs;
mod errata_dialog;
mod examples;
mod export_check;
mod export_form;
mod file_panel;
mod files;
#[cfg(test)]
mod film;
#[cfg(test)]
mod film_clips;
#[cfg(test)]
mod film_colleague;
#[cfg(test)]
mod film_proofs;
#[cfg(test)]
mod film_scenes;
#[cfg(test)]
mod film_sources;
#[cfg(test)]
mod film_stages;
#[cfg(test)]
mod film_team;
mod find_bar;
mod finding;
mod git_packages;
mod history_view;
mod home_cards;
mod home_view;
mod house_style_panel;
mod i18n;
mod icons;
mod image_dialog;
mod inbox_panel;
mod index_panel;
mod instance;
mod invite_link;
mod isbn_panel;
mod known_repositories;
mod library_details;
mod library_forms;
mod library_keys;
mod library_list;
mod library_view;
mod lift_dialog;
mod line_values;
mod linked_text;
mod links;
mod live_session;
mod local_bibliography;
mod lock_dialog;
mod log_panel;
mod logging;
#[cfg(target_os = "macos")]
mod macos;
mod markdown;
mod math_builder;
mod measured_page;
mod mentions;
mod menu;
#[cfg(any(target_os = "macos", test))]
mod menu_bar;
mod new_project;
mod newest;
mod news;
mod notifications;
mod number_links;
mod offline_queue;
mod open_windows;
mod outline_panel;
mod own_packages;
mod pace;
mod package_facts;
mod packages_view;
mod page_comments;
mod page_compare_view;
mod page_lock;
mod page_titles;
mod panes;
mod pdf_contents;
mod pdf_frame;
mod pdf_keys;
mod pdf_notes;
mod pdf_page;
mod pdf_view;
mod people;
mod picture_view;
mod price_view;
mod problem_groups;
mod problems;
mod project_search;
mod proofreading;
mod proofs_view;
mod publish_view;
mod quotation_view;
mod quote_marks;
mod reading_places;
mod recent;
mod recovery;
mod related_panel;
mod release_name;
mod rename_dialog;
mod repair_search;
mod right_click;
mod room;
mod saved_session;
mod scan_text;
mod scratchpad;
#[cfg(test)]
mod screens;
mod search_everywhere;
mod server_dialog;
mod server_panel;
mod server_project;
mod settings_dialog;
mod shop_panel;
mod sidecar;
mod source_map;
mod splash;
mod start;
#[cfg(test)]
mod steady;
mod strip;
mod support_bundle;
mod system_dialog;
mod table_builder;
mod task_list;
mod task_plan;
mod task_row;
mod team_packages;
mod test_examples;
mod test_output;
mod test_panel;
#[cfg(test)]
mod testing;
mod text_recognition;
mod ticket_panel;
mod tool_header;
mod toolchain_panel;
#[cfg(test)]
mod training;
mod trusted;
mod typeset_view;
mod unsaved;
mod unsent_texts;
mod update_check;
mod versions;
mod wiki;
mod window_places;
mod windows;
mod word_count;
mod workspace;
mod your_tasks;

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use app::App;
use appearance::Appearance;
use presswork_log::LogStore;
use presswork_ui::{font, font_size};
use splash::Splash;
use test_panel::{ENGINE_ARGUMENT, SANDBOX_ARGUMENT};
use windows::Windows;

pub(crate) const APPLICATION_ID: &str = "io.github.getpresswork.Presswork";

fn fonts() -> Vec<std::borrow::Cow<'static, [u8]>> {
    let mut fonts = font::all();
    fonts.extend(presswork_typst::math_font().map(std::borrow::Cow::Borrowed));
    fonts
}

/// Typesets the documents of the Python tests until the tests close the input.
fn serve_tests(packages: Vec<PathBuf>) {
    let output = std::io::BufWriter::new(std::io::stdout().lock());
    // The tests report a program that stops.
    let _ = presswork_python::serve(std::io::stdin().lock(), output, packages);
}

pub fn run() -> iced::Result {
    let mut arguments = std::env::args_os().skip(1);
    match arguments.next() {
        Some(argument) if argument == ENGINE_ARGUMENT => {
            serve_tests(arguments.map(PathBuf::from).collect());
            return Ok(());
        }
        Some(argument) if argument == SANDBOX_ARGUMENT => {
            eprintln!("{}", presswork_python::enter_sandbox(arguments));
            std::process::exit(1);
        }
        Some(argument) if argument == splash::ARGUMENT => {
            splash::show();
            return Ok(());
        }
        Some(argument) => {
            if let Some(version) = start::version(&argument) {
                println!("{version}");
                return Ok(());
            }
        }
        None => {}
    }
    let (path, link) = match start::argument(std::env::args_os()) {
        Some(start::Argument::Path(path)) => (std::path::absolute(path).ok(), None),
        Some(start::Argument::Link(link)) => (None, Some(link)),
        None => (None, None),
    };
    let endpoint = instance::endpoint();
    if let Some(endpoint) = &endpoint {
        let request = match (&path, &link) {
            (Some(path), _) => instance::Request::Open(path.clone()),
            (None, Some(link)) => instance::Request::Link(link.clone()),
            (None, None) => instance::Request::Show,
        };
        if instance::send(endpoint, &request).is_ok() {
            return Ok(());
        }
    }
    let mut splash = Splash::start();
    let texts = Appearance::load(appearance::appearance_file()).localizer();
    if let Some(splash) = &mut splash {
        splash.say(&texts.text("splash-fonts"));
    }
    compiler::fonts();
    let splash = Mutex::new(splash);
    let logging = logging::start();
    crash::install(logging::log_directory());
    tracing::info!(version = env!("CARGO_PKG_VERSION"), "Presswork started");
    let store = logging.as_ref().map_or_else(
        || LogStore::with_capacity(1),
        |logging| logging.store.clone(),
    );
    let requests = Mutex::new(endpoint.and_then(|endpoint| {
        instance::listen(&endpoint)
            .inspect_err(|error| tracing::warn!(%error, "Presswork does not receive other starts"))
            .ok()
    }));
    let start = path.map(|path| start::target(&path, Path::new("")));
    let boot = move || {
        let mut splash = splash.lock().ok().and_then(|mut splash| splash.take());
        if let Some(splash) = &mut splash {
            splash.say(&texts.text("splash-settings"));
        }
        let app = App::new(store.clone());
        let mut windows = Windows::new(app, store.clone(), App::another);
        windows.keep_splash(splash);
        let opened = windows.start(start.clone(), open_windows::open_windows_file());
        let window = windows.open_first_window();
        let app = windows.first();
        let linked = link
            .as_deref()
            .map_or_else(iced::Task::none, |link| app.open_link(link));
        let dictionaries = app.load_dictionaries();
        let update = App::check_for_update();
        let session = app.resume_session();
        let theme = iced::system::theme().map(app::Message::SystemTheme);
        let others = requests
            .lock()
            .ok()
            .and_then(|mut requests| requests.take())
            .map_or_else(iced::Task::none, |requests| {
                iced::Task::run(requests, windows::Message::Instance)
            });
        #[cfg(target_os = "macos")]
        let others = iced::Task::batch([others, macos::requests(), macos::commands()]);
        let first = iced::Task::batch([theme, dictionaries, update, session, linked]);
        let tasks = iced::Task::batch([opened, window, Windows::wrap(0, first), others]);
        windows.tell_splash();
        (windows, tasks)
    };
    iced::daemon(boot, Windows::update, Windows::view)
        .settings(settings())
        .subscription(Windows::subscription)
        .theme(Windows::theme)
        .scale_factor(Windows::scale_factor)
        .title(Windows::title)
        .run()
}

fn settings() -> iced::Settings {
    iced::Settings {
        id: Some(APPLICATION_ID.to_owned()),
        fonts: fonts(),
        default_font: font::UI,
        default_text_size: font_size::BODY.into(),
        antialiasing: true,
        ..iced::Settings::default()
    }
}

#[cfg(test)]
mod tests {
    use std::fs;
    use std::path::Path;

    use super::{APPLICATION_ID, settings};

    #[test]
    fn the_application_has_its_id() {
        assert_eq!(settings().id.as_deref(), Some(APPLICATION_ID));
    }

    #[test]
    fn the_packages_use_the_application_id() {
        let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");
        let entry = packaging
            .join("linux")
            .join(format!("{APPLICATION_ID}.desktop"));
        let entry = fs::read_to_string(entry).unwrap();
        let plist = fs::read_to_string(packaging.join("macos/Info.plist")).unwrap();

        assert!(
            entry
                .lines()
                .any(|line| line == format!("Icon={APPLICATION_ID}"))
        );
        assert!(
            entry
                .lines()
                .any(|line| line == format!("StartupWMClass={APPLICATION_ID}"))
        );
        assert!(plist.contains(&format!("<string>{APPLICATION_ID}</string>")));
    }

    #[test]
    fn the_packages_offer_presswork_for_typst_files_and_folders() {
        let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");
        let entry = fs::read_to_string(
            packaging
                .join("linux")
                .join(format!("{APPLICATION_ID}.desktop")),
        )
        .unwrap();
        let types = fs::read_to_string(
            packaging
                .join("linux")
                .join(format!("{APPLICATION_ID}.xml")),
        )
        .unwrap();
        let installer = fs::read_to_string(packaging.join("windows/presswork.wxs")).unwrap();

        assert!(entry.lines().any(|line| line == "Exec=presswork %u"));
        assert!(entry.lines().any(|line| line
            == "MimeType=text/vnd.typst;text/x-typst;application/x-presswork-project;x-scheme-handler/presswork;"));
        assert!(types.contains(r#"<mime-type type="text/vnd.typst">"#));
        assert!(types.contains(r#"<glob pattern="*.typ"/>"#));
        assert!(types.contains(r#"<mime-type type="application/x-presswork-project">"#));
        assert!(types.contains(r#"<glob pattern="presswork.toml" weight="60"/>"#));
        assert!(installer.contains(r#"Key=".typ\OpenWithProgIds""#));
        assert!(installer.contains(r#"Key="Directory\shell\Presswork\command""#));
        assert!(installer.contains(r#"Value="&quot;[#presswork.exe]&quot; &quot;%1&quot;""#));
    }

    #[test]
    fn the_windows_installer_opens_presswork_links_with_presswork() {
        let packaging = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packaging");
        let installer = fs::read_to_string(packaging.join("windows/presswork.wxs")).unwrap();

        for part in [
            r#"<RegistryValue Root="HKCR" Key="presswork" Type="string" Value="URL:Presswork link" KeyPath="yes" />"#,
            r#"<RegistryValue Root="HKCR" Key="presswork" Name="URL Protocol" Type="string" Value="" />"#,
            r#"<RegistryValue Root="HKCR" Key="presswork\shell\open\command" Type="string" Value="&quot;[#presswork.exe]&quot; &quot;%1&quot;" />"#,
        ] {
            assert!(installer.contains(part), "{part} is not in the installer");
        }
    }
}
