//! The recognized text next to the pages of the reader: both sides show the same selected words.

use std::ops::Range;
use std::sync::Arc;

use iced::Task;
use presswork_api::NewTextFix;
use presswork_ocr::PageText;

use super::{Letters, Message, PdfView, READ_AT};
use crate::scan_text::{Message as ScanMessage, PageFix};
use crate::server_dialog::Problem;

/// The doubtful word that the reader selects as soon as it shows the page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Wanted {
    page: usize,
    forward: bool,
}

impl PdfView {
    /// Gets the corrections of the recognized text again.
    pub(crate) fn reload_scan_text(&self) -> Task<Message> {
        self.scan.reload().map(Message::Scan)
    }

    /// Takes the corrections from the file of the project.
    pub(crate) fn set_fixes(&mut self, fixes: Vec<PageFix>) {
        let pages = self.scan.set_fixes(fixes);
        self.put_texts(pages);
    }

    pub(super) fn put_text(&mut self, page: usize, text: Arc<PageText>) {
        let text = self.scan.keep(page, text);
        self.texts.insert(page, text);
    }

    /// The letters have different numbers after a correction, so the selection finds its place
    /// again.
    fn put_texts(&mut self, pages: Vec<(usize, Arc<PageText>)>) {
        for (page, text) in pages {
            let before = self.texts.insert(page, Arc::clone(&text));
            if let Some(chosen) = self.selection.filter(|chosen| chosen.page == page) {
                let is_to_check = self.to_check == Some(chosen);
                self.selection = before.and_then(|before| moved(chosen, &before, &text));
                self.to_check = self.selection.filter(|_| is_to_check);
            }
            self.search_page_again(page);
        }
    }

    pub(super) fn has_scan_text(&self) -> bool {
        self.scan.has(self.current_page())
    }

    pub(super) fn scan_message(&mut self, message: ScanMessage) -> Task<Message> {
        match message {
            ScanMessage::Toggle => self.toggle_scan_text(),
            ScanMessage::Loaded(Ok(fixes)) => {
                self.set_fixes(fixes.into_iter().map(PageFix::from).collect());
                Task::none()
            }
            ScanMessage::Loaded(Err(problem)) => {
                // An older server keeps no corrections. The person reads it after a first one.
                if problem != Problem::Status(404) {
                    self.scan.set_problem(problem);
                }
                Task::none()
            }
            ScanMessage::Sent(Ok(())) => Task::none(),
            ScanMessage::Sent(Err(problem)) => {
                self.scan.set_problem(problem);
                self.reload_scan_text()
            }
            ScanMessage::Select(words) => {
                let shown = self.select_words(&words);
                Task::batch([shown, self.scan.focus_field()])
            }
            ScanMessage::Next => self.step_doubt(true),
            ScanMessage::Previous => self.step_doubt(false),
            ScanMessage::Input(words) => {
                self.scan.write(words);
                Task::none()
            }
            ScanMessage::Change => self.correct(self.scan.change(), true),
            ScanMessage::Keep => self.correct(self.scan.same(), true),
            ScanMessage::PutBack => self.correct(self.scan.same(), false),
            ScanMessage::Dictionaries => Task::done(Message::Dictionaries),
            ScanMessage::CopyPage => match self.page_paragraphs() {
                paragraphs if paragraphs.is_empty() => Task::none(),
                paragraphs => iced::clipboard::write(paragraphs.join("\n\n")),
            },
        }
    }

    fn toggle_scan_text(&mut self) -> Task<Message> {
        let opens = !self.scan.is_open();
        self.scan.set_open(opens);
        if !opens {
            return Task::none();
        }
        self.notes.close();
        if self.selection.is_none() {
            self.wanted = Some(Wanted {
                page: self.current_page(),
                forward: true,
            });
        }
        Task::none()
    }

