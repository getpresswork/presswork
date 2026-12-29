use std::cmp::Reverse;
use std::io::Write as _;
use std::path::{Path, PathBuf};

use iced::widget::{column, container, row, space};
use iced::{Element, Fill, Task, window};
use presswork_i18n::numbers;
use presswork_ui::control::WithKeys as _;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, size, space as gap};

use presswork_ui::widget::dialog_button;
use presswork_ui::widget::scrollable;
use rfd::AsyncFileDialog;

use crate::i18n::{FluentArgs, Localizer};
use crate::system_dialog;

const LOGS_KEPT: usize = 3;
const SUMMARY_FILE: &str = "presswork.txt";
const PREVIEW_HEIGHT: f32 = 220.0;
const EMAIL: &str = "[email]";
const HOME: &str = "~";
const PROJECT: &str = "[project]";

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "menu-support-bundle",
    "support-title",
    "support-intro",
    "support-logs",
    "support-no-logs",
    "support-save",
    "support-cancel",
    "support-saved",
    "support-failed",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) presswork: String,
    pub(crate) system: String,
    pub(crate) typst: String,
    pub(crate) installed: Vec<String>,
    pub(crate) pinned: Option<String>,
    pub(crate) language: String,
    pub(crate) server: Option<u32>,
    pub(crate) made: jiff::Timestamp,
}

impl Facts {
    #[cfg(test)]
    pub(crate) fn summary_text(&self) -> String {
        self.summary()
    }

