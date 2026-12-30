use std::ops::Range;

use iced::alignment::{Horizontal, Vertical};
use iced::widget::{Id, column, container, opaque, row, space};
use iced::{Element, Fill, Length};
use presswork_typst::{DesignField, DesignValue, RUNNING_HEADS, page_design, with_page_design};
use presswork_ui::control::WithKeys as _;
use presswork_ui::entrance::{Ground, entrance};
use presswork_ui::footer::with_footer;
use presswork_ui::movable::movable;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{checkbox, dialog_button, scrollable};
use presswork_ui::widget::{pick_list, text, text_input};
use presswork_ui::{focus, font, font_size, line_height, space as gap};

use crate::i18n::Localizer;

const DIALOG_WIDTH: f32 = 560.0;
const LABEL_WIDTH: f32 = 200.0;
const VALUE_WIDTH: f32 = 128.0;
const FORM_HEIGHT: f32 = 480.0;
const PAPERS: [&str; 14] = [
    "a3",
    "a4",
    "a5",
    "a6",
    "iso-b5",
    "iso-b6",
    "jis-b5",
    "jis-b6",
    "uk-book-a",
    "uk-book-b",
    "us-digest",
    "us-letter",
    "us-statement",
    "us-trade",
];

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 11] = [
    "design-apply",
    "design-title",
    "design-hint",
    "design-code",
    "design-justify-on",
    "design-cancel",
    "design-save",
    "design-needs-typst",
    "design-problem-count",
    "design-problem-length",
    "design-problem-margin",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Set(DesignField, String),
    Apply,
    Save,
    Cancel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Head {
    value: &'static str,
    label: String,
}

impl std::fmt::Display for Head {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.label)
    }
}

#[derive(Debug)]
struct Entry {
    field: DesignField,
    original: DesignValue,
    text: String,
}

impl Entry {
    fn original_text(&self) -> &str {
        match &self.original {
            DesignValue::Set(text) => text,
            DesignValue::Unset | DesignValue::Code => "",
        }
    }

    fn is_correct(&self) -> bool {
        self.text.is_empty() || self.field.read(&self.text).is_some()
    }
}

#[derive(Debug)]
pub(crate) struct DesignDialog {
    entries: Vec<Entry>,
    papers: Vec<String>,
    fonts: Vec<String>,
}

impl DesignDialog {
    pub(crate) fn open(source: &str, fonts: Vec<String>) -> Self {
        let entries = page_design(source)
            .into_iter()
            .map(|(field, original)| {
                let mut entry = Entry {
                    field,
                    original,
                    text: String::new(),
                };
                entry.text = entry.original_text().to_owned();
                entry
            })
            .collect();
        Self {
            entries,
            papers: PAPERS.map(str::to_owned).to_vec(),
            fonts,
        }
    }

    pub(crate) fn update(&mut self, message: Message) {
        if let Message::Set(field, text) = message
            && let Some(entry) = self.entries.iter_mut().find(|entry| entry.field == field)
        {
            entry.text = text;
        }
    }

    pub(crate) fn change(&self, source: &str) -> Option<(Range<usize>, String)> {
        let changes: Vec<(DesignField, Option<String>)> = self
            .entries
            .iter()
            .filter(|entry| entry.text != entry.original_text())
            .map(|entry| {
                (
                    entry.field,
                    entry
                        .field
                        .read(&entry.text)
                        .filter(|_| !entry.text.is_empty()),
                )
            })
            .collect();
        difference(source, &with_page_design(source, &changes))
    }

