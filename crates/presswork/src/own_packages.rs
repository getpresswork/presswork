//! The packages in the Packages tab that are not from Typst Universe.

use std::path::{Path, PathBuf};

use iced::alignment::Vertical;
use iced::widget::{button, column, row, tooltip};
use iced::{Element, Fill};
use presswork_toolchain::PackageFolders;
use presswork_typst::{OwnPackage, own_packages};
use presswork_ui::confirm::confirms;
use presswork_ui::context_menu::context_menu;
use presswork_ui::icon::Icon;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, line_height, space as gap, style};

use crate::chrome;
use crate::files;
use crate::i18n::{FluentArgs, Localizer};
use crate::packages_view::{Message, warning};
use crate::right_click::{SHOW_FOLDER, entry, path_entries};

/// A package on this computer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Own {
    pub(crate) folder: PathBuf,
    /// The error tells why the folder is not a package now.
    package: Result<OwnPackage, String>,
    /// The person added this folder. The other packages are in the folders of Typst.
    is_added: bool,
}

impl Own {
    pub(crate) fn name(&self) -> String {
        match &self.package {
            Ok(package) => package.name.name.clone(),
            Err(_) => self
                .folder
                .file_name()
                .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        }
    }

    pub(crate) fn is(&self, name: &presswork_typst::PackageName) -> bool {
        self.package
            .as_ref()
            .is_ok_and(|package| package.name == *name)
    }

    fn import_line(&self) -> Option<String> {
        let package = self.package.as_ref().ok()?;
        Some(format!("#import \"{}\"", package.name))
    }

    /// Whether each word is in the name or in the description.
    fn matches(&self, query: &str) -> bool {
        let description = self
            .package
            .as_ref()
            .ok()
            .and_then(|package| package.description.as_deref());
        let words = format!("{} {}", self.name(), description.unwrap_or_default()).to_lowercase();
        query
            .split_whitespace()
            .all(|word| words.contains(&word.to_lowercase()))
    }

    pub(crate) fn row<'a>(
        &'a self,
        localizer: &'a Localizer,
        selected: bool,
    ) -> Element<'a, Message> {
        let mut title = row![
            text(self.name())
                .font(font::UI_SEMIBOLD)
                .wrapping(iced::widget::text::Wrapping::None)
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let mut words = None;
        match &self.package {
            Ok(package) => {
                title = title.push(
                    text(&package.name.version)
                        .size(font_size::SMALL)
                        .style(style::muted),
                );
                words = package.description.as_deref();
            }
            Err(_) => title = title.push(warning()),
        }
        let content = column![title]
            .push(words.map(|words| text(words).size(font_size::SMALL).style(style::muted)))
            .spacing(gap::XXS);
        let row = button(content)
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(selected))
            .on_press(Message::SelectOwn(self.folder.clone()));
        context_menu(row, self.folder.clone(), move || {
            let line = self.import_line();
            let usable = line.is_some();
            let line = line.unwrap_or_default();
            let mut entries = vec![
                entry(
                    localizer,
                    Icon::TextCursorInput,
                    "packages-insert",
                    Message::Insert(line.clone()),
                )
                .enabled(usable),
                entry(localizer, Icon::Copy, "packages-copy", Message::Copy(line)).enabled(usable),
            ];
            entries.extend(path_entries(
                localizer,
                &self.folder,
                true,
                |path| Message::Copy(files::display_path(&path)),
                Message::ShowFolder,
            ));
            if self.is_added {
                entries.push(
                    entry(
                        localizer,
                        Icon::X,
                        "packages-remove-folder",
                        Message::RemoveFolder(self.folder.clone()),
                    )
                    .group(),
                );
            }
            entries
        })
        .into()
    }

    /// All but the README.
    pub(crate) fn details<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut title = row![
            text(self.name())
                .font(font::UI_SEMIBOLD)
                .size(font_size::TITLE)
                .line_height(line_height::TITLE)
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let mut facts = Vec::new();
        let mut args = FluentArgs::new();
        let description: Option<Element<'a, Message>> = match &self.package {
            Ok(package) => {
                title = title.push(text(&package.name.version).style(style::muted));
                if !package.authors.is_empty() {
                    args.set("authors", package.authors.join(", "));
                    facts.push(localizer.format("packages-by", &args));
                }
                if let Some(license) = &package.license {
                    args.set("license", license.clone());
                    facts.push(localizer.format("packages-license", &args));
                }
                if let Some(compiler) = &package.compiler {
                    args.set("version", compiler.clone());
                    facts.push(localizer.format("packages-compiler", &args));
                }
                let words = package.description.as_deref();
                words.map(|words| text(words).into())
            }
            Err(error) => {
                args.set("error", error.clone());
                let words = localizer.format("packages-folder-broken", &args);
                let row = row![warning(), text(words).size(font_size::SMALL)]
                    .spacing(gap::XS)
                    .align_y(Vertical::Center);
                Some(row.into())
            }
        };
        let mut content = column![title].push(description).spacing(gap::S);
        for fact in facts {
            content = content.push(text(fact).size(font_size::SMALL).style(style::muted));
        }
        let place = button(text(files::folder_text(&self.folder)).size(font_size::SMALL))
            .padding(0)
            .style(style::link)
            .on_press(Message::ShowFolder(self.folder.clone()));
        content
            .push(chrome::tip(
                place,
                localizer.text(SHOW_FOLDER),
                tooltip::Position::Bottom,
            ))
            .push(self.actions(localizer))
            .into()
    }

    fn actions<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut actions = row![].spacing(gap::S);
        if let Some(line) = self.import_line() {
            actions = actions
                .push(
                    button(text(localizer.text("packages-insert")))
                        .style(style::primary)
                        .on_press(Message::Insert(line.clone())),
                )
                .push(confirms(
                    button(text(localizer.text("packages-copy")))
                        .style(style::secondary)
                        .on_press(Message::Copy(line)),
                ));
        }
        let remove = self.is_added.then(|| {
            button(text(localizer.text("packages-remove-folder")).size(font_size::SMALL))
                .padding(0)
                .style(style::link)
                .on_press(Message::RemoveFolder(self.folder.clone()))
        });
        column![actions.wrap().vertical_spacing(gap::S)]
            .push(remove)
            .spacing(gap::S)
            .into()
    }
}

/// The folders that the person added come first, also the ones with a fault.
pub(crate) fn list(added: &PackageFolders, folders: &[PathBuf]) -> Vec<Own> {
    let mut list: Vec<Own> = added
        .folders()
        .iter()
        .map(|folder| Own {
            folder: folder.clone(),
            package: OwnPackage::read(folder),
            is_added: true,
        })
        .collect();
    for package in own_packages(folders) {
        if !list.iter().any(|own| own.folder == package.folder) {
            list.push(Own {
                folder: package.folder.clone(),
                package: Ok(package),
                is_added: false,
            });
        }
    }
    list
}

pub(crate) fn search<'a>(list: &'a [Own], query: &str) -> Vec<&'a Own> {
    list.iter().filter(|own| own.matches(query)).collect()
}

pub(crate) fn find<'a>(list: &'a [Own], folder: &Path) -> Option<&'a Own> {
    list.iter().find(|own| own.folder == folder)
}
