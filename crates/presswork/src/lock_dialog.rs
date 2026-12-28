use iced::Element;
use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, space};
use presswork_typst::PageNames;
use presswork_ui::control::WithKeys as _;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::{dialog, dialog_button, small_button, text, text_input};
use presswork_ui::{font, font_size, line_height, space as gap};

use crate::i18n::{FluentArgs, Localizer};
use crate::page_lock::PageLocks;

const PAGES_INPUT: &str = "lock-pages";
const DIALOG_WIDTH: f32 = 460.0;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 17] = [
    "menu-lock-pages",
    "lock-title",
    "lock-note",
    "lock-hint",
    "lock-not-valid",
    "lock-lock",
    "lock-unlock",
    "lock-close",
    "lock-none",
    "lock-pages",
    "lock-changed",
    "lock-edited",
    "lock-renew",
    "lock-undo",
    "lock-show",
    "lock-notice",
    "lock-needs-project",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Pages(String),
    Lock,
    Unlock,
    /// Locks the changed pages as they are now.
    Renew,
    Undo,
    Show(usize),
    Close,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct LockDialog {
    pages: String,
}

impl LockDialog {
    /// The field starts with the locked pages, or with the page in the preview.
    pub(crate) fn new(locks: &PageLocks, current: usize) -> Self {
        let locked = locks.locked();
        let pages = if locked.is_empty() {
            locks.names().name(current)
        } else {
            locks.names().list(&locked)
        };
        Self { pages }
    }

    pub(crate) fn set_pages(&mut self, pages: String) {
        self.pages = pages;
    }

    pub(crate) fn pages(&self, locks: &PageLocks) -> Option<Vec<usize>> {
        locks.names().parse(&self.pages, locks.page_count())
    }

    pub(crate) fn view<'a>(
        &'a self,
        locks: &PageLocks,
        can_undo: bool,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let small = |words: String| text(words).size(font_size::SMALL);
        let valid = self.pages(locks).is_some();
        let title = text(localizer.text("lock-title"))
            .font(font::UI_SEMIBOLD)
            .size(font_size::LARGE)
            .line_height(line_height::LARGE);
        let field = text_input("1-48, 52", &self.pages)
            .id(PAGES_INPUT)
            .on_input(Message::Pages)
            .on_submit_maybe(valid.then_some(Message::Lock))
            .font(font::MONO)
            .padding([gap::XS + gap::XXS, gap::S])
            .style(style::field);
        let ready = |message| valid.then_some(message);
        let choose = row![
            field,
            dialog_button(localizer.text("lock-unlock"), style::secondary)
                .on_press_maybe(ready(Message::Unlock))
                .with_keys(),
            dialog_button(localizer.text("lock-lock"), style::primary)
                .on_press_maybe(ready(Message::Lock))
                .with_keys(),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        let hint = if valid {
            small(localizer.text("lock-hint")).style(style::muted)
        } else {
            let mut args = FluentArgs::new();
            let last = locks.page_count().saturating_sub(1);
            args.set("first", locks.names().name(0));
            args.set("last", locks.names().name(last));
            small(localizer.format("lock-not-valid", &args)).style(style::tone(Tone::Danger))
        };
        let locked = locks.locked();
        let state = if locked.is_empty() {
            localizer.text("lock-none")
        } else {
            pages_text("lock-pages", &locked, locks.names(), localizer)
        };
        let mut content = column![
            title,
            small(localizer.text("lock-note")).style(style::muted),
            column![choose, hint].spacing(gap::XS),
            small(state),
        ]
        .spacing(gap::M);
        let changed = locks.changed();
        if !changed.is_empty() {
            let undo = can_undo.then(|| {
                small_button(localizer.text("lock-undo"), style::secondary)
                    .on_press(Message::Undo)
                    .with_keys()
            });
            content = content.push(
                column![
                    pages_line(
                        "lock-changed",
                        &changed,
                        Tone::Warning,
                        locks.names(),
                        localizer
                    ),
                    row![
                        small_button(localizer.text("lock-renew"), style::secondary)
                            .on_press(Message::Renew)
                            .with_keys()
                    ]
                    .push(undo)
                    .spacing(gap::S),
                ]
                .spacing(gap::XS),
            );
        }
        let edited = locks.edited();
        if !edited.is_empty() {
            let tone = Tone::Neutral;
            content = content.push(pages_line(
                "lock-edited",
                edited,
                tone,
                locks.names(),
                localizer,
            ));
        }
        content = content.push(row![
            space::horizontal(),
            dialog_button(localizer.text("lock-close"), style::secondary)
                .on_press(Message::Close)
                .with_keys(),
        ]);
        dialog(
            container(content)
                .padding(gap::L)
                .width(DIALOG_WIDTH)
                .style(style::popup),
        )
    }
}

/// A sentence about pages, for example "Locked: 1–48".
pub(crate) fn pages_text(
    id: &str,
    pages: &[usize],
    names: &PageNames,
    localizer: &Localizer,
) -> String {
    let mut args = FluentArgs::new();
    args.set("count", pages.len());
    args.set("pages", names.list(pages));
    localizer.format(id, &args)
}

/// The sentence is a button that goes to the first page.
fn pages_line<'a>(
    id: &str,
    pages: &[usize],
    tone: Tone,
    names: &PageNames,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let words = text(pages_text(id, pages, names, localizer))
        .size(font_size::SMALL)
        .style(style::tone(tone));
    button(words)
        .padding(0)
        .style(style::ghost)
        .on_press_maybe(pages.first().map(|first| Message::Show(*first)))
        .with_keys()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    fn locks() -> PageLocks {
        let mut locks = PageLocks::default();
        locks.follow((1..=60).collect(), None);
        locks
    }

    fn click(dialog: &LockDialog, locks: &PageLocks, words: &str) -> Vec<Message> {
        let localizer = Localizer::english();
        let mut ui = simulator(dialog.view(locks, true, &localizer));
        let _ = ui.click(words);
        ui.into_messages().collect()
    }

    #[test]
    fn the_dialog_starts_with_the_page_or_with_the_locked_pages() {
        let mut locks = locks();
        assert_eq!(LockDialog::new(&locks, 11).pages, "12");

        locks.lock(&[0, 1, 2, 5], None);

        assert_eq!(LockDialog::new(&locks, 11).pages, "1–3, 6");
    }

    #[test]
    fn only_correct_page_numbers_can_be_locked() {
        let mut dialog = LockDialog::new(&locks(), 11);
        assert_eq!(click(&dialog, &locks(), "Lock"), [Message::Lock]);
        assert_eq!(click(&dialog, &locks(), "Unlock"), [Message::Unlock]);

        dialog.set_pages("1-61".to_owned());

        assert_eq!(click(&dialog, &locks(), "Lock"), []);
        let localizer = Localizer::english();
        let locks = locks();
        let mut ui = simulator(dialog.view(&locks, true, &localizer));
        assert!(
            ui.find("Type page numbers from 1 to 60, for example 1-48, 52.")
                .is_ok()
        );
    }

    #[test]
    fn a_changed_page_has_its_actions() {
        let mut locks = locks();
        let dialog = LockDialog::new(&locks, 0);
        assert_eq!(click(&dialog, &locks, "Undo the edit"), []);
        locks.lock(&[0, 1, 2], None);
        let mut pages: Vec<u128> = (1..=60).collect();
        pages[1] = 99;
        locks.follow(pages, None);

        assert_eq!(click(&dialog, &locks, "Undo the edit"), [Message::Undo]);
        let renew = "Lock them as they are now";
        assert_eq!(click(&dialog, &locks, renew), [Message::Renew]);
        let changed = "Page 2 is locked, and it changed.";
        assert_eq!(click(&dialog, &locks, changed), [Message::Show(1)]);
        let edited = "The last edit changed page 2.";
        assert_eq!(click(&dialog, &locks, edited), [Message::Show(1)]);
    }

    #[test]
    fn a_change_that_cannot_be_undone_has_no_button_for_it() {
        let mut locks = locks();
        locks.lock(&[0], None);
        locks.follow(vec![99], None);
        let localizer = Localizer::english();
        let dialog = LockDialog::new(&locks, 0);

        let mut ui = simulator(dialog.view(&locks, false, &localizer));

        assert!(ui.find("Undo the edit").is_err());
        assert!(ui.find("Lock them as they are now").is_ok());
    }

    #[test]
    fn each_text_has_words() {
        let localizer = Localizer::english();
        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id);
        }
    }
}