    pub(crate) fn is_correct(&self) -> bool {
        self.entries.iter().all(Entry::is_correct)
    }

    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut form = column![].spacing(gap::S);
        for entry in &self.entries {
            if let Some(section) = section_id(entry.field) {
                form = form.push(text(localizer.text(section)).font(font::UI_SEMIBOLD));
            }
            form = form.push(self.line(entry, localizer));
        }
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("design-cancel"), style::secondary)
                .on_press(Message::Cancel)
                .with_keys(),
            dialog_button(localizer.text("design-apply"), style::secondary)
                .on_press(Message::Apply)
                .with_keys(),
            dialog_button(localizer.text("design-save"), style::primary)
                .on_press(Message::Save)
                .with_keys(),
        ]
        .spacing(gap::S);
        let body = column![
            text(localizer.text("design-title"))
                .font(font::UI_SEMIBOLD)
                .size(font_size::LARGE)
                .line_height(line_height::LARGE),
            text(localizer.text("design-hint"))
                .size(font_size::SMALL)
                .style(style::muted),
            container(scrollable(form)).max_height(FORM_HEIGHT),
        ]
        .spacing(gap::M);
        let card = container(with_footer(body, buttons))
            .padding(gap::L)
            .width(DIALOG_WIDTH)
            .style(style::popup);
        let card = movable(entrance(card, Ground::Dialog))
            .align_x(Horizontal::Left)
            .padding(gap::XL);
        opaque(container(card).id(focus::DIALOG))
    }

    fn line<'a>(&'a self, entry: &'a Entry, localizer: &Localizer) -> Element<'a, Message> {
        let field = entry.field;
        let mut width = Fill;
        let control: Element<'a, Message> = match (&entry.original, field) {
            (DesignValue::Code, _) => text(localizer.text("design-code"))
                .size(font_size::SMALL)
                .style(style::muted)
                .into(),
            (_, DesignField::Paper) => choice(field, &self.papers, &entry.text),
            (_, DesignField::Font) => choice(field, &self.fonts, &entry.text),
            (_, DesignField::RunningHead) => head_choice(&entry.text, localizer),
            (original, DesignField::Justify) => checkbox(entry.text == "true")
                .label(localizer.text("design-justify-on"))
                .on_toggle(move |on| Message::Set(field, switched(original, on).to_owned()))
                .with_keys(),
            _ if has_problem(field) => {
                width = Length::Fixed(VALUE_WIDTH);
                input(entry)
            }
            _ => input(entry),
        };
        // The problem is at the side of the field, so that the fields below
        // stay where they are.
        let problem = (!entry.is_correct()).then(|| {
            let words = text(localizer.text(problem_id(field)))
                .size(font_size::SMALL)
                .style(style::tone(Tone::Danger));
            focus::problem(words)
        });
        row![
            text(localizer.text(label_id(field))).width(LABEL_WIDTH),
            container(control).width(width)
        ]
        .push(problem)
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }
}

fn input(entry: &Entry) -> Element<'_, Message> {
    let field = entry.field;
    text_input(default_value(field), &entry.text)
        .id(field_id(field))
        .on_input(move |text| Message::Set(field, text))
        .on_submit(Message::Save)
        .padding([gap::XS, gap::S])
        .style(style::field_or_error(entry.is_correct()))
        .into()
}

/// Returns `true` if the field takes only values of one kind, such as a length.
fn has_problem(field: DesignField) -> bool {
    matches!(
        field,
        DesignField::MarginTop
            | DesignField::MarginBottom
            | DesignField::MarginInside
            | DesignField::MarginOutside
            | DesignField::Columns
            | DesignField::TextSize
            | DesignField::Leading
            | DesignField::FirstLineIndent
            | DesignField::ListIndent
            | DesignField::ItemIndent
    )
}

fn switched(original: &DesignValue, on: bool) -> &'static str {
    if on {
        "true"
    } else if *original == DesignValue::Unset {
        ""
    } else {
        "false"
    }
}

fn head_choice<'a>(text: &str, localizer: &Localizer) -> Element<'a, Message> {
    let heads: Vec<Head> = std::iter::once("")
        .chain(RUNNING_HEADS)
        .map(|value| Head {
            value,
            label: localizer.text(head_label_id(value)),
        })
        .collect();
    let selected = heads.iter().find(|head| head.value == text).cloned();
    pick_list(heads, selected, |head| {
        Message::Set(DesignField::RunningHead, head.value.to_owned())
    })
    .padding([gap::XS, gap::S])
    .width(Fill)
    .style(style::choice)
    .menu_style(style::choices)
    .with_keys()
}

fn head_label_id(value: &str) -> &'static str {
    match value {
        "chapter" => "design-head-chapter",
        "book" => "design-head-book",
        _ => "design-head-none",
    }
}

fn choice<'a>(field: DesignField, choices: &'a [String], text: &str) -> Element<'a, Message> {
    let selected = (!text.is_empty()).then(|| text.to_owned());
    pick_list(choices, selected, move |text| Message::Set(field, text))
        .placeholder(default_value(field))
        .padding([gap::XS, gap::S])
        .width(Fill)
        .style(style::choice)
        .menu_style(style::choices)
        .with_keys()
}

fn field_id(field: DesignField) -> Id {
    Id::from(format!("design-field-{field:?}"))
}

