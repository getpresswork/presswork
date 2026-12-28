use std::path::{Path, PathBuf};

use iced::widget::{column, container, row, space};
use iced::{Element, Fill, padding};
use presswork_project::{
    Colors, ExportFormat, ExportProfile, Length, Manifest, PDF_ACCESSIBLE, PDF_ARCHIVES,
    PDF_PRINTER, PDF_VERSIONS, PageSize, ProfileChange, ProfileProblem, standard_label,
};
use presswork_ui::control::WithKeys as _;
use presswork_ui::footer::with_footer;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, dialog, dialog_button, scrollable};
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};

use crate::admin_panel::Choice;
use crate::i18n::{FluentArgs, Localizer};

pub(crate) const NAME_INPUT: &str = "export-form-name";
const DIALOG_WIDTH: f32 = 600.0;
const LABEL_WIDTH: f32 = 180.0;
const FORM_HEIGHT: f32 = 480.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 65] = [
    "export-form-printer",
    "export-form-printer-on",
    "export-form-printer-hint",
    "export-form-icc",
    "export-form-icc-hint",
    "export-form-icc-missing",
    "export-form-icc-problem",
    "export-form-safe-margin",
    "export-form-safe-margin-hint",
    "export-form-ink",
    "export-form-ink-hint",
    "export-form-ink-problem",
    "export-form-main",
    "export-form-main-hint",
    "export-form-main-problem",
    "export-form-add-title",
    "export-form-edit-title",
    "export-form-cancel",
    "export-form-save",
    "export-form-name",
    "export-form-name-hint",
    "export-form-format",
    "export-form-format-pdf",
    "export-form-format-png",
    "export-form-format-svg",
    "export-form-format-epub",
    "export-form-cover",
    "export-form-cover-hint",
    "export-form-cover-problem",
    "export-form-output",
    "export-form-output-hint",
    "export-form-output-pages-hint",
    "export-form-ppi",
    "export-form-ppi-hint",
    "export-form-version",
    "export-form-version-any",
    "export-form-archive",
    "export-form-archive-none",
    "export-form-archive-hint",
    "export-form-accessible",
    "export-form-accessible-on",
    "export-form-accessible-hint",
    "export-form-checks",
    "export-form-checks-hint",
    "export-form-image-ppi",
    "export-form-image-ppi-hint",
    "export-form-page-size",
    "export-form-page-size-hint",
    "export-form-bleed",
    "export-form-bleed-hint",
    "export-form-bleed-problem",
    "export-form-colors",
    "export-form-colors-any",
    "export-form-colors-cmyk",
    "export-form-colors-gray",
    "export-form-no-name",
    "export-form-name-used",
    "export-form-output-outside",
    "export-form-output-name",
    "export-form-output-extension",
    "export-form-output-shared",
    "export-form-standards-problem",
    "export-form-standards-dropped",
    "export-form-ppi-problem",
    "export-form-page-size-problem",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Field {
    Name,
    Format,
    Main,
    Output,
    Ppi,
    Version,
    Archive,
    ImagePpi,
    PageSize,
    Bleed,
    SafeMargin,
    Ink,
    Colors,
    Icc,
    Cover,
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Set(Field, String),
    Accessible(bool),
    Printer(bool),
    Save,
    Cancel,
}

#[derive(Debug)]
pub(crate) struct ExportForm {
    index: Option<usize>,
    original: ExportProfile,
    others: Vec<ExportProfile>,
    main: PathBuf,
    document: String,
    name: String,
    format: ExportFormat,
    output: String,
    ppi: String,
    version: String,
    archive: String,
    accessible: bool,
    printer: bool,
    icc: String,
    image_ppi: String,
    page_size: String,
    bleed: String,
    safe_margin: String,
    ink: String,
    colors: Option<Colors>,
    cover: String,
    tried: bool,
}

type Trouble = (Field, &'static str);

impl ExportForm {
    pub(crate) fn add(manifest: &Manifest) -> Self {
        Self::new(
            None,
            ExportProfile::named("", ExportFormat::Pdf),
            manifest.export_profiles(),
            &manifest.main,
        )
    }

    pub(crate) fn edit(manifest: &Manifest, index: usize) -> Option<Self> {
        let mut others = manifest.export_profiles();
        if index >= others.len() {
            return None;
        }
        let original = others.remove(index);
        Some(Self::new(Some(index), original, others, &manifest.main))
    }

    fn new(
        index: Option<usize>,
        original: ExportProfile,
        others: Vec<ExportProfile>,
        main: &Path,
    ) -> Self {
        let among = |names: &[&str]| {
            original
                .standards
                .iter()
                .find(|standard| names.contains(&standard.as_str()))
                .cloned()
                .unwrap_or_default()
        };
        let number = |number: Option<u32>| number.map_or_else(String::new, |ppi| ppi.to_string());
        let length = |length: Option<Length>| length.map_or_else(String::new, |it| it.to_string());
        Self {
            index,
            name: original.name.clone(),
            format: original.format,
            document: original
                .main
                .as_deref()
                .map_or_else(String::new, shown_path),
            output: original
                .output
                .as_deref()
                .map_or_else(String::new, shown_path),
            ppi: number(original.ppi),
            version: among(&PDF_VERSIONS),
            archive: among(&PDF_ARCHIVES),
            accessible: !among(&[PDF_ACCESSIBLE]).is_empty(),
            printer: !among(&[PDF_PRINTER]).is_empty(),
            icc: original
                .icc_profile
                .as_deref()
                .map_or_else(String::new, shown_path),
            image_ppi: number(original.image_ppi),
            page_size: original.page_size_text().unwrap_or_default(),
            bleed: length(original.bleed),
            safe_margin: length(original.safe_margin),
            ink: number(original.max_ink),
            colors: original.colors,
            cover: original
                .cover
                .as_deref()
                .map_or_else(String::new, shown_path),
            main: main.to_path_buf(),
            tried: false,
            original,
            others,
        }
    }

    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Set(field, text) => self.set(field, text),
            Message::Accessible(on) => self.accessible = on,
            Message::Printer(on) => self.printer = on,
            Message::Save | Message::Cancel => {}
        }
    }

    fn set(&mut self, field: Field, text: String) {
        match field {
            Field::Name => self.name = text,
            Field::Format => self.set_format(&text),
            Field::Main => self.document = text,
            Field::Output => self.output = text,
            Field::Ppi => self.ppi = text,
            Field::Version => self.version = text,
            Field::Archive => self.archive = text,
            Field::ImagePpi => self.image_ppi = text,
            Field::PageSize => self.page_size = text,
            Field::Bleed => self.bleed = text,
            Field::SafeMargin => self.safe_margin = text,
            Field::Ink => self.ink = text,
            Field::Icc => self.icc = text,
            Field::Cover => self.cover = text,
            Field::Colors => {
                self.colors = COLORS
                    .into_iter()
                    .find(|(name, ..)| *name == text)
                    .and_then(|(_, colors, _)| colors);
            }
        }
    }

    fn set_format(&mut self, name: &str) {
        let Some((format, _)) = FORMATS
            .into_iter()
            .find(|(format, _)| format.extension() == name)
        else {
            return;
        };
        let old = format!(".{}", self.format.extension());
        let changed = self
            .output
            .trim()
            .strip_suffix(&old)
            .map(|stem| format!("{stem}.{name}"));
        if let Some(output) = changed {
            self.output = output;
        }
        self.format = format;
    }

    pub(crate) fn change(&mut self) -> Option<ProfileChange> {
        self.tried = true;
        let (profile, troubles) = self.read();
        troubles.is_empty().then_some(match self.index {
            Some(index) => ProfileChange::Edit(index, profile),
            None => ProfileChange::Add(profile),
        })
    }

    fn standards(&self) -> Vec<String> {
        let accessible = self.accessible.then(|| PDF_ACCESSIBLE.to_owned());
        let printer = self.printer.then(|| PDF_PRINTER.to_owned());
        let chosen: Vec<String> = [self.version.clone(), self.archive.clone()]
            .into_iter()
            .filter(|name| !name.is_empty())
            .chain(accessible)
            .chain(printer)
            .collect();
        let old = &self.original.standards;
        if chosen.len() == old.len() && chosen.iter().all(|name| old.contains(name)) {
            return old.clone();
        }
        chosen
    }

    fn dropped(&self, localizer: &Localizer) -> Option<String> {
        let kept = self.standards();
        let dropped: Vec<&str> = self
            .original
            .standards
            .iter()
            .map(String::as_str)
            .filter(|name| !shows_standard(name) && !kept.iter().any(|kept| kept == name))
            .collect();
        (!dropped.is_empty()).then(|| {
            let mut args = FluentArgs::new();
            args.set("standards", dropped.join(", "));
            localizer.format("export-form-standards-dropped", &args)
        })
    }

    fn read(&self) -> (ExportProfile, Vec<Trouble>) {
        let keeps_format = self.format == self.original.format;
        let mut troubles = Vec::new();
        let ppi = if self.format == ExportFormat::Png {
            number(Field::Ppi, &self.ppi, &mut troubles)
        } else {
            self.original.ppi.filter(|_| keeps_format)
        };
        let image_ppi = number(Field::ImagePpi, &self.image_ppi, &mut troubles);
        let standards = if self.format == ExportFormat::Pdf {
            self.standards()
        } else if keeps_format {
            self.original.standards.clone()
        } else {
            Vec::new()
        };
        let size = self.page_size.trim();
        let page_size = PageSize::parse(size).ok();
        if page_size.is_none() && !size.is_empty() {
            troubles.push((Field::PageSize, "export-form-page-size-problem"));
        }
        let bleed = length(Field::Bleed, &self.bleed, &mut troubles);
        let safe_margin = length(Field::SafeMargin, &self.safe_margin, &mut troubles);
        let max_ink = number(Field::Ink, &self.ink, &mut troubles);
        let path = |text: &str| {
            let text = text.trim();
            (!text.is_empty()).then(|| PathBuf::from(text.replace('\\', "/")))
        };
        let cover = path(&self.cover).filter(|_| self.format == ExportFormat::Epub);
        let icc_profile =
            path(&self.icc).filter(|_| self.printer && self.format == ExportFormat::Pdf);
        let profile = ExportProfile {
            name: self.name.trim().to_owned(),
            format: self.format,
            main: path(&self.document),
            standards,
            output: path(&self.output),
            ppi,
            image_ppi,
            page_size,
            colors: self.colors,
            bleed,
            safe_margin,
            max_ink,
            icc_profile,
            cover,
        };
        let problems = profile.problems(&self.others, &self.main);
        troubles.extend(problems.into_iter().map(trouble));
        (profile, troubles)
    }

    fn shown_troubles(&self, troubles: Vec<Trouble>) -> Vec<Trouble> {
        troubles
            .into_iter()
            .filter(|(_, id)| {
                self.tried || !["export-form-no-name", "export-form-icc-missing"].contains(id)
            })
            .collect()
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        failure: Option<String>,
    ) -> Element<'a, Message> {
        let title = if self.index.is_some() {
            "export-form-edit-title"
        } else {
            "export-form-add-title"
        };
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("export-form-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text("export-form-save"), style::primary)
                .on_press(Message::Save)
                .with_keys(),
        ]
        .spacing(gap::S);
        let body = column![
            text(localizer.text(title))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            container(scrollable(self.lines(localizer))).max_height(FORM_HEIGHT),
        ]
        .spacing(gap::M);
        let footer = column![]
            .push(failure.map(danger))
            .push(buttons)
            .spacing(gap::M);
        let card = container(with_footer(body, footer))
            .padding(gap::L)
            .width(DIALOG_WIDTH)
            .style(style::popup);
        dialog(card)
    }

    fn lines<'a>(&'a self, localizer: &Localizer) -> Element<'a, Message> {
        let (profile, troubles) = self.read();
        let lines = Lines {
            localizer,
            troubles: self.shown_troubles(troubles),
            extension: self.format.extension(),
        };
        let files = profile.template(&self.main);
        let shared = self
            .others
            .iter()
            .find(|other| other.template(&self.main) == files)
            .map(|other| {
                let mut args = FluentArgs::new();
                args.set("profile", other.name.clone());
                let words = localizer.format("export-form-output-shared", &args);
                text(words)
                    .size(font_size::SMALL)
                    .style(style::tone(Tone::Warning))
            });
        let by_default = ExportProfile {
            output: None,
            ..profile
        };
        let output = column![lines.input(
            Field::Output,
            &shown_path(&by_default.template(&self.main)),
            &self.output
        )]
        .push(shared)
        .spacing(gap::XXS);
        let formats = FORMATS
            .into_iter()
            .map(|(format, id)| choice(format.extension(), localizer.text(id)))
            .collect();
        let output_hint = match self.format {
            ExportFormat::Pdf | ExportFormat::Epub => "export-form-output-hint",
            ExportFormat::Png | ExportFormat::Svg => "export-form-output-pages-hint",
        };
        let mut content = column![
            lines.line(
                Field::Name,
                Some("export-form-name-hint"),
                lines.input(Field::Name, "", &self.name)
            ),
            lines.line(
                Field::Format,
                None,
                pick(Field::Format, formats, self.format.extension())
            ),
            lines.line(
                Field::Main,
                Some("export-form-main-hint"),
                lines.input(Field::Main, &shown_path(&self.main), &self.document),
            ),
            lines.line(Field::Output, Some(output_hint), output.into()),
        ]
        .spacing(gap::M);
        match self.format {
            ExportFormat::Pdf => {
                for line in self.printer_lines(&lines) {
                    content = content.push(line);
                }
                for line in self.standard_lines(&lines) {
                    content = content.push(line);
                }
                content = content.push(self.dropped(localizer).map(danger));
            }
            ExportFormat::Png => {
                content = content.push(lines.line(
                    Field::Ppi,
                    Some("export-form-ppi-hint"),
                    lines.input(Field::Ppi, "144", &self.ppi),
                ));
            }
            ExportFormat::Svg => {}
            ExportFormat::Epub => {
                return content
                    .push(lines.line(
                        Field::Cover,
                        Some("export-form-cover-hint"),
                        lines.input(Field::Cover, "cover.png", &self.cover),
                    ))
                    .into();
            }
        }
        content.push(self.check_lines(&lines)).into()
    }

    fn printer_lines<'a>(&'a self, lines: &Lines<'_>) -> Vec<Element<'a, Message>> {
        let switch = lines.switch(
            "export-form-printer",
            "export-form-printer-on",
            "export-form-printer-hint",
            self.printer,
            Message::Printer,
        );
        if !self.printer {
            return vec![switch];
        }
        let icc = lines.line(
            Field::Icc,
            Some("export-form-icc-hint"),
            lines.input(Field::Icc, "print/PSOcoated_v3.icc", &self.icc),
        );
        vec![switch, icc]
    }

    fn standard_lines<'a>(&'a self, lines: &Lines<'_>) -> [Element<'a, Message>; 3] {
        let words = |id: &str| lines.localizer.text(id);
        let names = |none: &str, names: &[&'static str]| -> Vec<Choice<&'static str>> {
            std::iter::once(choice("", words(none)))
                .chain(
                    names
                        .iter()
                        .copied()
                        .map(|name| choice(name, standard_label(name))),
                )
                .collect()
        };
        [
            lines.line(
                Field::Archive,
                Some("export-form-archive-hint"),
                pick(
                    Field::Archive,
                    names("export-form-archive-none", &PDF_ARCHIVES),
                    &self.archive,
                ),
            ),
            lines.switch(
                "export-form-accessible",
                "export-form-accessible-on",
                "export-form-accessible-hint",
                self.accessible,
                Message::Accessible,
            ),
            lines.line(
                Field::Version,
                None,
                pick(
                    Field::Version,
                    names("export-form-version-any", &PDF_VERSIONS),
                    &self.version,
                ),
            ),
        ]
    }

    fn check_lines<'a>(&'a self, lines: &Lines<'_>) -> Element<'a, Message> {
        let selected = COLORS
            .into_iter()
            .find(|(_, colors, _)| *colors == self.colors)
            .map_or("", |(name, ..)| name);
        let colors = COLORS
            .into_iter()
            .map(|(name, _, id)| choice(name, lines.localizer.text(id)))
            .collect();
        column![
            text(lines.localizer.text("export-form-checks")).font(font::UI_SEMIBOLD),
            muted(lines.localizer.text("export-form-checks-hint")),
            lines.line(
                Field::PageSize,
                Some("export-form-page-size-hint"),
                lines.input(Field::PageSize, "148mm x 210mm", &self.page_size),
            ),
            lines.line(
                Field::Bleed,
                Some("export-form-bleed-hint"),
                lines.input(Field::Bleed, "3mm", &self.bleed),
            ),
            lines.line(
                Field::SafeMargin,
                Some("export-form-safe-margin-hint"),
                lines.input(Field::SafeMargin, "10mm", &self.safe_margin),
            ),
            lines.line(
                Field::Ink,
                Some("export-form-ink-hint"),
                lines.input(Field::Ink, "240", &self.ink),
            ),
            lines.line(
                Field::ImagePpi,
                Some("export-form-image-ppi-hint"),
                lines.input(Field::ImagePpi, "300", &self.image_ppi),
            ),
            lines.line(Field::Colors, None, pick(Field::Colors, colors, selected)),
        ]
        .spacing(gap::M)
        .into()
    }
}

