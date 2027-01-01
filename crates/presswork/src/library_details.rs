use iced::alignment::Vertical;
use iced::widget::{column, container, row};
use iced::{Element, Fill};
use presswork_api::{Edition, FileState, LibraryFile, Work};
use presswork_ui::confirm::confirms;
use presswork_ui::icon::Icon;
use presswork_ui::page::{Page, Section, table};
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog_button, note, small_button, text};
use presswork_ui::{font, font_size, space as gap};

use crate::i18n::{FluentArgs, Localizer};
use crate::library_forms::Target;
use crate::library_list::{icon_button, readable};
use crate::library_view::Message;

const LABEL_WIDTH: f32 = 104.0;

/// The commands for the work are at the right end of its title.
fn actions<'a>(
    page: Page<'a, Message>,
    work: &Work,
    free: bool,
    localizer: &Localizer,
) -> Page<'a, Message> {
    let cite = dialog_button(localizer.text("library-cite-work"), style::secondary)
        .on_press(Message::CiteWork(work.key.clone()));
    let first = work
        .standard_edition()
        .or_else(|| work.editions.first())
        .map(|edition| edition.id);
    let page = page.control(cite);
    match (readable(work), first) {
        (Some(edition), _) => page.control(
            dialog_button(localizer.text("library-read"), style::primary)
                .on_press(Message::Read(edition.id, None)),
        ),
        (None, Some(edition)) => page.control(
            dialog_button(localizer.text("library-add-file"), style::primary)
                .on_press_maybe(free.then_some(Message::Pick(Target::File(edition)))),
        ),
        (None, None) => page,
    }
}

pub(crate) fn view<'a>(
    work: &'a Work,
    notices: Option<Element<'a, Message>>,
    free: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let mut facts = column![].spacing(gap::XS);
    if !work.creators.is_empty() {
        facts = facts.push(fact(
            localizer.text("library-form-creators"),
            text(work.creators.join("; ")),
        ));
    }
    let key = format!("@{}", work.key);
    facts = facts.push(fact(
        localizer.text("library-form-key"),
        row![
            text(key.clone()).font(font::MONO).size(font_size::SMALL),
            confirms(icon_button(
                Icon::Copy,
                "library-copy-key",
                Some(Message::CopyKey(key)),
                localizer,
            )),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center),
    ));
    let add = small_button(localizer.text("library-add-edition"), style::secondary)
        .on_press_maybe(free.then_some(Message::Pick(Target::Edition(work.id))));
    let several = work.editions.len() > 1;
    let editions = work
        .editions
        .iter()
        .map(|edition| edition_view(edition, several, free, localizer));
    let editions = Section::new(localizer.text("library-editions"))
        .control(add)
        .push(table(editions));
    actions(Page::new(work.title.clone()), work, free, localizer)
        .above_maybe(notices)
        .push(facts)
        .push(editions)
        .view()
}

fn fact<'a>(label: String, value: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![note(label).width(LABEL_WIDTH), container(value).width(Fill),]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
}

fn edition_view<'a>(
    edition: &'a Edition,
    several: bool,
    free: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let standard = (several && edition.standard).then(|| note(localizer.text("library-standard")));
    let name = row![text(name_of(edition, localizer))]
        .push(standard)
        .spacing(gap::S)
        .align_y(Vertical::Center);
    let translators = (!edition.translators.is_empty()).then(|| {
        let mut args = FluentArgs::new();
        args.set("names", edition.translators.join("; "));
        note(localizer.format("library-translators", &args))
    });
    let state = edition
        .file
        .as_ref()
        .and_then(|file| state_of(file, localizer))
        .map(|(tone, words)| text(words).size(font_size::SMALL).style(style::tone(tone)));
    let about = column![name]
        .push(translators)
        .push(note(pages_of(edition.file.as_ref(), localizer)))
        .push(state)
        .spacing(gap::XXS)
        .width(Fill);
    row![about, edition_actions(edition, several, free, localizer)]
        .spacing(gap::M)
        .align_y(Vertical::Center)
        .into()
}

fn edition_actions<'a>(
    edition: &Edition,
    several: bool,
    free: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let action = |label: &str, message: Option<Message>| {
        small_button(localizer.text(label), style::secondary).on_press_maybe(message)
    };
    let mut actions = row![].spacing(gap::S);
    if !edition.standard {
        let standard = Message::MakeStandard(edition.id);
        actions = actions.push(action("library-make-standard", Some(standard)));
    }
    match &edition.file {
        None if several => {
            let pick = Message::Pick(Target::File(edition.id));
            actions = actions.push(action("library-add-file", free.then_some(pick)));
        }
        None => {}
        Some(file) => {
            if matches!(file.state, FileState::Ready | FileState::Recognizing) {
                let edit = Message::EditPageMap(edition.id);
                actions = actions.push(action("library-page-numbers", free.then_some(edit)));
            }
            if several {
                let read = Message::Read(edition.id, None);
                actions = actions.push(action("library-read", Some(read)));
            }
        }
    }
    actions.into()
}

fn name_of(edition: &Edition, localizer: &Localizer) -> String {
    let parts: Vec<String> = edition
        .year
        .map(|year| year.to_string())
        .into_iter()
        .chain([edition.publisher.clone(), edition.language.clone()])
        .filter(|part| !part.is_empty())
        .collect();
    if parts.is_empty() {
        return localizer.text("library-edition-plain");
    }
    parts.join(" · ")
}

fn pages_of(file: Option<&LibraryFile>, localizer: &Localizer) -> String {
    let Some(file) = file else {
        return localizer.text("library-no-file");
    };
    let mut args = FluentArgs::new();
    args.set("pages", file.pages);
    args.set("text", file.pages_with_text);
    let words = match file.state {
        FileState::Ready | FileState::Recognizing => "library-pages",
        FileState::Reading | FileState::Failed => "library-page-count",
    };
    localizer.format(words, &args)
}

fn state_of(file: &LibraryFile, localizer: &Localizer) -> Option<(Tone, String)> {
    match file.state {
        FileState::Ready => file.problem.clone().map(|problem| (Tone::Warning, problem)),
        FileState::Recognizing => Some((Tone::Info, localizer.text("library-recognizing"))),
        FileState::Reading => Some((Tone::Info, localizer.text("library-reading"))),
        FileState::Failed => {
            let problem = file.problem.clone();
            Some((
                Tone::Danger,
                problem.unwrap_or_else(|| localizer.text("library-failed")),
            ))
        }
    }
}
