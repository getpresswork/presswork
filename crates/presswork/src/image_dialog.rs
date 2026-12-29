use std::path::{Path, PathBuf};

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, space};
use iced::{Element, Fill, Task, padding, window};
use presswork_typst::PlacedImage;
use presswork_ui::control::WithKeys as _;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog, dialog_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};
use rfd::AsyncFileDialog;

use crate::clipboard_image::Pasted;
use crate::files::{self, FileError};
use crate::i18n::Localizer;
use crate::system_dialog;

pub(crate) const CAPTION_INPUT: &str = "image-caption";
const EXTENSIONS: [&str; 6] = ["gif", "jpeg", "jpg", "png", "svg", "webp"];
const PASTED_NAME: &str = "pasted-image.png";
const DIALOG_WIDTH: f32 = 520.0;
const LABEL_WIDTH: f32 = 130.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 13] = [
    "image-title",
    "image-pick",
    "image-needs-project",
    "image-caption",
    "image-caption-hint",
    "image-caption-problem",
    "image-alt",
    "image-alt-hint",
    "image-width",
    "image-width-automatic",
    "image-cancel",
    "image-insert",
    "menu-image",
];

/// A picture that is not text, as an SVG file is.
pub(crate) fn is_photo(path: &Path) -> bool {
    is_image(path)
        && path
            .extension()
            .is_some_and(|extension| !extension.eq_ignore_ascii_case("svg"))
}

pub(crate) fn is_image(path: &Path) -> bool {
    path.extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| known.eq_ignore_ascii_case(extension))
        })
}

pub(crate) fn pick(window: window::Id, title: String, folder: PathBuf) -> Task<Option<PathBuf>> {
    let dialog = AsyncFileDialog::new()
        .set_title(title)
        .set_directory(folder)
        .add_filter("PNG, JPEG, SVG, WebP, GIF", &EXTENSIONS);
    system_dialog::above(window, dialog, |dialog| async move {
        let file = dialog.pick_file().await?;
        Some(file.path().to_path_buf())
    })
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Width {
    #[default]
    Automatic,
    Half,
    Most,
    Full,
}

impl Width {
    const ALL: [Self; 4] = [Self::Automatic, Self::Half, Self::Most, Self::Full];

    fn code(self) -> &'static str {
        match self {
            Self::Automatic => "",
            Self::Half => "50%",
            Self::Most => "75%",
            Self::Full => "100%",
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Picked(Option<PathBuf>),
    Pasted(Option<Pasted>),
    Caption(String),
    Alt(String),
    Width(Width),
    Insert,
    Cancel,
}

#[derive(Debug)]
pub(crate) struct ImageDialog {
    source: Pasted,
    caption: String,
    alt: String,
    width: Width,
    failure: Option<String>,
}

impl ImageDialog {
    pub(crate) fn new(source: Pasted) -> Self {
        Self {
            source,
            caption: String::new(),
            alt: String::new(),
            width: Width::default(),
            failure: None,
        }
    }

    pub(crate) fn name(&self) -> String {
        match &self.source {
            Pasted::File(file) => file
                .file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned(),
            Pasted::Image(_) => PASTED_NAME.to_owned(),
        }
    }

    pub(crate) fn place(&self, root: &Path) -> Result<(PathBuf, bool), FileError> {
        match &self.source {
            Pasted::File(file) => files::place_image(root, file),
            Pasted::Image(bytes) => files::place_bytes(root, Path::new(PASTED_NAME), bytes),
        }
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Caption(caption) => self.caption = caption,
            Message::Alt(alt) => self.alt = alt,
            Message::Width(width) => self.width = width,
            Message::Picked(_) | Message::Pasted(_) | Message::Insert | Message::Cancel => {}
        }
    }

    pub(crate) fn refuse(&mut self, words: String) {
        self.failure = Some(words);
    }

    pub(crate) fn is_ready(&self) -> bool {
        PlacedImage::is_caption(&self.caption)
    }

    pub(crate) fn placed(&self, file: PathBuf) -> PlacedImage {
        PlacedImage {
            file,
            alt: self.alt.clone(),
            caption: self.caption.clone(),
            width: self.width.code().to_owned(),
        }
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let name = self.name();
        let small = |words: String| text(words).size(font_size::SMALL);
        let is_ready = self.is_ready();
        let field = |value: &str, is_right: bool, change: fn(String) -> Message| {
            text_input("", value)
                .on_input(change)
                .on_submit(Message::Insert)
                .padding([gap::XS, gap::S])
                .style(style::field_or_error(is_right))
        };
        let problem = (!is_ready).then(|| {
            small(localizer.text("image-caption-problem")).style(style::tone(Tone::Danger))
        });
        let caption = column![
            field(&self.caption, is_ready, Message::Caption).id(CAPTION_INPUT),
            small(localizer.text("image-caption-hint")).style(style::muted),
        ]
        .push(problem)
        .spacing(gap::XXS);
        let alt = column![
            field(&self.alt, true, Message::Alt),
            small(localizer.text("image-alt-hint")).style(style::muted),
        ]
        .spacing(gap::XXS);
        let widths = row(Width::ALL.into_iter().map(|width| {
            let words = match width {
                Width::Automatic => localizer.text("image-width-automatic"),
                width => width.code().to_owned(),
            };
            button(small(words))
                .padding([gap::XXS, gap::S])
                .style(style::tab(width == self.width))
                .on_press(Message::Width(width))
                .with_keys()
        }))
        .spacing(gap::XS);
        let failure = self
            .failure
            .clone()
            .map(|words| small(words).style(style::tone(Tone::Danger)));
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("image-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text("image-insert"), style::primary)
                .on_press_maybe(is_ready.then_some(Message::Insert))
                .with_keys(),
        ]
        .spacing(gap::S);
        let card = container(
            column![
                text(localizer.text("image-title"))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::LARGE)
                    .line_height(line_height::LARGE),
                text(name).font(font::MONO).size(font_size::SMALL),
                labelled(localizer.text("image-caption"), caption.into()),
                labelled(localizer.text("image-alt"), alt.into()),
                labelled(localizer.text("image-width"), widths.into()),
            ]
            .push(failure)
            .push(buttons)
            .spacing(gap::M),
        )
        .padding(gap::L)
        .width(DIALOG_WIDTH)
        .style(style::popup);
        dialog(card)
    }
}

