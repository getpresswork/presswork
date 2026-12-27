use std::sync::Arc;

use iced::alignment::Vertical;
use iced::widget::{button, column, row, space};
use iced::{Element, Fill};
use presswork_api::{Edition, LabelStyle, NewEdition, NewWork, PageRange, Work};
use presswork_library::{page_labels, parse_key, propose_key};
use presswork_ocr::{About, about};
use presswork_ui::style;
use presswork_ui::widget::{dialog_button, small_button};
use presswork_ui::widget::{text, text_input};
use presswork_ui::{font_size, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::library_view::Message;

const YEAR_WIDTH: f32 = 96.0;
const LANGUAGE_WIDTH: f32 = 120.0;
pub(crate) const LOOKUP_INPUT: &str = "library-lookup-input";

#[derive(Debug, Clone)]
pub(crate) struct PickedFile {
    pub(crate) name: String,
    pub(crate) bytes: Arc<Vec<u8>>,
    about: About,
}

impl PickedFile {
    pub(crate) fn new(name: &str, bytes: Vec<u8>) -> Self {
        let bytes = Arc::new(bytes);
        Self {
            name: name.to_owned(),
            about: about(Arc::clone(&bytes)),
            bytes,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    Work,
    Edition(Uuid),
    File(Uuid),
}

#[derive(Debug, Default)]
pub(crate) struct Lookup {
    pub(crate) text: String,
    pub(crate) sending: bool,
}

impl Lookup {
    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let ready = !self.sending && !self.text.trim().is_empty();
        let input = text_input(&localizer.text("library-lookup-placeholder"), &self.text)
            .id(LOOKUP_INPUT)
            .on_input(Message::LookupText)
            .on_submit(Message::LookUp)
            .padding([gap::XS + gap::XXS, gap::S])
            .style(style::field);
        let note = if self.sending {
            "library-lookup-wait"
        } else {
            "library-lookup-note"
        };
        column![
            input,
            text(localizer.text(note))
                .size(font_size::SMALL)
                .style(style::muted),
            row![
                space::horizontal(),
                cancel_button(localizer),
                dialog_button(localizer.text("library-lookup-add"), style::primary)
                    .on_press_maybe(ready.then_some(Message::LookUp)),
            ]
            .spacing(gap::S),
        ]
        .spacing(gap::S)
        .into()
    }
}

#[derive(Debug)]
pub(crate) struct PageForm {
    pub(crate) edition: Uuid,
    pub(crate) title: String,
    pub(crate) corrections: Vec<PageRange>,
    page: String,
    start: String,
    style: LabelStyle,
    pub(crate) sending: bool,
}

impl PageForm {
    pub(crate) fn new(title: String, edition: &Edition) -> Self {
        Self {
            edition: edition.id,
            title,
            corrections: edition.corrections.clone(),
            page: String::new(),
            start: "1".to_owned(),
            style: LabelStyle::Arabic,
            sending: false,
        }
    }

    pub(crate) fn correction(&self) -> Option<PageRange> {
        let first_page: u32 = self.page.trim().parse().ok().filter(|page| *page >= 1)?;
        let start: u32 = self.start.trim().parse().ok().filter(|start| *start >= 1)?;
        Some(PageRange {
            first_page,
            style: self.style,
            prefix: String::new(),
            start,
        })
    }

    pub(crate) fn edit(&mut self, message: Message) {
        match message {
            Message::CorrectionPage(page) => self.page = page,
            Message::CorrectionStart(start) => self.start = start,
            Message::CorrectionStyle(style) => self.style = style,
            Message::AddCorrection => {
                if let Some(correction) = self.correction() {
                    self.corrections
                        .retain(|known| known.first_page != correction.first_page);
                    self.corrections.push(correction);
                    self.corrections.sort_by_key(|known| known.first_page);
                    self.page.clear();
                }
            }
            Message::RemoveCorrection(index) if index < self.corrections.len() => {
                self.corrections.remove(index);
            }
            _ => {}
        }
    }

    pub(crate) fn heading(&self, localizer: &Localizer) -> String {
        let mut args = FluentArgs::new();
        args.set("title", self.title.clone());
        localizer.format("library-page-map-title", &args)
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut content = column![].spacing(gap::S);
        if self.corrections.is_empty() {
            content = content.push(
                text(localizer.text("library-page-map-empty"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        for (index, correction) in self.corrections.iter().enumerate() {
            let mut args = FluentArgs::new();
            args.set("page", correction.first_page);
            args.set("label", printed(correction));
            content = content.push(
                row![
                    text(localizer.format("library-correction", &args)).size(font_size::SMALL),
                    space::horizontal(),
                    small_button(localizer.text("library-correction-remove"), style::ghost)
                        .on_press(Message::RemoveCorrection(index)),
                ]
                .align_y(Vertical::Center),
            );
        }
        let number = |label: &str, value: &'a str, on_input: fn(String) -> Message| {
            field(localizer.text(label), "", value, on_input).width(YEAR_WIDTH)
        };
        let style_button = |label: &str, style: LabelStyle| {
            button(text(localizer.text(label)).size(font_size::SMALL))
                .padding([gap::XS, gap::S])
                .style(style::tab(self.style == style))
                .on_press(Message::CorrectionStyle(style))
        };
        content
            .push(
                row![
                    number(
                        "library-correction-page",
                        &self.page,
                        Message::CorrectionPage
                    ),
                    number(
                        "library-correction-start",
                        &self.start,
                        Message::CorrectionStart
                    ),
                ]
                .spacing(gap::S),
            )
            .push(
                row![
                    style_button("library-style-arabic", LabelStyle::Arabic),
                    style_button("library-style-lower-roman", LabelStyle::LowerRoman),
                    style_button("library-style-upper-roman", LabelStyle::UpperRoman),
                    space::horizontal(),
                    small_button(localizer.text("library-correction-add"), style::secondary)
                        .on_press_maybe(self.correction().map(|_| Message::AddCorrection)),
                ]
                .spacing(gap::XS)
                .align_y(Vertical::Center),
            )
            .push(
                row![
                    space::horizontal(),
                    cancel_button(localizer),
                    dialog_button(localizer.text("library-page-map-save"), style::primary)
                        .on_press_maybe((!self.sending).then_some(Message::SavePageMap)),
                ]
                .spacing(gap::S),
            )
            .into()
    }
}

#[derive(Debug)]
pub(crate) struct Draft {
    pub(crate) target: Target,
    pub(crate) file: PickedFile,
    title: String,
    creators: String,
    key: String,
    key_changed: bool,
    year: String,
    publisher: String,
    language: String,
    translators: String,
    pub(crate) edition: Option<Uuid>,
    pub(crate) sending: bool,
}

impl Draft {
    pub(crate) fn new(target: Target, file: PickedFile) -> Self {
        let title = file
            .about
            .title
            .clone()
            .unwrap_or_else(|| title_of(&file.name));
        let edition = match target {
            Target::File(edition) => Some(edition),
            Target::Work | Target::Edition(_) => None,
        };
        Self {
            target,
            key: propose_key(&title),
            creators: file.about.creators.join("; "),
            file,
            title,
            key_changed: false,
            year: String::new(),
            publisher: String::new(),
            language: String::new(),
            translators: String::new(),
            edition,
            sending: false,
        }
    }

    pub(crate) fn new_edition(&self) -> Option<NewEdition> {
        let year = match self.year.trim() {
            "" => None,
            year => Some(year.parse().ok()?),
        };
        Some(NewEdition {
            year,
            publisher: self.publisher.trim().to_owned(),
            language: self.language.trim().to_owned(),
            translators: names(&self.translators),
        })
    }

    pub(crate) fn new_work(&self) -> Option<NewWork> {
        let title = self.title.trim();
        if title.is_empty() {
            return None;
        }
        Some(NewWork {
            key: parse_key(&self.key).ok()?.to_owned(),
            title: title.to_owned(),
            creators: names(&self.creators),
            edition: self.new_edition()?,
            entry: String::new(),
        })
    }

    pub(crate) fn ready(&self) -> bool {
        !self.sending
            && match self.target {
                Target::Work => self.new_work().is_some(),
                Target::Edition(_) => self.new_edition().is_some(),
                Target::File(_) => true,
            }
    }

    pub(crate) fn edit(&mut self, message: Message) {
        match message {
            Message::Title(title) => {
                if !self.key_changed {
                    self.key = propose_key(&title);
                }
                self.title = title;
            }
            Message::Key(key) => {
                self.key = key;
                self.key_changed = true;
            }
            Message::Creators(creators) => self.creators = creators,
            Message::Year(year) => self.year = year,
            Message::Publisher(publisher) => self.publisher = publisher,
            Message::Language(language) => self.language = language,
            Message::Translators(translators) => self.translators = translators,
            _ => {}
        }
    }

    pub(crate) fn heading(&self, works: &[Work], localizer: &Localizer) -> String {
        let Target::Edition(work) = self.target else {
            return self.file.name.clone();
        };
        let title = works
            .iter()
            .find(|known| known.id == work)
            .map_or_else(String::new, |known| known.title.clone());
        let mut args = FluentArgs::new();
        args.set("title", title);
        args.set("file", self.file.name.clone());
        localizer.format("library-form-new-edition", &args)
    }

    pub(crate) fn view<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let mut form = column![].spacing(gap::S);
        if self.target == Target::Work {
            form = form
                .push(field(
                    localizer.text("library-form-title"),
                    "",
                    &self.title,
                    Message::Title,
                ))
                .push(field(
                    localizer.text("library-form-creators"),
                    &localizer.text("library-form-creators-example"),
                    &self.creators,
                    Message::Creators,
                ));
        }
        if !matches!(self.target, Target::File(_)) {
            form = form.push(self.edition_fields(localizer));
        }
        if self.target == Target::Work {
            form = form.push(field(
                localizer.text("library-form-key"),
                "",
                &self.key,
                Message::Key,
            ));
        }
        form.push(self.actions(localizer)).into()
    }

    fn edition_fields<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let year = field(
            localizer.text("library-form-year"),
            "",
            &self.year,
            Message::Year,
        );
        let publisher = field(
            localizer.text("library-form-publisher"),
            "",
            &self.publisher,
            Message::Publisher,
        );
        let language = field(
            localizer.text("library-form-language"),
            "",
            &self.language,
            Message::Language,
        );
        column![
            row![
                year.width(YEAR_WIDTH),
                publisher,
                language.width(LANGUAGE_WIDTH)
            ]
            .spacing(gap::S),
            field(
                localizer.text("library-form-translators"),
                &localizer.text("library-form-translators-example"),
                &self.translators,
                Message::Translators,
            ),
        ]
        .spacing(gap::S)
        .into()
    }

    fn actions<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        if self.sending {
            return text(localizer.text("library-uploading"))
                .style(style::muted)
                .into();
        }
        row![
            space::horizontal(),
            cancel_button(localizer),
            dialog_button(localizer.text("library-form-add"), style::primary)
                .on_press_maybe(self.ready().then_some(Message::Upload)),
        ]
        .spacing(gap::S)
        .into()
    }
}

fn field<'a>(
    label: String,
    placeholder: &str,
    value: &'a str,
    on_input: fn(String) -> Message,
) -> iced::widget::Column<'a, Message> {
    column![
        text(label).size(font_size::SMALL).style(style::muted),
        text_input(placeholder, value)
            .on_input(on_input)
            .padding([gap::XS + gap::XXS, gap::S])
            .style(style::field),
    ]
    .spacing(gap::XXS)
    .width(Fill)
}

