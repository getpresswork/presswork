//! The draft of a package on the Publish page, and the list of the books in which a person can
//! try it (D510).

use iced::alignment::Vertical;
use iced::widget::{Column, button, column, container, row, rule, space};
use iced::{Element, Fill};
use presswork_api::TeamPackage;
use presswork_ui::control::WithKeys as _;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog, dialog_button, scrollable, text, text_input};
use presswork_ui::{font, font_size, line_height, size, space as gap};

use crate::i18n::{FluentArgs, Localizer};
use crate::open_windows::Shown;
use crate::server_dialog::{Problem, Shelf};
use crate::team_packages::PublishProblem;

const VERSION_WIDTH: f32 = 112.0;
const LIST_HEIGHT: f32 = 280.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 2] = ["draft-other-name", "draft-old-server"];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    /// The draft of a package came from the server.
    Opened(Result<Box<Shelf>, Problem>),
    Version(String),
    Publish,
    Published(Result<Box<TeamPackage>, PublishProblem>),
    ChooseBook,
    CloseBooks,
    Try(Shown),
}

/// What the Publish page shows about the draft.
#[derive(Debug)]
pub(crate) struct Facts<'a> {
    pub(crate) package: &'a str,
    pub(crate) next: String,
    /// A version that did not come from this draft and that is newer than its start.
    pub(crate) newer: Option<String>,
    pub(crate) administers: bool,
}

/// A book in which a person can try a draft.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Book {
    pub(crate) name: String,
    /// The name of the organization, or `None` for a book on this computer.
    pub(crate) organization: Option<String>,
    pub(crate) shown: Shown,
}

#[derive(Debug, Default)]
pub(crate) struct DraftView {
    /// The version that the person typed.
    version: Option<String>,
    is_busy: bool,
    trouble: Option<PublishProblem>,
}

impl DraftView {
    pub(crate) fn version(&self) -> Option<&str> {
        self.version.as_deref()
    }

    pub(crate) fn set_version(&mut self, version: String) {
        self.version = Some(version);
        self.trouble = None;
    }

    pub(crate) fn is_busy(&self) -> bool {
        self.is_busy
    }

    pub(crate) fn starts(&mut self) {
        self.is_busy = true;
        self.trouble = None;
    }

    pub(crate) fn ends(&mut self, trouble: Option<PublishProblem>) {
        self.is_busy = false;
        if trouble.is_none() {
            self.version = None;
        }
        self.trouble = trouble;
    }

    pub(crate) fn view<'a>(
        &self,
        facts: &Facts<'_>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("package", facts.package.to_owned());
        let title = row![
            heading(localizer.format("draft-title", &args)).width(Fill),
            dialog_button(localizer.text("draft-try"), style::secondary)
                .on_press(Message::ChooseBook),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let mut content = column![title].spacing(gap::M).width(Fill);
        if facts.administers {
            content = content.push(self.publish_row(&facts.next, localizer));
        }
        if let Some(trouble) = &self.trouble {
            content = content.push(note(trouble.text(localizer), Tone::Danger));
        }
        if let Some(newer) = &facts.newer {
            args.set("version", newer.clone());
            content = content.push(note(localizer.format("draft-newer", &args), Tone::Warning));
        }
        let about = if facts.administers {
            "draft-about"
        } else {
            "draft-about-member"
        };
        content
            .push(
                text(localizer.format(about, &args))
                    .size(font_size::SMALL)
                    .style(style::muted),
            )
            .push(rule::horizontal(1).style(style::hairline))
            .into()
    }

    fn publish_row<'a>(&self, next: &str, localizer: &Localizer) -> Element<'a, Message> {
        let version = self.version.as_deref().unwrap_or(next);
        let publish = (!self.is_busy).then_some(Message::Publish);
        let words = if self.is_busy {
            "draft-publishing"
        } else {
            "draft-publish"
        };
        row![
            text(localizer.text("draft-version")),
            text_input(next, version)
                .on_input(Message::Version)
                .on_submit_maybe(publish.clone())
                .padding([gap::XS + gap::XXS, gap::S])
                .width(VERSION_WIDTH)
                .style(style::field),
            dialog_button(localizer.text(words), style::primary).on_press_maybe(publish),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center)
        .into()
    }
}