fn problem_id(field: DesignField) -> &'static str {
    match field {
        DesignField::Columns => "design-problem-count",
        DesignField::MarginTop
        | DesignField::MarginBottom
        | DesignField::MarginInside
        | DesignField::MarginOutside => "design-problem-margin",
        _ => "design-problem-length",
    }
}

fn section_id(first: DesignField) -> Option<&'static str> {
    match first {
        DesignField::Title => Some("design-section-document"),
        DesignField::Paper => Some("design-section-page"),
        DesignField::Font => Some("design-section-text"),
        DesignField::Justify => Some("design-section-paragraphs"),
        DesignField::HeadingNumbers => Some("design-section-headings"),
        DesignField::ListMarker => Some("design-section-lists"),
        _ => None,
    }
}

fn label_id(field: DesignField) -> &'static str {
    match field {
        DesignField::Title => "design-document-title",
        DesignField::Paper => "design-paper",
        DesignField::MarginTop => "design-margin-top",
        DesignField::MarginBottom => "design-margin-bottom",
        DesignField::MarginInside => "design-margin-inside",
        DesignField::MarginOutside => "design-margin-outside",
        DesignField::Columns => "design-columns",
        DesignField::PageNumbers => "design-page-numbers",
        DesignField::RunningHead => "design-running-head",
        DesignField::Font => "design-font",
        DesignField::TextSize => "design-text-size",
        DesignField::Language => "design-language",
        DesignField::Justify => "design-justify",
        DesignField::Leading => "design-leading",
        DesignField::FirstLineIndent => "design-indent",
        DesignField::HeadingNumbers => "design-heading-numbers",
        DesignField::ListMarker => "design-list-marker",
        DesignField::ListIndent => "design-list-indent",
        DesignField::ItemNumbers => "design-item-numbers",
        DesignField::ItemIndent => "design-item-indent",
    }
}

fn default_value(field: DesignField) -> &'static str {
    match field {
        DesignField::Title | DesignField::RunningHead => "",
        DesignField::Paper => "a4",
        DesignField::MarginTop
        | DesignField::MarginBottom
        | DesignField::MarginInside
        | DesignField::MarginOutside => "auto",
        DesignField::Columns => "1",
        DesignField::PageNumbers | DesignField::HeadingNumbers => "none",
        DesignField::Font => "Libertinus Serif",
        DesignField::TextSize => "11pt",
        DesignField::Language => "en",
        DesignField::Justify => "false",
        DesignField::Leading => "0.65em",
        DesignField::FirstLineIndent | DesignField::ListIndent | DesignField::ItemIndent => "0pt",
        DesignField::ListMarker => "•",
        DesignField::ItemNumbers => "1.",
    }
}

