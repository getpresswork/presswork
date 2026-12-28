use iced::Task;
use presswork_editor::Action;
use presswork_text::Position;
use presswork_typst::SourceRange;

use super::{App, Message, Positions};
use crate::compiler;
use crate::repair_search::{self, RepairSearch};
use crate::typeset_view;

#[derive(Default)]
pub(super) struct Repairs {
    pub(super) search: Option<RepairSearch>,
    run: u64,
}

impl App {
    pub(super) fn start_repair(&mut self, index: usize) -> Task<Message> {
        self.end_repair();
        let settings = self.typeset_settings();
        let (Some(problem), Some(analysis)) = (self.quality.get(index), &self.pages_analysis)
        else {
            return Task::none();
        };
        self.repairs.run += 1;
        let marks = self.preview.problem_marks().to_vec();
        let (search, trials) =
            RepairSearch::start(self.repairs.run, index, problem, analysis, settings, marks);
        self.repairs.search = Some(search);
        Task::batch([self.show_layout_problem(index), trials.map(repair_message)])
    }

    pub(super) fn repair_message(&mut self, message: repair_search::Message) -> Task<Message> {
        match message {
            repair_search::Message::Close => {
                self.end_repair();
                self.preview.render(Message::PagesRendered)
            }
            repair_search::Message::Use => self.use_repair(),
            message => {
                if let Some(search) = &mut self.repairs.search
                    && search.update(message)
                {
                    let (pages, marks) = search.shown_pages();
                    self.preview.show(pages, compiler::SCALE);
                    self.preview.set_problem_marks(marks);
                    return self.preview.render(Message::PagesRendered);
                }
                Task::none()
            }
        }
    }

    /// The preview shows the pages of the document again.
    pub(super) fn end_repair(&mut self) {
        if let Some(search) = self.repairs.search.take()
            && search.shown_repair().is_some()
        {
            let (pages, marks) = search.pages_before();
            self.preview.show(pages, compiler::SCALE);
            self.preview.set_problem_marks(marks);
        }
    }

    fn use_repair(&mut self) -> Task<Message> {
        let Some(repair) = self
            .repairs
            .search
            .as_ref()
            .and_then(RepairSearch::shown_repair)
            .cloned()
        else {
            return Task::none();
        };
        let (file, range) = match repair.source {
            SourceRange::Main(range) => (None, range),
            SourceRange::File(path, range) => (Some(path), range),
        };
        if !self.open_source(file.as_deref()) {
            return Task::none();
        }
        let map = self.positions_map(Positions::Preview, file.is_none());
        let place = map.range_to_editor(range);
        let text = self.editor.document().buffer();
        let is_same = place.end <= text.len()
            && text.slice(Position::new(place.start)..Position::new(place.end)) == repair.before;
        if !is_same {
            self.notice = Some(self.localizer.text("repair-text-changed"));
            self.end_repair();
            return Task::none();
        }
        let edits = repair
            .edits
            .into_iter()
            .map(|(range, words)| {
                let start = map.to_editor(range.start, true);
                let end = map.to_editor(range.end, false).max(start);
                (Position::new(start)..Position::new(end), words)
            })
            .collect();
        // The pages of the repair stay until the new ones are ready.
        self.repairs.search = None;
        self.move_cursor(place.start);
        self.edit(Action::ReplaceAll(edits))
    }
}

fn repair_message(message: repair_search::Message) -> Message {
    Message::Typeset(typeset_view::Message::Repair(message))
}

#[cfg(test)]
mod tests {
    use iced::widget::Id;
    use iced_test::simulator;
    use presswork_editor::Editor;
    use presswork_log::LogStore;
    use presswork_typst::page_prints;

    use super::super::send;
    use super::*;
    use crate::testing::run_task;
    use crate::workspace::Workspace;

    const WORDS: &str = "The printers of the town kept their type in wooden cases near the \
        window, where the light was good until late in the afternoon. Each evening an apprentice \
        put the letters back, and in the morning the compositors began again with clean hands.";
    const TRIES: &str = "Presswork prepares the versions…";
    const TIGHTER: &str = "Letterspacing −0.25%";
    const NOW: &str = "As it is now";

    fn book(words: &str) -> String {
        format!(
            "#set page(width: 228pt, height: 300pt, margin: 30pt)\n\
             #set text(size: 10pt, hyphenate: false)\n\
             #set par(justify: true)\n{words}"
        )
    }

    fn app(words: &str) -> App {
        let mut app = App::with_toolchains(LogStore::with_capacity(10), None);
        send(&mut app, Message::SelectWorkspace(Workspace::Write));
        app.editor = Editor::new(&book(words));
        app.compile_now();
        send(&mut app, Message::SelectWorkspace(Workspace::Typeset));
        app
    }