    fn step_doubt(&mut self, forward: bool) -> Task<Message> {
        let place = self.scan.place(forward);
        if let Some(words) = self.scan.doubt_from(place, forward) {
            let shown = self.select_words(&words);
            return Task::batch([shown, self.scan.focus_field()]);
        }
        let page = self.current_page();
        let next = if forward {
            Some(page + 1).filter(|next| *next < self.sizes().len())
        } else {
            page.checked_sub(1)
        };
        let Some(page) = next else {
            return Task::none();
        };
        self.selection = None;
        self.wanted = Some(Wanted { page, forward });
        self.show(page, 0.0)
    }

    fn select_words(&mut self, words: &Range<usize>) -> Task<Message> {
        self.wanted = None;
        let Some(page) = self.scan.page() else {
            return Task::none();
        };
        let Some(text) = self.texts.get(&page) else {
            return Task::none();
        };
        let Some((from, to)) = text.letters_in(words.clone()) else {
            return Task::none();
        };
        let areas = text.areas(from, to);
        let top = areas.first().map_or(0.0, |area| area.y);
        let bottom = areas.last().map_or(top, |area| area.y + area.height);
        self.selection = Some(Letters { page, from, to });
        self.to_check = self.selection;
        if self.is_in_view(page, top) && self.is_in_view(page, bottom) {
            return Task::none();
        }
        let above = self
            .viewport
            .map_or(0.0, |viewport| viewport.height * READ_AT);
        self.show(page, top * self.known_scale() - above)
    }

    /// Changes the words at once, and sends the correction to the server or to the file.
    fn correct(&mut self, fix: Option<PageFix>, has_words: bool) -> Task<Message> {
        let Some(fix) = fix else {
            return self.step_doubt(true);
        };
        let new = fix.to_send(has_words);
        let place = self.scan.place(false);
        let pages = self.scan.set_fixes(self.scan.with(fix, has_words));
        self.put_texts(pages);
        let sent = self.send_fix(new);
        let page = self.current_page();
        self.show_scan_text(page);
        let next = self
            .scan
            .doubt_from(place.saturating_sub(1), true)
            .or_else(|| self.scan.doubt_from(0, true))
            .filter(|_| has_words);
        let Some(next) = next else {
            return sent;
        };
        let shown = self.select_words(&next);
        Task::batch([sent, shown, self.scan.focus_field()])
    }

    fn send_fix(&mut self, new: NewTextFix) -> Task<Message> {
        match self.scan.send(new.clone()) {
            Some(sent) => sent.map(Message::Scan),
            None => Task::done(Message::KeepFix(new)),
        }
    }

    /// Other dictionaries know other words.
    pub(super) fn check_scan_text_again(&mut self) {
        self.scan.expire();
        if self.scan.is_open() {
            self.show_scan_text(self.current_page());
        }
    }

    fn show_scan_text(&mut self, page: usize) -> bool {
        let text = self.texts.get(&page).cloned();
        self.scan.show(page, text.as_ref(), &self.dictionaries)
    }

    /// The panel follows the page in view and the selected words.
    pub(super) fn follow_scan_text(&mut self) -> Task<Message> {
        if !self.scan.is_open() {
            return Task::none();
        }
        let page = self.current_page();
        let has_turned = self.show_scan_text(page);
        let mut tasks = Vec::new();
        // The page arrives later: after the scroll, and after its text is ready.
        let is_ready = self.scan.page() == Some(page);
        let wanted = self.wanted.filter(|wanted| is_ready && wanted.page == page);
        if let Some(Wanted { forward, .. }) = wanted {
            self.wanted = None;
            let place = if forward { 0 } else { usize::MAX };
            if let Some(words) = self.scan.doubt_from(place, forward) {
                tasks.push(self.select_words(&words));
                tasks.push(self.scan.focus_field());
            }
        }
        let letters = self
            .selection
            .filter(|chosen| chosen.page == page)
            .and_then(|chosen| self.texts.get(&page)?.range(chosen.from, chosen.to));
        if self.scan.choose(letters) {
            tasks.push(self.scan.show_chosen());
        } else if has_turned {
            tasks.push(self.scan.show_top());
        }
        Task::batch(tasks)
    }

    #[cfg(test)]
    pub(crate) fn doubtful_words(&self) -> usize {
        self.scan.doubtful_words().len()
    }