const FORMATS: [(ExportFormat, &str); 4] = [
    (ExportFormat::Pdf, "export-form-format-pdf"),
    (ExportFormat::Png, "export-form-format-png"),
    (ExportFormat::Svg, "export-form-format-svg"),
    (ExportFormat::Epub, "export-form-format-epub"),
];

const COLORS: [(&str, Option<Colors>, &str); 3] = [
    ("", None, "export-form-colors-any"),
    ("cmyk", Some(Colors::Cmyk), "export-form-colors-cmyk"),
    ("gray", Some(Colors::Gray), "export-form-colors-gray"),
];

struct Lines<'l> {
    localizer: &'l Localizer,
    troubles: Vec<Trouble>,
    extension: &'static str,
}

impl Lines<'_> {
    fn trouble(&self, field: Field) -> Option<&'static str> {
        self.troubles
            .iter()
            .find(|(place, _)| *place == field)
            .map(|(_, id)| *id)
    }

    fn input<'a>(&self, field: Field, placeholder: &str, value: &str) -> Element<'a, Message> {
        let input = text_input(placeholder, value)
            .on_input(move |text| Message::Set(field, text))
            .on_submit(Message::Save)
            .padding([gap::XS, gap::S])
            .style(style::field_or_error(self.trouble(field).is_none()));
        if field == Field::Name {
            return input.id(NAME_INPUT).into();
        }
        input.into()
    }

    fn switch<'a>(
        &self,
        label: &str,
        words: &str,
        hint: &str,
        is_on: bool,
        message: fn(bool) -> Message,
    ) -> Element<'a, Message> {
        row![
            text(self.localizer.text(label)).width(LABEL_WIDTH),
            column![
                checkbox(is_on)
                    .label(self.localizer.text(words))
                    .on_toggle(message)
                    .with_keys(),
                muted(self.localizer.text(hint)),
            ]
            .spacing(gap::XXS)
            .width(Fill),
        ]
        .into()
    }

    fn line<'a>(
        &self,
        field: Field,
        hint: Option<&str>,
        control: Element<'a, Message>,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("extension", self.extension);
        let trouble = self
            .trouble(field)
            .map(|id| danger(self.localizer.format(id, &args)));
        // The problem takes the place of the hint, so that the fields below
        // stay where they are.
        let below = trouble.or_else(|| hint.map(|id| muted(self.localizer.text(id))));
        row![
            container(text(self.localizer.text(label_id(field))))
                .padding(padding::top(gap::XS))
                .width(LABEL_WIDTH),
            column![control].push(below).spacing(gap::XXS).width(Fill),
        ]
        .into()
    }
}