fn labelled(label: String, control: Element<'_, Message>) -> Element<'_, Message> {
    row![
        container(text(label))
            .padding(padding::top(gap::XS))
            .width(LABEL_WIDTH),
        container(control).width(Fill)
    ]
    .align_y(Vertical::Top)
    .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn only_the_images_of_typst_are_images() {
        for name in ["cat.PNG", "cat.jpeg", "a/b.svg"] {
            assert!(is_image(Path::new(name)), "{name}");
        }
        for name in ["cat", "cat.avif", "png", "cat.typ"] {
            assert!(!is_image(Path::new(name)), "{name}");
        }
    }

    #[test]
    fn the_dialog_gives_the_image_with_its_values() {
        let mut dialog = ImageDialog::new(Pasted::File(PathBuf::from("photos/cat.png")));
        for message in [
            Message::Caption("The cat".to_owned()),
            Message::Alt("A grey cat".to_owned()),
            Message::Width(Width::Half),
        ] {
            dialog.update(message);
        }

        assert_eq!(
            dialog.placed(PathBuf::from("cat.png")),
            PlacedImage {
                file: PathBuf::from("cat.png"),
                alt: "A grey cat".to_owned(),
                caption: "The cat".to_owned(),
                width: "50%".to_owned(),
            }
        );
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));
        assert!(ui.find("cat.png").is_ok());
        ui.click("Insert").unwrap();
        assert!(matches!(
            ui.into_messages().collect::<Vec<_>>().as_slice(),
            [Message::Insert]
        ));
    }

    #[test]
    fn a_wrong_caption_shows_a_problem_and_cannot_go_in() {
        let mut dialog = ImageDialog::new(Pasted::File(PathBuf::from("cat.png")));
        dialog.update(Message::Caption("The *cat".to_owned()));
        dialog.refuse("The disk is full.".to_owned());

        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(&localizer));

        assert!(ui.find("The disk is full.").is_ok());
        assert!(ui.find(localizer.text("image-caption-problem")).is_ok());
        ui.click("Insert").unwrap();
        assert_eq!(ui.into_messages().count(), 0);
    }
}