    #[cfg(test)]
    pub(crate) fn page_words(&self, page: usize) -> String {
        let text = self.texts.get(&page);
        text.map_or_else(String::new, |text| text.text().trim_end().to_owned())
    }

    fn page_paragraphs(&self) -> Vec<String> {
        let text = self.texts.get(&self.current_page());
        text.map_or_else(Vec::new, |text| {
            self.joined(&text.paragraphs().paragraphs, text)
        })
    }
}

/// The same place on the page in a text with different letters.
fn moved(chosen: Letters, before: &PageText, after: &PageText) -> Option<Letters> {
    let at = |letter: usize| {
        let area = before.areas(letter, letter).first().copied()?;
        after.nearest(area.x + area.width / 2.0, area.y + area.height / 2.0)
    };
    Some(Letters {
        from: at(chosen.from)?,
        to: at(chosen.to)?,
        ..chosen
    })
}

#[cfg(test)]
mod tests {
    use iced::Point;
    use iced_test::simulator;
    use presswork_api::TextFix;
    use presswork_language::{Dictionaries, Dictionary};
    use presswork_ocr::testing::{lines, pdf};
    use presswork_ocr::{Fix, PdfReader};

    use super::super::{Gesture, PADDING, Place, Spot, Viewport, pdf_notes};
    use super::*;
    use crate::i18n::Localizer;
    use crate::testing::run_task;

    const WORDS: &str = "a the wick of candle draws melted wax upward it was first made in by hand \
                         and flame kept its shape fold paper before you print";

    /// A page with a picture above the recognized text.
    pub(crate) fn scanned(words: &[&str]) -> String {
        lines(words).replacen("Td\n", "Td 3 Tr\n", 1)
    }

    pub(crate) fn dictionaries() -> Arc<Dictionaries> {
        let words: Vec<&str> = WORDS.split_whitespace().collect();
        let list = format!("{}\n{}\n", words.len(), words.join("\n"));
        let mut dictionaries = Dictionaries::default();
        let dictionary = Dictionary::new(b"SET UTF-8\n", list.as_bytes()).unwrap();
        dictionaries.insert("en", dictionary);
        Arc::new(dictionaries)
    }

    /// Returns the corrections for the project.
    fn settle(view: &mut PdfView, message: Message) -> Vec<NewTextFix> {
        let mut waiting = vec![message];
        let mut kept = Vec::new();
        while let Some(message) = waiting.pop() {
            if let Message::KeepFix(fix) = &message {
                kept.push(fix.clone());
            }
            waiting.extend(run_task(view.update(message)));
        }
        kept
    }

    fn scan(view: &mut PdfView, message: ScanMessage) -> Vec<NewTextFix> {
        settle(view, Message::Scan(message))
    }

    fn book() -> PdfReader {
        PdfReader::open(pdf(&[
            scanned(&[
                "The wick of a candle draws",
                "the rnelted wax upward. It was",
                "first made by hand, and the flarne",
                "kept its shape.",
            ]),
            scanned(&["Fold the papcr before you print."]),
            lines(&["The candle kept its rnelted shape."]),
        ]))
        .unwrap()
    }

    fn reading() -> PdfView {
        let mut view = PdfView::local("scan.pdf".to_owned());
        view.set_dictionaries(dictionaries());
        settle(&mut view, Message::Opened(Ok(book())));
        view
    }

    fn open() -> PdfView {
        let mut view = reading();
        scan(&mut view, ScanMessage::Toggle);
        view
    }

    fn selected(view: &PdfView) -> String {
        let Some(chosen) = view.selection else {
            return String::new();
        };
        let text = &view.texts[&chosen.page];
        text.text()[text.range(chosen.from, chosen.to).unwrap()].to_owned()
    }

    fn page_text(view: &PdfView, page: usize) -> &str {
        view.texts[&page].text().trim_end()
    }

    fn new(page: u32, start: u32, was: &str, words: Option<&str>) -> NewTextFix {
        NewTextFix {
            page,
            start,
            was: was.to_owned(),
            words: words.map(str::to_owned),
        }
    }