fn muted<'a>(words: String) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::muted)
        .into()
}

fn danger<'a>(words: String) -> Element<'a, Message> {
    let words = text(words)
        .size(font_size::SMALL)
        .style(style::tone(Tone::Danger));
    presswork_ui::focus::problem(words)
}

fn choice(value: &'static str, name: String) -> Choice<&'static str> {
    Choice { value, name }
}

fn pick<'a>(
    field: Field,
    choices: Vec<Choice<&'static str>>,
    selected: &str,
) -> Element<'a, Message> {
    let selected = choices
        .iter()
        .find(|choice| choice.value == selected)
        .cloned();
    pick_list(choices, selected, move |choice| {
        Message::Set(field, choice.value.to_owned())
    })
    .padding([gap::XS, gap::S])
    .width(Fill)
    .style(style::choice)
    .menu_style(style::choices)
    .with_keys()
}

fn shows_standard(name: &str) -> bool {
    PDF_VERSIONS.contains(&name)
        || PDF_ARCHIVES.contains(&name)
        || [PDF_ACCESSIBLE, PDF_PRINTER].contains(&name)
}

fn shown_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

fn number(field: Field, text: &str, troubles: &mut Vec<Trouble>) -> Option<u32> {
    let text = text.trim();
    let number = text.parse::<u32>().ok();
    if number.is_none() && !text.is_empty() {
        let id = if field == Field::Ink {
            "export-form-ink-problem"
        } else {
            "export-form-ppi-problem"
        };
        troubles.push((field, id));
    }
    number
}