    fn click(app: &mut App, id: &str) -> Vec<Message> {
        let mut ui = simulator(app.view());
        ui.click(Id::from(id.to_owned())).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        messages
            .into_iter()
            .flat_map(|message| run_task(app.update(message)))
            .collect()
    }

    fn click_words(app: &mut App, words: &str) {
        let mut ui = simulator(app.view());
        ui.click(words).unwrap();
        let messages: Vec<Message> = ui.into_messages().collect();
        for message in messages {
            send(app, message);
        }
    }

    fn repaired_app() -> App {
        let mut app = app(WORDS);
        for message in click(&mut app, "qa-repair-0") {
            send(&mut app, message);
        }
        app
    }

    fn text(app: &App) -> String {
        app.editor.document().buffer().to_string()
    }

    fn shows(app: &App, words: &str) -> bool {
        simulator(app.view()).find(words).is_ok()
    }

    fn shown_prints(app: &App) -> Vec<u128> {
        page_prints(app.preview.document().unwrap())
    }

    #[test]
    fn a_search_shows_the_first_repair_in_the_preview() {
        let mut app = app(WORDS);
        let before = shown_prints(&app);

        let trials = click(&mut app, "qa-repair-0");
        assert!(shows(&app, TRIES));
        for message in trials {
            send(&mut app, message);
        }

        assert!(shows(&app, TIGHTER));
        assert!(shows(&app, "Only page 1 changes"));
        assert_ne!(shown_prints(&app), before);
        assert_eq!(app.preview.problem_marks(), []);
        assert_eq!(text(&app), book(WORDS));
    }

    #[test]
    fn the_pages_as_they_are_can_be_compared_with_a_repair() {
        let mut app = repaired_app();
        let repaired = shown_prints(&app);

        click_words(&mut app, NOW);
        let before = shown_prints(&app);
        assert_eq!(app.preview.problem_marks().len(), 2);
        click_words(&mut app, TIGHTER);

        assert_ne!(before, repaired);
        assert_eq!(shown_prints(&app), repaired);
    }

    #[test]
    fn the_used_repair_corrects_the_text_in_one_step() {
        let mut app = repaired_app();
        let repaired = shown_prints(&app);

        click_words(&mut app, "Use this version");

        let corrected = format!("#text(tracking: -0.0025em)[{WORDS}]");
        assert_eq!(text(&app), book(&corrected));
        assert!(app.repairs.search.is_none());
        assert!(app.cursor().offset() >= book("").len());
        assert_eq!(shown_prints(&app), repaired);
        app.compile_now();
        assert_eq!(shown_prints(&app), repaired);
        assert_eq!(app.quality.len(), 0);
        send(&mut app, Message::Editor(Action::Undo));
        assert_eq!(text(&app), book(WORDS));
    }

    #[test]
    fn escape_and_other_workspaces_show_the_pages_as_they_were() {
        for close in [Message::Escape, Message::SelectWorkspace(Workspace::Write)] {
            let mut app = app(WORDS);
            let before = shown_prints(&app);
            for message in click(&mut app, "qa-repair-0") {
                send(&mut app, message);
            }

            send(&mut app, close);

            assert!(app.repairs.search.is_none());
            assert_eq!(shown_prints(&app), before);
            assert_eq!(app.preview.problem_marks().len(), 2);
        }
    }

    #[test]
    fn a_change_of_the_text_ends_the_search() {
        let mut app = app(WORDS);
        let trials = click(&mut app, "qa-repair-0");

        send(
            &mut app,
            Message::Editor(Action::Insert(" More.".to_owned())),
        );
        for message in trials {
            send(&mut app, message);
        }

        assert!(app.repairs.search.is_none());
        assert!(!shows(&app, TIGHTER));
    }

    #[test]
    fn a_paragraph_without_a_repair_says_what_to_do() {
        let words = "Responsibilities notwithstanding, internationalization characterizes \
            incomprehensible misunderstandings about institutionalization.";
        let mut app = app(words);

        for message in click(&mut app, "qa-repair-0") {
            send(&mut app, message);
        }

        assert!(shows(
            &app,
            "No letterspacing from −1% to +1% corrects this paragraph without a new problem. \
             Change some words."
        ));
        assert!(!shows(&app, "Use this version"));
        click_words(&mut app, "Close");
        assert!(app.repairs.search.is_none());
    }

    #[test]
    fn a_search_without_a_version_to_try_says_that_the_text_comes_from_code() {
        let mut app = app(WORDS);

        for message in click(&mut app, "qa-repair-0") {
            if !matches!(
                message,
                Message::Typeset(typeset_view::Message::Repair(
                    repair_search::Message::Tried(..)
                ))
            ) {
                send(&mut app, message);
            }
        }

        assert!(shows(
            &app,
            "The text of this paragraph comes from code, so Presswork cannot change it."
        ));
    }
}