pub(crate) fn difference(before: &str, after: &str) -> Option<(Range<usize>, String)> {
    if before == after {
        return None;
    }
    let start: usize = before
        .chars()
        .zip(after.chars())
        .take_while(|(old, new)| old == new)
        .map(|(character, _)| character.len_utf8())
        .sum();
    let end: usize = before[start..]
        .chars()
        .rev()
        .zip(after[start..].chars().rev())
        .take_while(|(old, new)| old == new)
        .map(|(character, _)| character.len_utf8())
        .sum();
    Some((
        start..before.len() - end,
        after[start..after.len() - end].to_owned(),
    ))
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::chrome::fits_smallest_window;

    const BOOK: &str =
        "#set page(paper: \"a5\")\n#set text(size: 10pt)\n#set par(justify: true)\n\n= One\n";

    fn dialog(source: &str) -> DesignDialog {
        DesignDialog::open(source, vec!["Libertinus Serif".to_owned()])
    }

    fn set(dialog: &mut DesignDialog, field: DesignField, text: &str) {
        dialog.update(Message::Set(field, text.to_owned()));
    }

    fn changed(dialog: &DesignDialog, source: &str) -> String {
        let (range, text) = dialog.change(source).unwrap();
        let mut after = source.to_owned();
        after.replace_range(range, &text);
        after
    }

    fn shows(dialog: &DesignDialog, words: &str) -> bool {
        let localizer = Localizer::english();
        simulator(dialog.view(&localizer)).find(words).is_ok()
    }

    #[test]
    fn each_text_of_the_dialog_is_in_the_english_messages() {
        let localizer = Localizer::english();

        let labels = DesignField::ALL.into_iter().map(label_id);
        let sections = DesignField::ALL.into_iter().filter_map(section_id);
        let heads = std::iter::once("").chain(RUNNING_HEADS).map(head_label_id);
        for id in TEXT_IDS
            .into_iter()
            .chain(labels)
            .chain(sections)
            .chain(heads)
        {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_dialog_shows_the_values_of_the_source() {
        let dialog = dialog(BOOK);

        assert!(shows(&dialog, "Page design"));
        assert_eq!(dialog.entries[1].text, "a5");
        assert_eq!(dialog.change(BOOK), None);
    }

    #[test]
    fn changed_values_go_into_the_source() {
        let mut dialog = dialog(BOOK);

        set(&mut dialog, DesignField::Paper, "a4");
        set(&mut dialog, DesignField::TextSize, "11pt");
        set(&mut dialog, DesignField::Leading, "0.8em");

        assert_eq!(
            changed(&dialog, BOOK),
            "#set page(paper: \"a4\")\n#set text(size: 11pt)\n#set par(justify: true, leading: 0.8em)\n\n= One\n"
        );
    }

    #[test]
    fn a_change_keeps_what_a_different_person_changed() {
        let mut dialog = dialog(BOOK);
        set(&mut dialog, DesignField::TextSize, "11pt");

        let now = BOOK.replace("a5", "a4");

        assert_eq!(changed(&dialog, &now), now.replace("10pt", "11pt"));
    }

    #[test]
    fn an_empty_field_removes_the_value() {
        let mut dialog = dialog(BOOK);

        set(&mut dialog, DesignField::TextSize, "");

        assert_eq!(
            changed(&dialog, BOOK),
            BOOK.replace("#set text(size: 10pt)\n", "")
        );
    }

    #[test]
    fn a_wrong_value_shows_what_to_write() {
        for (field, words) in [
            (DesignField::TextSize, "Write it as 11pt or 0.65em."),
            (DesignField::MarginTop, "Write it as 2cm or 10%."),
            (DesignField::Columns, "Write 1 or more."),
        ] {
            let mut dialog = dialog(BOOK);
            assert!(!shows(&dialog, words), "{field:?}");

            set(&mut dialog, field, "wide");

            assert!(shows(&dialog, words), "{field:?}");
            assert!(!dialog.is_correct());
        }
    }

    #[test]
    fn a_length_with_a_space_goes_into_the_source_without_it() {
        let mut dialog = dialog(BOOK);

        set(&mut dialog, DesignField::TextSize, "11 pt");

        assert!(dialog.is_correct());
        assert_eq!(changed(&dialog, BOOK), BOOK.replace("10pt", "11pt"));
    }

    #[test]
    fn a_switch_that_goes_off_writes_false_only_over_a_value() {
        let original = DesignValue::Set("true".to_owned());

        assert_eq!(switched(&original, false), "false");
        assert_eq!(switched(&original, true), "true");
        assert_eq!(switched(&DesignValue::Unset, false), "");
    }

    #[test]
    fn code_that_the_dialog_cannot_read_stays() {
        let source = "#set text(size: base + 1pt)\n";
        let dialog = dialog(source);

        assert!(shows(&dialog, "Code in the source sets this value."));
        assert_eq!(dialog.change(source), None);
    }

    #[test]
    fn the_difference_is_only_the_changed_part() {
        assert_eq!(difference("same", "same"), None);
        assert_eq!(difference("a é b", "a ü b"), Some((2..4, "ü".to_owned())));
        assert_eq!(difference("aa", "aaa"), Some((2..2, "a".to_owned())));
    }

    #[test]
    fn the_smallest_window_shows_the_buttons() {
        let localizer = Localizer::english();
        let dialog = dialog(BOOK);

        for words in ["Cancel", "Apply", "Save"] {
            assert!(
                fits_smallest_window(dialog.view(&localizer), words),
                "{words}"
            );
        }
    }
    #[test]
    fn a_wrong_value_does_not_move_the_fields_below() {
        let localizer = Localizer::english();
        let place = |dialog: &DesignDialog| {
            let mut ui = simulator(dialog.view(&localizer));
            ui.find("Columns").unwrap().bounds()
        };
        let mut dialog = dialog(BOOK);
        let before = place(&dialog);

        set(&mut dialog, DesignField::MarginTop, "wide");

        assert!(!dialog.is_correct());
        assert_eq!(place(&dialog), before);
    }
}