    #[test]
    fn the_first_doubtful_word_is_ready_for_a_correction() {
        let view = open();

        assert_eq!(view.scan.doubtful_words(), ["rnelted", "flarne"]);
        assert_eq!(selected(&view), "rnelted");
        assert_eq!(view.scan.field_words().as_deref(), Some("melted"));
    }

    #[test]
    fn a_change_goes_to_the_next_doubtful_word_and_keeps_the_last_one_selected() {
        let mut view = open();

        let first = scan(&mut view, ScanMessage::Change);
        assert_eq!(first, [new(1, 31, "rnelted", Some("melted"))]);
        assert_eq!(selected(&view), "flarne");
        assert_eq!(view.scan.field_words().as_deref(), Some("flame"));

        scan(&mut view, ScanMessage::Input("blaze".to_owned()));
        scan(&mut view, ScanMessage::Change);
        assert_eq!(view.scan.doubtful_words(), [""; 0]);
        assert_eq!(selected(&view), "blaze");
        assert!(page_text(&view, 0).contains("the melted wax upward."));
        assert!(page_text(&view, 0).contains("and the blaze\nkept"));
    }

    #[test]
    fn a_word_that_a_person_keeps_is_correct_on_all_pages() {
        let mut view = open();

        let kept = scan(&mut view, ScanMessage::Keep);

        assert_eq!(kept, [new(1, 31, "rnelted", Some("rnelted"))]);
        assert_eq!(view.scan.doubtful_words(), ["flarne"]);
        assert!(page_text(&view, 0).contains("rnelted"));
    }

    #[test]
    fn undo_brings_the_recognized_words_back() {
        let mut view = open();
        scan(&mut view, ScanMessage::Change);
        let place = page_text(&view, 0).find("melted").unwrap();

        scan(&mut view, ScanMessage::Select(place..place + 6));
        let back = scan(&mut view, ScanMessage::PutBack);

        assert_eq!(back, [new(1, 31, "rnelted", None)]);
        assert!(page_text(&view, 0).contains("rnelted"));
        assert_eq!(view.scan.doubtful_words(), ["rnelted", "flarne"]);
    }

    #[test]
    fn the_arrows_go_through_the_doubtful_words_of_all_pages() {
        let mut view = open();

        scan(&mut view, ScanMessage::Next);
        assert_eq!(selected(&view), "flarne");
        scan(&mut view, ScanMessage::Next);
        assert_eq!(selected(&view), "papcr");
        scan(&mut view, ScanMessage::Previous);
        assert_eq!(selected(&view), "flarne");
    }

    fn scrolled(top: f32) -> Message {
        Message::Scrolled(Viewport {
            top,
            height: 600.0,
            width: 800.0,
            content: iced::Size::new(788.0, 3200.0),
        })
    }

    #[test]
    fn the_first_word_of_the_next_page_waits_for_the_scroll() {
        let mut view = open();
        settle(&mut view, scrolled(0.0));
        scan(&mut view, ScanMessage::Next);
        assert_eq!(selected(&view), "flarne");

        scan(&mut view, ScanMessage::Next);
        assert_eq!((view.current_page(), selected(&view)), (0, String::new()));
        settle(&mut view, scrolled(1000.0));

        assert_eq!(
            (view.current_page(), selected(&view)),
            (1, "papcr".to_owned())
        );
    }

    #[test]
    fn a_word_that_the_edge_cuts_moves_into_the_view() {
        let mut view = open();
        settle(&mut view, scrolled(0.0));
        scan(&mut view, ScanMessage::Next);
        let text = &view.texts[&0];
        let (from, to) = text
            .letters_in(text.text().find("flarne").map(|at| at..at + 6).unwrap())
            .unwrap();
        let middle = text
            .areas(from, to)
            .first()
            .map(|area| area.y + area.height / 2.0)
            .unwrap();
        let first = Place {
            page: 0,
            within: 0.0,
        };
        let scale = view.known_scale();
        let middle = view.top_of(first, scale) + middle * scale;
        let moved = |view: &mut PdfView, height: f32| {
            view.place = first;
            view.viewport = view.viewport.map(|viewport| Viewport {
                top: 0.0,
                height,
                ..viewport
            });
            let words = view.texts[&0]
                .text()
                .find("flarne")
                .map(|at| at..at + 6)
                .unwrap();
            let _ = view.select_words(&words);
            view.place != first
        };

        assert!(moved(&mut view, middle + PADDING));
        assert!(!moved(&mut view, middle + PADDING + 40.0));
    }