    fn summary(&self) -> String {
        let installed = if self.installed.is_empty() {
            "none".to_owned()
        } else {
            self.installed.join(", ")
        };
        let server = self.server.map_or_else(
            || "not connected".to_owned(),
            |protocol| format!("connected, protocol {protocol}"),
        );
        format!(
            "Presswork {}\nSystem: {}\nBuilt-in Typst: {}\nInstalled Typst versions: {installed}\nProject Typst version: {}\nLanguage: {}\nServer: {server}\nMade: {}\n",
            self.presswork,
            self.system,
            self.typst,
            self.pinned.as_deref().unwrap_or("not set"),
            self.language,
            self.made.strftime("%Y-%m-%dT%H:%M:%SZ"),
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Scrubber {
    paths: Vec<(String, &'static str)>,
}

impl Scrubber {
    pub(crate) fn new<'a>(
        home: Option<&'a Path>,
        projects: impl IntoIterator<Item = &'a Path>,
    ) -> Self {
        let mut projects: Vec<&Path> = projects.into_iter().collect();
        // A project can be in the folder of a different project.
        projects.sort_by_key(|path| Reverse(path.as_os_str().len()));
        let names = projects.into_iter().map(|path| (path, PROJECT));
        let mut paths = Vec::new();
        for (path, name) in names.chain(home.map(|home| (home, HOME))) {
            let path = path.to_string_lossy().into_owned();
            let path = path.trim_end_matches(['/', '\\']).to_owned();
            if path.len() < 2 {
                continue;
            }
            for form in [
                path.replace('\\', "\\\\"),
                path.replace('\\', "/"),
                path.clone(),
            ] {
                if !paths.iter().any(|(known, _)| *known == form) {
                    paths.push((form, name));
                }
            }
        }
        Self { paths }
    }

    pub(crate) fn scrub(&self, text: &str) -> String {
        let mut text = text.to_owned();
        for (path, name) in &self.paths {
            text = text.replace(path.as_str(), name);
        }
        hide_emails(&text)
    }
}

fn hide_emails(text: &str) -> String {
    let is_local =
        |character: char| character.is_ascii_alphanumeric() || "._%+-".contains(character);
    let is_domain = |character: char| character.is_ascii_alphanumeric() || ".-".contains(character);
    let mut result = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('@') {
        let before = &rest[..at];
        let after = &rest[at + 1..];
        let local_start = before
            .char_indices()
            .rev()
            .take_while(|(_, character)| is_local(*character))
            .last()
            .map_or(before.len(), |(index, _)| index);
        let domain_end = after
            .char_indices()
            .find(|(_, character)| !is_domain(*character))
            .map_or(after.len(), |(index, _)| index);
        let domain = after[..domain_end].trim_end_matches('.');
        if local_start < before.len() && domain.contains('.') {
            result.push_str(&before[..local_start]);
            result.push_str(EMAIL);
            rest = &after[domain.len()..];
        } else {
            result.push_str(&rest[..=at]);
            rest = after;
        }
    }
    result.push_str(rest);
    result
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Bundle {
    pub(crate) summary: String,
    pub(crate) logs: Vec<(String, String)>,
}

pub(crate) fn collect(facts: &Facts, logs: Option<&Path>, scrubber: &Scrubber) -> Bundle {
    let files: Vec<PathBuf> = logs
        .and_then(|folder| std::fs::read_dir(folder).ok())
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .map(|entry| entry.path())
        .filter(|path| {
            path.is_file()
                && path
                    .extension()
                    .is_some_and(|extension| extension.eq_ignore_ascii_case("log"))
        })
        .collect();
    let name_of = |path: &PathBuf| {
        path.file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned())
    };
    let last = |keep: fn(&str) -> bool| {
        let mut chosen: Vec<&PathBuf> = files.iter().filter(|path| keep(&name_of(path))).collect();
        chosen.sort();
        let start = chosen.len().saturating_sub(LOGS_KEPT);
        chosen.split_off(start)
    };
    let mut chosen = last(|name| name.starts_with("presswork"));
    chosen.extend(last(crate::crash::is_crash_file));
    let logs = chosen
        .into_iter()
        .filter_map(|path| {
            let bytes = std::fs::read(path).ok()?;
            let name = path.file_name()?.to_string_lossy().into_owned();
            Some((name, scrubber.scrub(&String::from_utf8_lossy(&bytes))))
        })
        .collect();
    Bundle {
        summary: scrubber.scrub(&facts.summary()),
        logs,
    }
}

pub(crate) fn write(bundle: &Bundle, path: &Path) -> std::io::Result<()> {
    let mut archive = zip::ZipWriter::new(std::fs::File::create(path)?);
    let options = zip::write::SimpleFileOptions::default()
        .compression_method(zip::CompressionMethod::Deflated);
    archive
        .start_file(SUMMARY_FILE, options)
        .map_err(std::io::Error::other)?;
    archive.write_all(bundle.summary.as_bytes())?;
    for (name, text) in &bundle.logs {
        archive
            .start_file(format!("logs/{name}"), options)
            .map_err(std::io::Error::other)?;
        archive.write_all(text.as_bytes())?;
    }
    archive.finish().map_err(std::io::Error::other)?;
    Ok(())
}

pub(crate) fn file_name(made: jiff::Timestamp) -> String {
    format!("presswork-support-{}.zip", made.strftime("%Y-%m-%d"))
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Save,
    Picked(Option<PathBuf>),
    Cancel,
}

#[derive(Debug)]
pub(crate) struct SupportDialog {
    bundle: Bundle,
    name: String,
    problem: bool,
}

pub(crate) enum Outcome {
    Stay,
    Saved(PathBuf),
}

impl SupportDialog {
    pub(crate) fn new(bundle: Bundle, name: String) -> Self {
        Self {
            bundle,
            name,
            problem: false,
        }
    }

    pub(crate) fn pick(&self, window: window::Id, title: String) -> Task<Message> {
        let dialog = AsyncFileDialog::new()
            .set_title(title)
            .set_file_name(&self.name)
            .add_filter("ZIP", &["zip"]);
        system_dialog::above(window, dialog, |dialog| async move {
            let file = dialog.save_file().await?;
            Some(file.path().to_path_buf())
        })
        .map(Message::Picked)
    }

    pub(crate) fn picked(&mut self, path: Option<PathBuf>) -> Outcome {
        let Some(path) = path else {
            return Outcome::Stay;
        };
        match write(&self.bundle, &path) {
            Ok(()) => {
                tracing::info!("Support bundle written");
                Outcome::Saved(path)
            }
            Err(error) => {
                tracing::warn!(%error, "The support bundle was not written");
                self.problem = true;
                Outcome::Stay
            }
        }
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut logs = column![
            text(localizer.text("support-logs"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::SMALL)
        ]
        .spacing(gap::XXS);
        if self.bundle.logs.is_empty() {
            logs = logs.push(
                text(localizer.text("support-no-logs"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        for (name, content) in &self.bundle.logs {
            logs = logs.push(
                text(format!(
                    "{name} · {}",
                    numbers::size(localizer, content.len() as u64)
                ))
                .size(font_size::SMALL)
                .style(style::muted),
            );
        }
        let mut content = column![
            text(localizer.text("support-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            text(localizer.text("support-intro")).size(font_size::SMALL),
            container(scrollable(
                text(&self.bundle.summary)
                    .font(font::MONO)
                    .size(font_size::SMALL)
            ))
            .max_height(PREVIEW_HEIGHT)
            .width(Fill)
            .padding(gap::S)
            .style(style::card),
            logs,
        ]
        .spacing(gap::M);
        if self.problem {
            content = content.push(
                text(localizer.text("support-failed"))
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Danger)),
            );
        }
        content = content.push(
            row![
                space::horizontal(),
                dialog_button(localizer.text("support-cancel"), style::secondary)
                    .on_press(Message::Cancel)
                    .with_keys(),
                dialog_button(localizer.text("support-save"), style::primary)
                    .on_press(Message::Save)
                    .with_keys(),
            ]
            .spacing(gap::S),
        );
        let card = container(content)
            .padding(gap::L)
            .width(size::DIALOG)
            .style(style::popup);
        presswork_ui::widget::dialog(card)
    }
}

pub(crate) fn saved_text(localizer: &Localizer, path: &Path) -> String {
    let mut args = FluentArgs::new();
    args.set("path", path.display().to_string());
    localizer.format("support-saved", &args)
}

#[cfg(test)]
mod tests {
    use std::io::Read as _;

    use iced_test::simulator;

    use super::*;

    fn facts() -> Facts {
        Facts {
            presswork: "0.2.0".to_owned(),
            system: "windows x86_64".to_owned(),
            typst: "0.15.1".to_owned(),
            installed: vec!["0.14.0".to_owned()],
            pinned: None,
            language: "en-US".to_owned(),
            server: Some(5),
            made: "2026-11-29T10:00:00.25Z".parse().unwrap(),
        }
    }

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_summary_tells_the_versions_and_the_system() {
        let summary = facts().summary();

        for line in [
            "Presswork 0.2.0",
            "System: windows x86_64",
            "Built-in Typst: 0.15.1",
            "Installed Typst versions: 0.14.0",
            "Project Typst version: not set",
            "Server: connected, protocol 5",
            "Made: 2026-11-29T10:00:00Z",
        ] {
            assert!(summary.contains(line), "{line} is not in:\n{summary}");
        }
    }

    #[test]
    fn email_addresses_are_hidden() {
        assert_eq!(
            hide_emails("Sign-in failed for ann.lee+press@example.com, again."),
            "Sign-in failed for [email], again."
        );
        assert_eq!(hide_emails("@ann and a@b and #12"), "@ann and a@b and #12");
        assert_eq!(
            hide_emails("{\"user\":\"bob@mail.example.org\"}"),
            "{\"user\":\"[email]\"}"
        );
    }

    #[test]
    fn the_home_folder_and_the_project_folder_are_hidden_in_each_form() {
        let scrubber = Scrubber::new(
            Some(Path::new(r"C:\Users\ann")),
            [
                Path::new(r"C:\Users\ann\Books"),
                Path::new(r"C:\Users\ann\Books\Private Title"),
            ],
        );

        let text = r#"{"path":"C:\\Users\\ann\\Books\\Private Title\\main.typ"} C:\Users\ann\AppData C:/Users/ann/x"#;

        assert_eq!(
            scrubber.scrub(text),
            r#"{"path":"[project]\\main.typ"} ~\AppData ~/x"#
        );
    }

    #[test]
    fn the_bundle_has_the_last_three_log_files_without_personal_data() {
        let folder = tempfile::tempdir().unwrap();
        for day in ["2026-11-25", "2026-11-26", "2026-11-27", "2026-11-28"] {
            std::fs::write(
                folder.path().join(format!("presswork.{day}.log")),
                format!("{day} ann@example.com\n"),
            )
            .unwrap();
        }
        std::fs::write(folder.path().join("other.txt"), "other").unwrap();

        let bundle = collect(&facts(), Some(folder.path()), &Scrubber::new(None, []));

        let names: Vec<&str> = bundle.logs.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "presswork.2026-11-26.log",
                "presswork.2026-11-27.log",
                "presswork.2026-11-28.log"
            ]
        );
        assert_eq!(bundle.logs[2].1, "2026-11-28 [email]\n");
        assert!(bundle.summary.starts_with("Presswork 0.2.0"));
    }

    #[test]
    fn the_bundle_has_the_last_three_crash_reports_too() {
        let folder = tempfile::tempdir().unwrap();
        std::fs::write(folder.path().join("presswork.2026-11-30.log"), "log\n").unwrap();
        for day in ["2026-11-27", "2026-11-28", "2026-11-29", "2026-11-30"] {
            std::fs::write(
                folder.path().join(format!("crash-{day}T101500Z.log")),
                "crash\n",
            )
            .unwrap();
        }

        let bundle = collect(&facts(), Some(folder.path()), &Scrubber::new(None, []));

        let names: Vec<&str> = bundle.logs.iter().map(|(name, _)| name.as_str()).collect();
        assert_eq!(
            names,
            [
                "presswork.2026-11-30.log",
                "crash-2026-11-28T101500Z.log",
                "crash-2026-11-29T101500Z.log",
                "crash-2026-11-30T101500Z.log"
            ]
        );
    }

    #[test]
    fn the_bundle_file_contains_the_summary_and_the_logs() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bundle.zip");
        let bundle = Bundle {
            summary: "Presswork 0.2.0\n".to_owned(),
            logs: vec![("presswork.2026-11-28.log".to_owned(), "line\n".to_owned())],
        };

        write(&bundle, &path).unwrap();

        let mut archive = zip::ZipArchive::new(std::fs::File::open(&path).unwrap()).unwrap();
        let mut summary = String::new();
        archive
            .by_name("presswork.txt")
            .unwrap()
            .read_to_string(&mut summary)
            .unwrap();
        assert_eq!(summary, "Presswork 0.2.0\n");
        assert!(archive.by_name("logs/presswork.2026-11-28.log").is_ok());
    }

    #[test]
    fn the_dialog_shows_the_content_before_it_saves() {
        let bundle = collect(&facts(), None, &Scrubber::new(None, []));
        let summary = bundle.summary.clone();
        let dialog = SupportDialog::new(bundle, file_name(facts().made));
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));

        assert!(ui.find("Make a support bundle").is_ok());
        assert!(ui.find("No log files.").is_ok());
        assert!(ui.find(summary.as_str()).is_ok());
        ui.click("Save…").unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(
            matches!(messages.as_slice(), [Message::Save]),
            "{messages:?}"
        );
    }

    #[test]
    fn a_saved_bundle_is_written_and_a_cancelled_save_stays() {
        let folder = tempfile::tempdir().unwrap();
        let path = folder.path().join("bundle.zip");
        let mut dialog = SupportDialog::new(
            collect(&facts(), None, &Scrubber::new(None, [])),
            file_name(facts().made),
        );

        assert!(matches!(dialog.picked(None), Outcome::Stay));
        assert!(
            matches!(dialog.picked(Some(path.clone())), Outcome::Saved(saved) if saved == path)
        );
        assert!(path.is_file());
        assert!(matches!(
            dialog.picked(Some(folder.path().join("missing").join("bundle.zip"))),
            Outcome::Stay
        ));
        assert!(
            simulator(dialog.view(&Localizer::english()))
                .find("Presswork cannot write the file.")
                .is_ok()
        );
    }

    #[test]
    fn the_file_name_has_the_date() {
        assert_eq!(
            file_name("2026-11-29T10:00:00Z".parse().unwrap()),
            "presswork-support-2026-11-29.zip"
        );
    }
}