fn length(field: Field, text: &str, troubles: &mut Vec<Trouble>) -> Option<Length> {
    let text = text.trim();
    let length = Length::parse(text).ok();
    if length.is_none() && !text.is_empty() {
        troubles.push((field, "export-form-bleed-problem"));
    }
    length
}

fn trouble(problem: ProfileProblem) -> Trouble {
    match problem {
        ProfileProblem::NoName => (Field::Name, "export-form-no-name"),
        ProfileProblem::NameUsed => (Field::Name, "export-form-name-used"),
        ProfileProblem::MainOutside => (Field::Main, "export-form-main-problem"),
        ProfileProblem::OutputOutside => (Field::Output, "export-form-output-outside"),
        ProfileProblem::OutputName => (Field::Output, "export-form-output-name"),
        ProfileProblem::OutputExtension => (Field::Output, "export-form-output-extension"),
        ProfileProblem::CoverOutside => (Field::Cover, "export-form-cover-problem"),
        ProfileProblem::IccOutside => (Field::Icc, "export-form-icc-problem"),
        ProfileProblem::NoIccProfile => (Field::Icc, "export-form-icc-missing"),
        ProfileProblem::Ink => (Field::Ink, "export-form-ink-problem"),
        ProfileProblem::Standards => (Field::Archive, "export-form-standards-problem"),
        ProfileProblem::Ppi => (Field::Ppi, "export-form-ppi-problem"),
        ProfileProblem::ImagePpi => (Field::ImagePpi, "export-form-ppi-problem"),
    }
}