    #[test]
    fn a_page_without_a_doubtful_word_shows_from_its_top() {
        let mut view = open();
        settle(&mut view, scrolled(0.0));

        settle(&mut view, scrolled(2000.0));

        assert_eq!(view.current_page(), 2);
        assert_eq!(
            selected(&view),
            "rnelted",
            "the selection stays on its page"
        );
        assert_eq!(view.scan.field_words(), None);
    }

    #[test]
    fn the_panel_takes_the_words_that_a_person_selects_on_the_page() {
        let mut view = open();
        let text = Arc::clone(&view.texts[&0]);
        let (from, to) = text.find("first")[0];
        let (from, to) = (text.areas(from, from)[0], text.areas(to, to)[0]);
        let point = |area: presswork_ocr::Area| iced::Point::new(area.x + 1.0, area.y + 4.0);

        settle(&mut view, Message::Gesture(0, Gesture::Press(point(from))));
        settle(&mut view, Message::Gesture(0, Gesture::Drag(point(to))));

        assert_eq!(view.scan.field_words().as_deref(), Some("first"));
        let (_, last) = text.find("shape")[0];
        let last = text.areas(last, last)[0];
        settle(&mut view, Message::Gesture(0, Gesture::Drag(point(last))));
        assert_eq!(view.scan.field_words(), None, "more than one line");
    }

    #[test]
    fn a_dictionary_that_comes_later_checks_the_page_again() {
        let mut view = PdfView::local("scan.pdf".to_owned());
        settle(&mut view, Message::Opened(Ok(book())));
        scan(&mut view, ScanMessage::Toggle);
        assert_eq!(view.scan.doubtful_words(), [""; 0]);
        let localizer = Localizer::english();
        assert!(
            simulator(view.view(&localizer))
                .find("Add a dictionary…")
                .is_ok()
        );

        view.set_dictionaries(dictionaries());

        assert_eq!(view.scan.doubtful_words(), ["rnelted", "flarne"]);
        assert!(simulator(view.view(&localizer)).find("2 to check").is_ok());
    }

    #[test]
    fn a_page_with_printed_text_has_no_doubtful_words() {
        let mut view = open();

        let _ = view.show(2, 0.0);
        settle(&mut view, Message::Density(2.0));

        assert_eq!(view.current_page(), 2);
        assert_eq!(view.scan.doubtful_words(), [""; 0]);
        assert!(!view.has_scan_text());
        assert!(page_text(&view, 2).contains("rnelted"));
    }

    #[test]
    fn the_search_and_the_copied_text_have_the_corrected_words() {
        let mut view = open();
        settle(&mut view, Message::Query("melted".to_owned()));
        settle(&mut view, Message::Find);
        assert!(view.current_match().is_none_or(|found| found.page != 0));

        view.selection = None;
        let place = page_text(&view, 0).find("rnelted").unwrap();
        scan(&mut view, ScanMessage::Select(place..place + 7));
        scan(&mut view, ScanMessage::Change);

        let found = view.search.as_ref().unwrap();
        assert_eq!(
            found.found.iter().filter(|found| found.page == 0).count(),
            1
        );
        assert_eq!(
            view.page_paragraphs(),
            [
                "The wick of a candle draws the melted wax upward. It was first made by hand, and \
                 the flarne kept its shape."
            ]
        );
    }

    #[test]
    fn a_word_to_check_is_not_a_quotation() {
        let mut view = open();
        view.key = Some("history".to_owned());
        scan(&mut view, ScanMessage::Next);
        assert_eq!(selected(&view), "flarne");

        assert!(view.insertion().unwrap().is_page);
        assert_eq!(view.citation().as_deref(), Some("@history[p. 1]"));
        let localizer = Localizer::english();
        let mut ui = simulator(view.view_beside(&localizer));
        assert!(ui.find("Insert the page").is_ok());
        assert!(ui.find("Insert the text").is_err());
    }