/// The list of the books. A click on a book opens it with the draft.
pub(crate) fn books_view<'a>(
    package: &str,
    books: Vec<Book>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set("package", package.to_owned());
    let list: Element<'a, Message> = if books.is_empty() {
        text(localizer.text("draft-books-none"))
            .style(style::muted)
            .into()
    } else {
        let rows = books.into_iter().map(|book| book_row(book, localizer));
        scrollable(Column::with_children(rows).spacing(gap::XXS)).into()
    };
    let close = dialog_button(localizer.text("draft-books-cancel"), style::secondary)
        .on_press(Message::CloseBooks)
        .with_keys();
    let card = column![
        heading(localizer.format("draft-books-title", &args)),
        container(list).width(Fill).max_height(LIST_HEIGHT),
        row![space::horizontal(), close],
    ]
    .spacing(gap::L);
    dialog(
        container(card)
            .width(size::DIALOG)
            .padding(gap::L)
            .style(style::popup),
    )
}

fn book_row<'a>(book: Book, localizer: &Localizer) -> Element<'a, Message> {
    let place = book
        .organization
        .unwrap_or_else(|| localizer.text("draft-books-here"));
    button(
        row![
            icon(Icon::BookOpen).size(size::ICON).style(style::muted),
            line(book.name).font(font::UI_SEMIBOLD).width(Fill),
            line(place).size(font_size::SMALL).style(style::muted),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center),
    )
    .padding([gap::S, gap::S])
    .width(Fill)
    .style(style::list_item(false))
    .on_press(Message::Try(book.shown))
    .into()
}

fn heading<'a>(words: String) -> iced::widget::Text<'a> {
    text(words)
        .font(font::UI_SEMIBOLD)
        .size(font_size::TITLE)
        .line_height(line_height::TITLE)
}

fn note<'a>(words: String, tone: Tone) -> Element<'a, Message> {
    text(words)
        .size(font_size::SMALL)
        .style(style::tone(tone))
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn english() -> &'static Localizer {
        Box::leak(Box::new(Localizer::english()))
    }

    fn facts() -> Facts<'static> {
        Facts {
            package: "letterhead",
            next: "1.1.1".to_owned(),
            newer: None,
            administers: true,
        }
    }

    #[test]
    fn each_text_of_the_draft_is_in_the_english_messages() {
        for id in TEXT_IDS {
            assert_ne!(english().text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_button_waits_while_the_draft_goes_to_the_server() {
        let mut view = DraftView::default();
        let publish = |view: &DraftView, words| {
            let mut ui = simulator(view.view(&facts(), english()));
            ui.click(words).unwrap();
            ui.into_messages().count()
        };
        assert_eq!(publish(&view, "Publish"), 1);

        view.starts();
        assert_eq!(publish(&view, "Publishing…"), 0);

        view.ends(Some(PublishProblem::Taken));
        assert_eq!(publish(&view, "Publish"), 1);
    }

    #[test]
    fn a_typed_version_stays_after_a_problem_and_goes_after_the_publication() {
        let mut view = DraftView::default();
        view.set_version("2.0.0".to_owned());

        view.ends(Some(PublishProblem::Taken));
        assert_eq!(view.version(), Some("2.0.0"));
        view.ends(None);

        assert_eq!(view.version(), None);
    }

    #[test]
    fn a_click_on_a_book_tries_the_draft_in_it() {
        let shown = Shown::Folder("/books/atlas".into());
        let books = vec![Book {
            name: "Atlas".to_owned(),
            organization: None,
            shown: shown.clone(),
        }];

        let mut ui = simulator(books_view("letterhead", books, english()));
        ui.find("This computer").unwrap();
        ui.click("Atlas").unwrap();

        let messages: Vec<_> = ui.into_messages().collect();
        assert!(matches!(&messages[..], [Message::Try(book)] if *book == shown));
    }
}