fn cancel_button<'a>(localizer: &Localizer) -> Element<'a, Message> {
    dialog_button(localizer.text("library-form-cancel"), style::secondary)
        .on_press(Message::Cancel)
        .into()
}

fn printed(correction: &PageRange) -> String {
    page_labels(&[], std::slice::from_ref(correction), correction.first_page)
        .pop()
        .unwrap_or_default()
}

fn names(text: &str) -> Vec<String> {
    text.split(';')
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect()
}

fn title_of(file_name: &str) -> String {
    let stem = file_name
        .strip_suffix(".pdf")
        .or_else(|| file_name.strip_suffix(".PDF"))
        .unwrap_or(file_name);
    stem.replace(['_', '-'], " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_name_gives_a_title_without_its_ending() {
        for (name, title) in [
            ("field_notes-2019.pdf", "field notes 2019"),
            ("SCAN.PDF", "SCAN"),
            ("notes", "notes"),
        ] {
            assert_eq!(title_of(name), title);
        }
    }

    #[test]
    fn a_draft_that_goes_to_the_server_is_not_ready_again() {
        let file = PickedFile::new("notes.pdf", vec![0; 10]);
        let mut draft = Draft::new(Target::Work, file);
        assert!(draft.ready());

        draft.sending = true;

        assert!(!draft.ready());
    }
}