    #[test]
    fn a_correction_leaves_the_commands_for_the_page() {
        let mut view = open();

        scan(&mut view, ScanMessage::Change);

        assert_eq!(selected(&view), "flarne");
        assert!(view.insertion().unwrap().is_page);
    }

    #[test]
    fn the_words_that_a_person_selects_are_a_quotation() {
        let mut view = open();
        scan(&mut view, ScanMessage::Next);
        let Letters { page, from, .. } = view.selection.unwrap();
        let area = view.texts[&page].areas(from, from)[0];
        let place = Point::new(area.x + area.width / 2.0, area.y + area.height / 2.0);

        settle(&mut view, Message::Gesture(page, Gesture::Word(place)));

        assert_eq!(selected(&view), "flarne");
        assert!(!view.insertion().unwrap().is_page);
    }

    #[test]
    fn a_correction_of_another_person_keeps_the_selected_words() {
        let mut view = open();
        scan(&mut view, ScanMessage::Next);
        assert_eq!(selected(&view), "flarne");
        scan(&mut view, ScanMessage::Input("flame".to_owned()));
        let other = TextFix {
            page: 1,
            start: 31,
            was: "rnelted".to_owned(),
            words: "melted, warm".to_owned(),
            author_id: None,
            author_name: "Ben Cole".to_owned(),
            created_at: jiff::Timestamp::UNIX_EPOCH,
        };

        scan(&mut view, ScanMessage::Loaded(Ok(vec![other])));

        assert!(page_text(&view, 0).contains("melted, warm wax"));
        assert_eq!(selected(&view), "flarne");
        assert_eq!(view.scan.field_words().as_deref(), Some("flame"));
    }

    #[test]
    fn a_word_of_the_field_can_be_empty() {
        let mut view = open();

        scan(&mut view, ScanMessage::Input("  ".to_owned()));
        let sent = scan(&mut view, ScanMessage::Change);

        assert_eq!(sent, [new(1, 31, "rnelted", Some(""))]);
        assert!(page_text(&view, 0).contains("draws\nthe wax upward."));
    }

    #[test]
    fn the_notes_and_the_recognized_text_do_not_show_at_the_same_time() {
        let mut view = open();

        settle(&mut view, Message::Notes(pdf_notes::Message::Toggle));
        assert!(!view.scan.is_open());

        scan(&mut view, ScanMessage::Toggle);
        assert!(view.scan.is_open() && !view.notes.is_open());
    }

    #[test]
    fn the_panel_shows_the_words_their_number_and_the_commands() {
        let view = open();
        let localizer = Localizer::english();

        for spot in [Spot::Research, Spot::Beside, Spot::Window] {
            let mut ui = simulator(view.view_at(spot, &localizer));

            for words in ["Text of page 1", "2 to check", "rnelted", "Change", "Keep"] {
                assert!(ui.find(words).is_ok(), "{spot:?}: {words}");
            }
        }
    }

    #[test]
    fn a_problem_of_the_server_shows_and_the_page_gets_its_words_back() {
        let mut view = open();

        scan(&mut view, ScanMessage::Sent(Err(Problem::Status(404))));

        let localizer = Localizer::english();
        let mut ui = simulator(view.view(&localizer));
        assert!(ui.find(localizer.text("reader-text-old-server")).is_ok());
    }

    #[test]
    fn a_correction_from_the_file_of_the_project_shows_on_its_page() {
        let mut view = reading();
        let fix = Fix {
            start: 9,
            was: "papcr".to_owned(),
            words: "paper".to_owned(),
        };

        view.set_fixes(vec![PageFix::new(1, fix)]);

        assert_eq!(page_text(&view, 1), "Fold the paper before you print.");
        view.set_fixes(Vec::new());
        assert_eq!(page_text(&view, 1), "Fold the papcr before you print.");
    }
}
