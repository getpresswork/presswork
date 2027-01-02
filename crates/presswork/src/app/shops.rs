//! The ONIX file with the data of the book for shops (D537).

use iced::Task;
use jiff::Timestamp;
use presswork_project::write_whole;
use presswork_typst::{Analysis, ShopDataGap, shop_data, shop_data_file};

use super::corrections::today;
use super::{App, Message};
use crate::files;
use crate::i18n::FluentArgs;
use crate::shop_panel::Message as ShopMessage;
use crate::toolchain_panel::sentence;

impl App {
    /// The name of the ONIX file. A book without an ISBN does not go to shops.
    pub(super) fn shop_file(&self) -> Option<String> {
        shop_data_file(&self.project.as_ref()?.manifest().publication)
    }

    pub(super) fn shops_message(&mut self, message: ShopMessage) -> Task<Message> {
        match message {
            ShopMessage::Export => match self.write_shop_data() {
                Ok(file) => self.beside.shops.written(file),
                Err(words) => self.beside.shops.failed(words),
            },
            ShopMessage::ShowInFolder => {
                let Some(file) = self.beside.shops.file() else {
                    return Task::none();
                };
                if !(self.opener.folder)(file) {
                    let mut args = FluentArgs::new();
                    args.set("file", files::display_path(file));
                    self.notice = Some(self.localizer.format("publish-open-failed", &args));
                }
            }
        }
        Task::none()
    }

    /// Writes the file next to the other exports. Gives the reason in words if it does not.
    fn write_shop_data(&self) -> Result<std::path::PathBuf, String> {
        let no_pages = || self.localizer.text("shop-data-no-pages");
        let project = self.project.as_ref().ok_or_else(no_pages)?;
        let facts = self
            .assist_analysis()
            .as_ref()
            .and_then(Analysis::book_facts);
        let mut facts = facts.ok_or_else(no_pages)?;
        let manifest = project.manifest();
        if facts.title.trim().is_empty() {
            facts.title.clone_from(&manifest.name);
        }
        let data = shop_data(&facts, &manifest.publication, Timestamp::now(), today())
            .map_err(|gaps| self.gap_words(&gaps))?;
        let folder = manifest.main.parent().unwrap_or(std::path::Path::new(""));
        let place = project.root().join(folder).join(&data.file);
        write_whole(&place, data.xml).map_err(|error| {
            let mut args = FluentArgs::new();
            args.set("path", data.file.clone());
            args.set("error", sentence(&error.to_string()));
            self.localizer.format("publish-write-failed", &args)
        })?;
        tracing::info!(file = %data.file, "Data for shops written");
        Ok(place)
    }

    fn gap_words(&self, gaps: &[ShopDataGap]) -> String {
        let details: Vec<String> = gaps
            .iter()
            .map(|gap| {
                self.localizer.text(match gap {
                    ShopDataGap::Isbn => "shop-data-gap-isbn",
                    ShopDataGap::Title => "shop-data-gap-title",
                    ShopDataGap::Publisher => "shop-data-gap-publisher",
                    ShopDataGap::Published => "shop-data-gap-published",
                })
            })
            .collect();
        let mut args = FluentArgs::new();
        args.set("details", self.localizer.list(&details));
        self.localizer.format("shop-data-missing", &args)
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use iced_test::simulator;

    use super::super::send;
    use super::*;

    const BOOK: &str = "#set document(title: \"Candle Making\", author: \"Ann Lee\")\nA wick.";

    fn app(publication: &str) -> (tempfile::TempDir, App) {
        let folder = tempfile::tempdir().unwrap();
        let manifest = format!("[project]\nname = \"Candles\"\n{publication}");
        fs::write(folder.path().join("presswork.toml"), manifest).unwrap();
        fs::write(folder.path().join("main.typ"), BOOK).unwrap();
        let mut app = App::with_toolchains(presswork_log::LogStore::with_capacity(10), None);
        send(
            &mut app,
            Message::FolderPicked(Some(folder.path().to_owned())),
        );
        app.compile_now();
        send(
            &mut app,
            Message::SelectWorkspace(crate::workspace::Workspace::Publish),
        );
        (folder, app)
    }

    fn export(app: &mut App) {
        send(app, Message::Shops(ShopMessage::Export));
    }

    #[test]
    fn a_book_without_an_isbn_does_not_have_the_part() {
        let (_folder, app) = app("");

        assert_eq!(app.shop_file(), None);
        assert!(simulator(app.view()).find("Data for shops").is_err());
    }

    #[test]
    fn the_export_writes_the_file_next_to_the_book() {
        let details = "[publication]\npublisher = \"Field Press\"\n\
            isbn = \"978-3-16-148410-0\"\npublished = \"2027-03\"\n";
        let (folder, mut app) = app(details);

        export(&mut app);

        let xml = fs::read_to_string(folder.path().join("9783161484100.xml")).unwrap();
        assert!(
            xml.contains("<TitleText>Candle Making</TitleText>"),
            "{xml}"
        );
        assert!(xml.contains("<PersonName>Ann Lee</PersonName>"), "{xml}");
        assert!(
            simulator(app.view())
                .find("Presswork wrote 9783161484100.xml.")
                .is_ok()
        );
    }

    #[test]
    fn a_book_without_a_publisher_and_a_date_names_them_and_writes_no_file() {
        let (folder, mut app) = app("[publication]\nisbn = \"978-3-16-148410-0\"\n");

        export(&mut app);

        assert!(!folder.path().join("9783161484100.xml").exists());
        let words = "The data for shops needs the publisher and the date of publication. \
            Complete the details of the book.";
        assert!(simulator(app.view()).find(words).is_ok());
    }

    #[test]
    fn a_different_book_does_not_show_the_file_of_the_last_book() {
        let details = "[publication]\npublisher = \"Field Press\"\n\
            isbn = \"978-3-16-148410-0\"\npublished = \"2027-03\"\n";
        let (_first, mut app) = app(details);
        export(&mut app);
        let second = tempfile::tempdir().unwrap();
        let manifest = format!("[project]\nname = \"Soap\"\n{details}");
        fs::write(second.path().join("presswork.toml"), manifest).unwrap();
        fs::write(second.path().join("main.typ"), BOOK).unwrap();

        send(
            &mut app,
            Message::FolderPicked(Some(second.path().to_owned())),
        );
        app.compile_now();
        send(
            &mut app,
            Message::SelectWorkspace(crate::workspace::Workspace::Publish),
        );

        let mut ui = simulator(app.view());
        assert!(ui.find("Data for shops").is_ok());
        assert!(ui.find("Presswork wrote 9783161484100.xml.").is_err());
    }

    #[test]
    fn a_different_book_does_not_get_the_build_of_the_last_cover() {
        let (_first, mut app) = app("");
        let run = app.beside.cover.start();
        let second = tempfile::tempdir().unwrap();
        fs::write(
            second.path().join("presswork.toml"),
            "[project]\nname = \"Soap\"\n",
        )
        .unwrap();
        fs::write(second.path().join("main.typ"), BOOK).unwrap();

        send(
            &mut app,
            Message::FolderPicked(Some(second.path().to_owned())),
        );

        assert!(!app.beside.cover.is_running());
        assert!(!app.beside.cover.runs(run));
    }
}
