use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::{Element, Subscription, Task};
use presswork_typst::PackageName;
use presswork_ui::style::Tone;

use super::server_age::RELEASES;
use super::{App, Message, notice_bar};
use crate::busy;
use crate::new_project::NewProject;
use crate::notifications;

const CARD_TIME: Duration = Duration::from_secs(8);
/// After a person closed the notice about a busy computer, it does not come again for this time.
const BUSY_REST: Duration = Duration::from_hours(1);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum NoticeAction {
    Adopt(PathBuf),
    MakeProject(PathBuf),
    OpenManifest(PathBuf),
    SupportBundle,
    OpenPage(String),
    UseSaved,
    DeleteRecovered,
    UseDisk,
    UndoPages,
    ShowPage(usize),
    Reconnect,
    UpdateApp,
    HideBusy,
    GetPackages,
    GetPackagesAgain,
    /// The book uses the package again in place of its draft.
    StopDraft,
    UseVersion(PackageName),
}

impl NoticeAction {
    fn text_id(&self) -> &'static str {
        match self {
            Self::Adopt(_) => "project-adopt-button",
            Self::MakeProject(_) => "project-make-here",
            Self::OpenManifest(_) => "project-open-manifest",
            Self::SupportBundle => "crash-support-bundle",
            Self::OpenPage(_) | Self::UpdateApp => "update-open-page",
            Self::Reconnect | Self::GetPackagesAgain => "server-try-again",
            Self::GetPackages => "git-package-get",
            Self::UseSaved => "recovery-use-saved",
            Self::DeleteRecovered => "recovery-delete",
            Self::UseDisk => "outside-use-disk",
            Self::UndoPages => "lock-undo",
            Self::ShowPage(_) => "lock-show",
            Self::HideBusy => "busy-hide",
            Self::StopDraft => "draft-stop",
            Self::UseVersion(_) => "draft-use-version",
        }
    }

    fn tone(&self) -> Tone {
        match self {
            Self::Adopt(_)
            | Self::MakeProject(_)
            | Self::OpenPage(_)
            | Self::HideBusy
            | Self::StopDraft
            | Self::UseVersion(_)
            | Self::GetPackages => Tone::Accent,
            Self::OpenManifest(_)
            | Self::SupportBundle
            | Self::UseSaved
            | Self::DeleteRecovered
            | Self::UseDisk
            | Self::UndoPages
            | Self::ShowPage(_)
            | Self::Reconnect
            | Self::GetPackagesAgain
            | Self::UpdateApp => Tone::Warning,
        }
    }

    fn is_about_the_project(&self) -> bool {
        match self {
            Self::Adopt(_)
            | Self::MakeProject(_)
            | Self::OpenManifest(_)
            | Self::UseSaved
            | Self::DeleteRecovered
            | Self::UseDisk
            | Self::UndoPages
            | Self::GetPackages
            | Self::GetPackagesAgain
            | Self::StopDraft
            | Self::UseVersion(_)
            | Self::ShowPage(_) => true,
            Self::SupportBundle
            | Self::OpenPage(_)
            | Self::Reconnect
            | Self::UpdateApp
            | Self::HideBusy => false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Offer {
    text: String,
    action: NoticeAction,
}

impl Offer {
    pub(super) fn is_about_locked_pages(&self) -> bool {
        matches!(
            self.action,
            NoticeAction::UndoPages | NoticeAction::ShowPage(_)
        )
    }
}

impl App {
    pub(super) fn offer(&mut self, text: String, action: NoticeAction) {
        self.list_offer(&text);
        self.offers.retain(|offer| {
            std::mem::discriminant(&offer.action) != std::mem::discriminant(&action)
        });
        self.offers.push(Offer { text, action });
        self.notice = None;
    }

    /// Shows an offer that can already be there. Then a notice above it stays.
    pub(super) fn offer_one_time(&mut self, text: String, action: NoticeAction) {
        let offer = Offer { text, action };
        if !self.offers.contains(&offer) {
            self.offer(offer.text, offer.action);
        }
    }

    pub(super) fn end_offer(&mut self, is_over: impl Fn(&NoticeAction) -> bool) {
        self.offers.retain(|offer| !is_over(&offer.action));
    }

    fn list_offer(&mut self, text: &str) {
        if self.offers.iter().all(|offer| offer.text != text) {
            self.notifications
                .record_offer(text, || notifications::clock(&self.localizer));
        }
    }

    /// Reports about the packages that do not come without the person.
    pub(super) fn show_packages_offer(&mut self, notice: Option<(String, NoticeAction)>) {
        self.offers.retain(|offer| {
            !matches!(
                offer.action,
                NoticeAction::GetPackages | NoticeAction::GetPackagesAgain
            )
        });
        if let Some((text, action)) = notice {
            self.offer(text, action);
        }
    }

    pub(super) fn load(&self) -> Subscription<Message> {
        if self.appearance.busy_notice() {
            busy::changes().map(Message::Busy)
        } else {
            Subscription::none()
        }
    }

    /// Reports that other programs keep the computer busy. All other offers show first.
    pub(super) fn tell_busy(&mut self, is_busy: bool, now: Instant) {
        self.offers
            .retain(|offer| offer.action != NoticeAction::HideBusy);
        let closed = self.beside.busy_closed;
        let rests = closed.is_some_and(|closed| now.saturating_duration_since(closed) < BUSY_REST);
        if is_busy && !rests && self.appearance.busy_notice() {
            let text = self.localizer.text("busy-computer");
            self.list_offer(&text);
            let offer = Offer {
                text,
                action: NoticeAction::HideBusy,
            };
            self.offers.insert(0, offer);
        }
    }

    pub(super) fn switch_busy_notice(&mut self) -> Task<Message> {
        self.set_busy_notice(!self.appearance.busy_notice());
        Task::none()
    }

    pub(super) fn set_busy_notice(&mut self, shows: bool) {
        self.appearance.set_busy_notice(shows);
        self.beside.busy_closed = None;
        if !shows {
            self.tell_busy(false, Instant::now());
        }
    }

    /// Shows a notice about something that went well.
    pub(super) fn report(&mut self, text: String) {
        self.notifications.set_good_news(&text);
        self.notice = Some(text);
    }

    /// Shows why a save failed. The notice goes away when all text is saved.
    pub(super) fn tell_save(&mut self, problem: Option<String>) {
        if problem.is_some() {
            self.notice.clone_from(&problem);
            self.beside.save_problem = problem;
        } else if self.is_saved() {
            let old = self.beside.save_problem.take();
            if old.is_some() && self.notice == old {
                self.notice = None;
            }
        }
    }

    /// Puts a new notice into the list. The open list already shows it, so then
    /// no card is necessary.
    pub(super) fn list_notice(&mut self) {
        self.notifications.record(self.notice.as_deref(), || {
            notifications::clock(&self.localizer)
        });
        if self.notifications.is_open() {
            self.notice = None;
        }
    }

    /// A notice without an action closes by itself.
    pub(super) fn notice_time(&self) -> Subscription<Message> {
        if self.notice.is_none() {
            return Subscription::none();
        }
        iced::time::every(CARD_TIME)
            .with(self.notifications.number())
            .map(|(number, _)| Message::NoticeEnds(number))
    }

    pub(super) fn end_notice(&mut self, number: u64) {
        if self.notifications.number() == number {
            self.notice = None;
        }
    }

    pub(super) fn shown_notice(&self) -> Option<&str> {
        self.notice
            .as_deref()
            .or_else(|| self.offers.last().map(|offer| offer.text.as_str()))
    }

    pub(super) fn offers_saved_files(&self) -> bool {
        self.offers.iter().any(|offer| {
            matches!(
                offer.action,
                NoticeAction::UseSaved | NoticeAction::DeleteRecovered
            )
        })
    }

    pub(super) fn leave_offers(&mut self) {
        self.offers
            .retain(|offer| !offer.action.is_about_the_project());
    }

    pub(super) fn settle_offers(&mut self) {
        let recovered = self.has_recovered_text();
        let outside = self.outside_notice();
        let refused = self.server_age().is_refused();
        self.offers.retain_mut(|offer| match offer.action {
            NoticeAction::UseSaved | NoticeAction::DeleteRecovered => recovered,
            NoticeAction::UseDisk => outside.as_ref().is_some_and(|text| {
                offer.text.clone_from(text);
                true
            }),
            NoticeAction::Reconnect | NoticeAction::UpdateApp => refused,
            _ => true,
        });
    }

    pub(super) fn dismiss_notice(&mut self) -> Task<Message> {
        self.notifications.mark_read();
        if self.notice.take().is_some() {
            return Task::none();
        }
        match self.offers.pop().map(|offer| offer.action) {
            Some(NoticeAction::HideBusy) => self.beside.busy_closed = Some(Instant::now()),
            Some(NoticeAction::StopDraft) => return self.stop_draft(),
            Some(NoticeAction::UseVersion(package)) => self.close_version_offer(&package),
            _ => {}
        }
        Task::none()
    }

    pub(super) fn notice_action(&mut self) -> Task<Message> {
        if self.notice.is_some() {
            return Task::none();
        }
        let Some(action) = self.offers.last().map(|offer| offer.action.clone()) else {
            return Task::none();
        };
        self.notifications.mark_read();
        match action {
            NoticeAction::UseSaved => {
                self.ask_about_recovered_text();
                return Task::none();
            }
            NoticeAction::DeleteRecovered => return self.use_saved_files(),
            NoticeAction::UseDisk => return self.use_disk(),
            _ => {}
        }
        self.offers.pop();
        match action {
            NoticeAction::Adopt(root) => return self.adopt_project(&root),
            NoticeAction::MakeProject(root) => {
                self.new_project = Some(NewProject::in_folder(root));
            }
            NoticeAction::OpenManifest(file) => {
                (self.opener.file)(&file);
            }
            NoticeAction::OpenPage(page) => {
                (self.opener.link)(&page);
            }
            NoticeAction::SupportBundle => self.open_support(),
            NoticeAction::UndoPages => return self.undo_to_locked_pages(),
            NoticeAction::ShowPage(page) => return self.show_page(page),
            NoticeAction::Reconnect => self.connect_again(),
            NoticeAction::HideBusy => self.set_busy_notice(false),
            NoticeAction::StopDraft => return self.stop_draft(),
            NoticeAction::UseVersion(package) => return self.use_version(&package),
            NoticeAction::GetPackages | NoticeAction::GetPackagesAgain => {
                return self.get_offered();
            }
            NoticeAction::UpdateApp => {
                (self.opener.link)(RELEASES);
            }
            NoticeAction::UseSaved | NoticeAction::DeleteRecovered | NoticeAction::UseDisk => {}
        }
        Task::none()
    }

    pub(super) fn notice_balloon(&self, panels_below: usize) -> Option<Element<'_, Message>> {
        let action = self
            .offers
            .last()
            .filter(|_| self.notice.is_none())
            .map(|offer| &offer.action);
        let tone = match action {
            Some(action) => action.tone(),
            None if self.notifications.is_good_news(self.notice.as_deref()) => Tone::Accent,
            None => Tone::Warning,
        };
        let words = action.map(|action| self.localizer.text(action.text_id()));
        Some(notice_bar(self.shown_notice()?, tone, words, panels_below))
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_ui::size;

    use super::super::{ISLANDS, NOTICE, send};
    use super::*;
    use crate::{log_panel, tool_header, toolchain_panel};

    const PAGE: &str = "Open the release page";
    const BUNDLE: &str = "Make a support bundle";

    fn app() -> App {
        App::with_toolchains(presswork_log::LogStore::with_capacity(10), None)
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    #[test]
    fn a_notice_closes_by_itself_but_a_later_one_stays() {
        let mut app = app();
        app.notice = Some("The file did not open.".to_owned());
        send(&mut app, Message::CloseMenu);
        let first = app.notifications.number();
        app.notice = Some("The folder did not open.".to_owned());
        send(&mut app, Message::CloseMenu);

        send(&mut app, Message::NoticeEnds(first));
        assert!(shows(&app, "The folder did not open."));

        let number = app.notifications.number();
        send(&mut app, Message::NoticeEnds(number));
        assert!(!shows(&app, "The folder did not open."));
        assert!(app.notifications.unread() > 0);
    }

    const BUSY: &str = "Do not show this again";

    fn busy_app() -> App {
        let mut app = app();
        app.set_busy_notice(true);
        send(&mut app, Message::Busy(true));
        assert!(shows(&app, BUSY));
        app
    }

    #[test]
    fn the_notice_about_a_busy_computer_goes_away_with_the_load() {
        let mut app = busy_app();

        send(&mut app, Message::Busy(false));

        assert!(!shows(&app, BUSY));
    }

    #[test]
    fn a_closed_notice_about_a_busy_computer_comes_again_after_an_hour() {
        let mut app = busy_app();
        send(&mut app, Message::DismissNotice);
        assert!(!shows(&app, BUSY));

        app.tell_busy(true, Instant::now() + BUSY_REST / 2);
        assert!(!shows(&app, BUSY));

        app.tell_busy(true, Instant::now() + BUSY_REST);
        assert!(shows(&app, BUSY));
    }

    #[test]
    fn a_person_can_stop_the_notice_about_a_busy_computer_for_good() {
        let mut app = busy_app();

        send(&mut app, Message::NoticeAction);
        app.tell_busy(true, Instant::now() + 2 * BUSY_REST);

        assert!(!shows(&app, BUSY));
        assert!(!app.appearance.busy_notice());
    }

    #[test]
    fn a_different_offer_shows_before_the_notice_about_a_busy_computer() {
        let mut app = app();
        app.offer(
            "A release is available.".to_owned(),
            NoticeAction::OpenPage(String::new()),
        );
        app.set_busy_notice(true);

        send(&mut app, Message::Busy(true));

        assert!(shows(&app, PAGE));
    }

    #[test]
    fn an_offer_does_not_close_by_itself() {
        let mut app = app();
        app.offer(
            "A release is available.".to_owned(),
            NoticeAction::OpenPage(String::new()),
        );
        send(&mut app, Message::CloseMenu);

        let number = app.notifications.number();
        send(&mut app, Message::NoticeEnds(number));

        assert!(shows(&app, PAGE));
    }

    /// The notice, and the islands with the lower panels, in a window of this height.
    fn places(app: &App, height: f32) -> [iced::Rectangle; 2] {
        let size = iced::Size::new(1280.0, height);
        let mut ui = iced_test::Simulator::with_size(iced::Settings::default(), size, app.view());
        [NOTICE, ISLANDS].map(|name| ui.find(iced_test::selector::id(name)).unwrap().bounds())
    }

    #[test]
    fn a_notice_does_not_cover_the_panels_below_the_text() {
        let mut app = app();
        app.notice = Some("The file did not open.".to_owned());
        let [notice, islands] = places(&app, 800.0);
        assert!(notice.y + notice.height > islands.y + islands.height - size::PANEL);
        assert!(notice.x > islands.center_x());

        send(&mut app, Message::Logs(log_panel::Message::Toggle));

        let [notice, islands] = places(&app, 800.0);
        assert!(notice.y + notice.height < islands.y + islands.height - size::PANEL);
    }

    #[test]
    fn all_panels_below_the_text_have_one_height() {
        let panels = [
            ("logs", Message::Logs(log_panel::Message::Toggle)),
            (
                "toolchains",
                Message::Toolchains(toolchain_panel::Message::Toggle),
            ),
            (
                "notifications",
                Message::Notifications(notifications::Message::Toggle),
            ),
        ];
        let tops = panels.map(|(name, toggle)| {
            let mut app = app();
            send(&mut app, toggle);
            let hide = iced_test::selector::id(tool_header::hide_id(name));
            let mut ui = simulator(app.view());
            (name, ui.find(hide).unwrap().bounds().y)
        });

        let (_, first) = tops[0];
        let are_level = tops.iter().all(|(_, top)| (top - first).abs() < 0.1);
        assert!(are_level, "{tops:?}");
    }

    #[test]
    fn a_notice_shows_in_the_smallest_window_with_two_panels_below_the_text() {
        let mut app = app();
        app.notice = Some("The file did not open.".to_owned());
        send(&mut app, Message::Logs(log_panel::Message::Toggle));
        send(
            &mut app,
            Message::Toolchains(toolchain_panel::Message::Toggle),
        );

        let [notice, islands] = places(&app, 480.0);

        assert!(notice.y >= islands.y && notice.height > 0.0);
    }

    #[test]
    fn the_open_list_shows_a_notice_in_place_of_the_card() {
        let mut app = app();
        send(
            &mut app,
            Message::Notifications(notifications::Message::Toggle),
        );

        app.notice = Some("The file did not open.".to_owned());
        send(&mut app, Message::CloseMenu);

        assert_eq!(app.notice, None);
        assert!(shows(&app, "The file did not open."));
    }

    #[test]
    fn the_list_has_each_offer_once_and_the_card_stays() {
        let mut app = app();
        for _ in 0..2 {
            app.offer(
                "A release is available.".to_owned(),
                NoticeAction::OpenPage(String::new()),
            );
        }
        assert_eq!(app.notifications.unread(), 1);
        send(
            &mut app,
            Message::Notifications(notifications::Message::Toggle),
        );

        assert!(!shows(&app, "No notifications yet."));
        assert!(shows(&app, PAGE));

        send(&mut app, Message::DismissNotice);
        assert!(!shows(&app, PAGE));
        assert!(shows(&app, "A release is available."));
    }

    #[test]
    fn a_click_on_the_button_of_an_offer_reads_it() {
        let mut app = app();
        app.offer("Stopped.".to_owned(), NoticeAction::SupportBundle);

        send(&mut app, Message::NoticeAction);

        assert_eq!(app.notifications.unread(), 0);
    }

    #[test]
    fn a_later_notice_has_no_button_and_the_offer_comes_back_after_it() {
        let mut app = app();
        app.offer(
            "A release is available.".to_owned(),
            NoticeAction::OpenPage(String::new()),
        );
        assert!(shows(&app, PAGE));

        app.notice = Some("The file did not open.".to_owned());

        assert!(shows(&app, "The file did not open."));
        assert!(!shows(&app, PAGE));
        send(&mut app, Message::NoticeAction);
        send(&mut app, Message::DismissNotice);
        assert!(shows(&app, "A release is available."));
        assert!(shows(&app, PAGE));
        send(&mut app, Message::DismissNotice);
        assert_eq!(app.shown_notice(), None);
    }

    #[test]
    fn two_offers_wait_for_each_other_and_a_new_project_removes_only_its_own() {
        let mut app = app();
        app.offer("Stopped.".to_owned(), NoticeAction::SupportBundle);
        app.offer("Text came back.".to_owned(), NoticeAction::UseSaved);
        assert_eq!(app.shown_notice(), Some("Text came back."));

        app.leave_offers();

        assert_eq!(app.shown_notice(), Some("Stopped."));
        assert!(shows(&app, BUNDLE));
    }

    #[test]
    fn the_offer_of_the_saved_files_goes_away_after_the_text_is_saved() {
        let mut app = app();
        app.offer("Text came back.".to_owned(), NoticeAction::UseSaved);
        app.saved = u64::MAX;
        app.settle_offers();
        assert!(app.offers_saved_files());

        app.saved = app.editor.revision();
        app.settle_offers();

        assert_eq!(app.shown_notice(), None);
    }
}
