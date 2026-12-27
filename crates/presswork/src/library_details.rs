use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, rule, space};
use iced::{Element, Fill};
use presswork_api::{Edition, FileState, LibraryFile, Work};
use presswork_ui::icon::Icon;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;
use presswork_ui::widget::{scrollable, small_button};
use presswork_ui::{font, font_size, line_height, space as gap};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::library_forms::Target;
use crate::library_list::{icon_button, quiet_item, readable};
use crate::library_view::Message;

const LABEL_WIDTH: f32 = 104.0;

pub(crate) fn actions<'a>(work: &Work, free: bool, localizer: &Localizer) -> Element<'a, Message> {
    let cite = small_button(localizer.text("library-cite-work"), style::link)
        .on_press(Message::CiteWork(work.key.clone()));
    let first = work
        .standard_edition()
        .or_else(|| work.editions.first())
        .map(|edition| edition.id);
    let main = match (readable(work), first) {
        (Some(edition), _) => Some(
            small_button(localizer.text("library-read"), style::primary)
                .on_press(Message::Read(edition.id, None)),
        ),
        (None, Some(edition)) => Some(
            small_button(localizer.text("library-add-file"), style::primary)
                .on_press_maybe(free.then_some(Message::Pick(Target::File(edition)))),
        ),
        (None, None) => None,
    };
    row![cite]
        .push(main)
        .spacing(gap::XS)
        .align_y(Vertical::Center)
        .into()
}

pub(crate) fn view<'a>(
    work: &'a Work,
    chosen: Option<Uuid>,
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
            icon_button(
                Icon::Copy,
                "library-copy-key",
                Some(Message::CopyKey(key)),
                localizer,
            ),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center),
    ));
    let heading = row![
        text(localizer.text("library-editions"))
            .font(font::UI_SEMIBOLD)
            .size(font_size::SMALL)
            .style(style::muted),
        space::horizontal(),
        small_button(localizer.text("library-add-edition"), style::link)
            .on_press_maybe(free.then_some(Message::Pick(Target::Edition(work.id)))),
    ]
    .align_y(Vertical::Center);
    let several = work.editions.len() > 1;
    let editions = work.editions.iter().map(|edition| {
        let open = !several || chosen.map_or(edition.standard, |chosen| chosen == edition.id);
        edition_view(edition, open, several, free, localizer)
    });
    let top = column![
        text(work.title.as_str())
            .font(font::UI_SEMIBOLD)
            .size(font_size::LARGE)
            .line_height(line_height::LARGE),
        facts,
        heading,
    ]
    .spacing(gap::M)
    .padding([0.0, gap::S]);
    scrollable(
        column![top, column(editions).spacing(gap::XXS)]
            .spacing(gap::XS)
            .padding([gap::M, gap::S])
            .width(Fill),
    )
    .height(Fill)
    .into()
}

fn fact<'a>(label: String, value: impl Into<Element<'a, Message>>) -> Element<'a, Message> {
    row![
        text(label)
            .size(font_size::SMALL)
            .style(style::muted)
            .width(LABEL_WIDTH),
        container(value).width(Fill),
    ]
    .spacing(gap::S)
    .align_y(Vertical::Center)
    .into()
}

fn edition_view<'a>(
    edition: &'a Edition,
    open: bool,
    several: bool,
    free: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let badge = edition.standard.then(|| {
        container(
            text(localizer.text("library-standard"))
                .size(font_size::CAPTION)
                .line_height(line_height::CAPTION),
        )
        .padding([gap::XXS, gap::XS + gap::XXS])
        .style(style::badge(Tone::Neutral))
    });
    let mut about = column![
        row![text(name_of(edition, localizer)).width(Fill)]
            .push(badge)
            .spacing(gap::S)
            .align_y(Vertical::Center)
    ]
    .spacing(gap::XXS);
    if !edition.translators.is_empty() {
        let mut args = FluentArgs::new();
        args.set("names", edition.translators.join("; "));
        about = about.push(
            text(localizer.format("library-translators", &args))
                .size(font_size::SMALL)
                .style(style::muted),
        );
    }
    about = about.push(
        text(pages_of(edition.file.as_ref(), localizer))
            .size(font_size::SMALL)
            .style(style::muted),
    );
    if let Some((tone, words)) = edition
        .file
        .as_ref()
        .and_then(|file| state_of(file, localizer))
    {
        about = about.push(text(words).size(font_size::SMALL).style(style::tone(tone)));
    }
    let line = button(about)
        .width(Fill)
        .padding([gap::XS + gap::XXS, gap::S])
        .style(quiet_item(open && several))
        .on_press_maybe(several.then_some(Message::Edition(edition.id)));
    column![rule::horizontal(1).style(style::hairline), line]
        .push(open.then(|| edition_actions(edition, several, free, localizer)))
        .spacing(gap::XXS)
        .into()
}

fn edition_actions<'a>(
    edition: &Edition,
    several: bool,
    free: bool,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let action = |label: &str, message: Option<Message>| {
        small_button(localizer.text(label), style::link).on_press_maybe(message)
    };
    let mut actions = row![];
    match &edition.file {
        None if several => {
            let pick = Message::Pick(Target::File(edition.id));
            actions = actions.push(action("library-add-file", free.then_some(pick)));
        }
        None => {}
        Some(file) => {
            if several {
                let read = Message::Read(edition.id, None);
                actions = actions.push(action("library-read", Some(read)));
            }
            if matches!(file.state, FileState::Ready | FileState::Recognizing) {
                let edit = Message::EditPageMap(edition.id);
                actions = actions.push(action("library-page-numbers", free.then_some(edit)));
            }
        }
    }
    if !edition.standard {
        let standard = Message::MakeStandard(edition.id);
        actions = actions.push(action("library-make-standard", Some(standard)));
    }
    actions.wrap().into()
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