/// The identifier of the text about a problem.
pub(crate) fn problem_id(problem: ProfileProblem) -> &'static str {
    trouble(problem).1
}

fn label_id(field: Field) -> &'static str {
    match field {
        Field::Name => "export-form-name",
        Field::Format => "export-form-format",
        Field::Main => "export-form-main",
        Field::Output => "export-form-output",
        Field::Ppi => "export-form-ppi",
        Field::Version => "export-form-version",
        Field::Archive => "export-form-archive",
        Field::ImagePpi => "export-form-image-ppi",
        Field::PageSize => "export-form-page-size",
        Field::Bleed => "export-form-bleed",
        Field::SafeMargin => "export-form-safe-margin",
        Field::Ink => "export-form-ink",
        Field::Colors => "export-form-colors",
        Field::Icc => "export-form-icc",
        Field::Cover => "export-form-cover",
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::chrome::fits_smallest_window;

    const PRINT: &str = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\n\
        standards = [\"ua-1\", \"a-2b\"]\noutput = \"out/book.pdf\"\nimage-ppi = 300\n\
        page-size = \"148mm x 210mm\"\ncolors = \"cmyk\"\n\n\
        [[export]]\nname = \"pages\"\nformat = \"png\"\n";

    #[test]
    fn an_epub_profile_asks_only_for_its_cover() {
        let localizer = Localizer::english();
        let mut form = edit(0);
        form.update(Message::Set(Field::Format, "epub".to_owned()));
        assert_eq!(form.output, "out/book.epub");
        form.update(Message::Set(Field::Cover, "../cover.png".to_owned()));

        let mut ui = simulator(form.view(&localizer, None));
        assert!(ui.find("Cover image").is_ok());
        assert!(ui.find("Bleed").is_err());
        assert!(
            ui.find("The cover image must be in the project folder.")
                .is_ok()
        );
        drop(ui);
        assert!(form.change().is_none());

        form.update(Message::Set(Field::Cover, "art\\cover.png".to_owned()));
        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("the form is correct");
        };
        assert_eq!(profile.cover, Some(PathBuf::from("art/cover.png")));
        assert_eq!(profile.standards, Vec::<String>::new());
    }

    #[test]
    fn the_checks_for_the_printer_go_into_the_profile() {
        let mut form = edit(0);
        set(&mut form, Field::SafeMargin, "wide");
        set(&mut form, Field::Ink, "40");
        assert!(shows(&form, "Write a number between 100 and 400."));
        assert!(form.change().is_none());

        set(&mut form, Field::SafeMargin, "0.5in");
        set(&mut form, Field::Ink, "240");

        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("the form is correct");
        };
        assert_eq!(profile.safe_margin, Some(Length::parse("0.5in").unwrap()));
        assert_eq!(profile.max_ink, Some(240));
    }

    #[test]
    fn a_profile_can_export_a_different_document() {
        let mut form = edit(0);
        set(&mut form, Field::Main, "../cover.typ");
        assert!(shows(&form, "The document must be in the project folder."));
        assert!(form.change().is_none());

        set(&mut form, Field::Main, "cover.typ");

        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("the form is correct");
        };
        assert_eq!(profile.main, Some(PathBuf::from("cover.typ")));
    }

    fn manifest() -> Manifest {
        Manifest::parse(PRINT).unwrap()
    }

    fn edit(index: usize) -> ExportForm {
        ExportForm::edit(&manifest(), index).unwrap()
    }

    fn set(form: &mut ExportForm, field: Field, text: &str) {
        form.update(Message::Set(field, text.to_owned()));
    }

    fn shows(form: &ExportForm, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(form.view(&localizer, None)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_form_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn a_form_without_a_change_gives_the_same_profile() {
        for (index, profile) in manifest().exports.into_iter().enumerate() {
            assert_eq!(
                edit(index).change(),
                Some(ProfileChange::Edit(index, profile))
            );
        }
        assert!(ExportForm::edit(&manifest(), 2).is_none());
    }

    #[test]
    fn a_new_profile_needs_a_name() {
        let mut form = ExportForm::add(&manifest());
        let problem = "Write a name for the profile.";
        assert!(!shows(&form, problem));

        assert_eq!(form.change(), None);
        assert!(shows(&form, problem));

        set(&mut form, Field::Name, " screen ");
        assert_eq!(
            form.change(),
            Some(ProfileChange::Add(ExportProfile::named(
                "screen",
                ExportFormat::Pdf
            )))
        );
    }

    #[test]
    fn a_value_that_is_not_valid_shows_its_problem_and_gives_no_change() {
        for (field, text, problem) in [
            (
                Field::Name,
                "pages",
                "A different profile has this name. Write a different name.",
            ),
            (
                Field::Output,
                "../book.pdf",
                "This path is outside the project folder. Write a path in the project folder.",
            ),
            (
                Field::Output,
                "out/book.png",
                "The name of the file must end with .pdf.",
            ),
            (
                Field::Archive,
                "a-4",
                "These PDF standards do not agree. Select a different standard or a different PDF version.",
            ),
            (
                Field::ImagePpi,
                "fine",
                "Write a whole number from 1 to 65535.",
            ),
            (
                Field::ImagePpi,
                "0",
                "Write a whole number from 1 to 65535.",
            ),
            (Field::PageSize, "a5", "Write it as 148mm x 210mm."),
            (Field::Bleed, "wide", "Write it as 3mm or 0.125in."),
        ] {
            let mut form = edit(0);
            set(&mut form, field, text);

            assert!(shows(&form, problem), "{field:?} {text}");
            assert_eq!(form.change(), None, "{field:?} {text}");
        }
    }

    #[test]
    fn the_choices_go_into_the_profile() {
        let mut form = edit(0);

        set(&mut form, Field::Colors, "gray");
        set(&mut form, Field::Archive, "");
        set(&mut form, Field::Version, "1.7");
        set(&mut form, Field::ImagePpi, "");
        set(&mut form, Field::PageSize, "6in x 9in");
        set(&mut form, Field::Bleed, "0.125in");

        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("no change");
        };
        assert_eq!(profile.colors, Some(Colors::Gray));
        assert_eq!(profile.standards, ["1.7", "ua-1"]);
        assert_eq!(profile.image_ppi, None);
        assert_eq!(profile.page_size, PageSize::parse("6in x 9in").ok());
        assert_eq!(profile.bleed, Length::parse("0.125in").ok());
    }

    #[test]
    fn a_file_for_a_printer_needs_an_icc_profile() {
        let mut form = edit(0);
        assert!(!shows(&form, "ICC profile"));

        form.update(Message::Accessible(false));
        set(&mut form, Field::Archive, "");
        form.update(Message::Printer(true));
        let words = "PDF/X-4 needs the ICC profile of your printer.";
        assert!(shows(&form, "ICC profile") && !shows(&form, words));
        assert!(form.change().is_none());
        assert!(shows(&form, words));

        set(&mut form, Field::Icc, "print\\coated.icc");
        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("no change");
        };
        assert_eq!(profile.standards, ["x-4"]);
        assert_eq!(profile.icc_profile, Some(PathBuf::from("print/coated.icc")));
    }

    #[test]
    fn an_archive_file_is_not_a_file_for_a_printer() {
        let mut form = edit(0);

        form.update(Message::Printer(true));
        set(&mut form, Field::Icc, "coated.icc");

        assert!(form.change().is_none());
        assert!(shows(
            &form,
            "These PDF standards do not agree. Select a different standard or a different PDF version."
        ));
    }

    #[test]
    fn a_standard_that_presswork_does_not_know_shows_before_save_removes_it() {
        let manifest = Manifest::parse(&PRINT.replace("\"ua-1\"", "\"x-9\"")).unwrap();
        let mut form = ExportForm::edit(&manifest, 0).unwrap();
        let words = "Presswork does not know these PDF standards: x-9. Save removes them.";

        assert!(shows(&form, words));
        assert!(!shows(&edit(0), words));
        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("no change");
        };
        assert_eq!(profile.standards, ["a-2b"]);
    }

    #[test]
    fn a_different_format_changes_the_file_name_and_drops_the_pdf_standards() {
        let mut form = edit(0);
        assert!(shows(&form, "Archive standard"));

        set(&mut form, Field::Format, "png");
        set(&mut form, Field::Ppi, "200");

        assert!(!shows(&form, "Archive standard"));
        let Some(ProfileChange::Edit(0, profile)) = form.change() else {
            panic!("no change");
        };
        assert_eq!(profile.output, Some(PathBuf::from("out/book.png")));
        assert_eq!(profile.ppi, Some(200));
        assert_eq!(profile.standards.len(), 0);
    }

    #[test]
    fn a_file_that_a_different_profile_writes_shows_a_warning() {
        let warning = "The profile pages writes this file too. Each export replaces the file of the other profile.";
        let mut form = edit(0);
        assert!(!shows(&form, warning));

        set(&mut form, Field::Format, "png");
        set(&mut form, Field::Output, "");

        assert!(shows(&form, warning));
        assert!(form.change().is_some());
    }

    #[test]
    fn the_buttons_send_save_and_cancel() {
        let localizer = Localizer::english();
        let form = edit(0);
        let clicked = |label: &str| -> Vec<Message> {
            let mut ui = simulator(form.view(&localizer, None));
            ui.click(label).unwrap();
            ui.into_messages().collect()
        };

        assert!(matches!(clicked("Save")[..], [Message::Save]));
        assert!(matches!(clicked("Cancel")[..], [Message::Cancel]));
    }

    #[test]
    fn a_failure_shows_above_the_buttons() {
        let localizer = Localizer::english();
        let form = edit(0);

        let mut ui = simulator(form.view(&localizer, Some("The disk is full.".to_owned())));

        assert!(ui.find("The disk is full.").is_ok());
    }

    #[test]
    fn the_smallest_window_shows_the_buttons() {
        let localizer = Localizer::english();
        let form = edit(0);
        let failure = "The disk is full.";

        for words in [failure, "Cancel", "Save"] {
            let view = form.view(&localizer, Some(failure.to_owned()));
            assert!(fits_smallest_window(view, words), "{words}");
        }
    }
    #[test]
    fn a_wrong_value_does_not_move_the_fields_below() {
        let localizer = Localizer::english();
        let place = |form: &ExportForm| {
            let mut ui = simulator(form.view(&localizer, None));
            ui.find("Lowest image resolution").unwrap().bounds()
        };
        let mut form = edit(0);
        let before = place(&form);

        for (field, text) in [
            (Field::Main, "../cover.typ"),
            (Field::Icc, "../press.icc"),
            (Field::PageSize, "wide"),
            (Field::Bleed, "3"),
            (Field::SafeMargin, "3"),
            (Field::Ink, "9"),
        ] {
            set(&mut form, field, text);
            assert_eq!(place(&form), before, "{field:?}");
        }
    }
}
