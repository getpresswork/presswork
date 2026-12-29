use std::sync::Arc;
use std::time::Duration;

use iced::futures::channel::mpsc;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill, Task, padding};
use presswork_i18n::numbers;
use presswork_preview::ProblemMark;
use presswork_project::TypesetSettings;
use presswork_typst::{Analysis, Output, PageNames, Problem, Repair, Stop, Trial, sort_repairs};
use presswork_ui::widget::{small_button, text};
use presswork_ui::{font_size, space as gap, style};

use crate::i18n::{FluentArgs, Localizer};

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Tried(u64, Box<Trial>),
    Ended(u64),
    /// Shows the repair with this change, or the pages as they are.
    Show(Option<i32>),
    Use,
    Close,
}

/// The trials for one problem of the layout.
#[derive(Debug)]
pub(crate) struct RepairSearch {
    run: u64,
    problem: usize,
    trials: Option<(usize, usize)>,
    ended: bool,
    selected: bool,
    shown: Option<i32>,
    found: Vec<Repair>,
    before: Arc<Output>,
    page_names: PageNames,
    marks: Vec<ProblemMark>,
    stop: Stop,
}

impl RepairSearch {
    pub(crate) fn start(
        run: u64,
        index: usize,
        problem: &Problem,
        analysis: &Analysis,
        settings: TypesetSettings,
        marks: Vec<ProblemMark>,
    ) -> (Self, Task<Message>) {
        let stop = Stop::new(Duration::MAX);
        let search = Self {
            run,
            problem: index,
            trials: None,
            ended: false,
            selected: false,
            shown: None,
            found: Vec::new(),
            page_names: analysis.page_names().clone(),
            before: Arc::new(Output {
                analysis: Some(analysis.clone()),
                ..Output::default()
            }),
            marks,
            stop: stop.clone(),
        };
        let (sender, receiver) = mpsc::unbounded();
        let (problem, analysis) = (problem.clone(), analysis.clone());
        let spawned = presswork_typst::thread("repair").spawn(move || {
            analysis.repair(&problem, &settings, &stop, |trial| {
                let _ = sender.unbounded_send(Message::Tried(run, Box::new(trial)));
            });
            let _ = sender.unbounded_send(Message::Ended(run));
        });
        if let Err(error) = spawned {
            tracing::error!(%error, "The repair thread did not start");
        }
        (search, Task::stream(receiver))
    }

    pub(crate) fn problem(&self) -> usize {
        self.problem
    }

    /// Gives true if the preview must show different pages.
    pub(crate) fn update(&mut self, message: Message) -> bool {
        match message {
            Message::Tried(run, trial) if run == self.run => {
                self.trials = Some((trial.number, trial.count));
                self.found.extend(trial.repair);
            }
            Message::Ended(run) if run == self.run => {
                self.ended = true;
                sort_repairs(&mut self.found);
                let lost = self.shown.is_some() && self.shown_repair().is_none();
                if !self.selected || lost {
                    self.shown = self.found.first().map(|repair| repair.change);
                    return self.shown.is_some() || lost;
                }
            }
            Message::Show(change) => {
                self.selected = true;
                let is_new = change != self.shown;
                self.shown = change;
                return is_new;
            }
            Message::Tried(..) | Message::Ended(_) | Message::Use | Message::Close => {}
        }
        false
    }

    pub(crate) fn shown_repair(&self) -> Option<&Repair> {
        let shown = self.shown?;
        self.found.iter().find(|repair| repair.change == shown)
    }

    /// The marks of the problems belong only to the pages as they were.
    pub(crate) fn shown_pages(&self) -> (&Output, Vec<ProblemMark>) {
        match self.shown_repair() {
            Some(repair) => (&repair.output, Vec::new()),
            None => self.pages_before(),
        }
    }

    pub(crate) fn pages_before(&self) -> (&Output, Vec<ProblemMark>) {
        (&self.before, self.marks.clone())
    }

    pub(crate) fn view<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let note = |words: String| {
            container(text(words).size(font_size::SMALL).style(style::muted))
                .padding([gap::XXS, gap::S])
        };
        let mut content = column![].spacing(gap::XXS);
        if !self.found.is_empty() {
            content = content.push(self.version(None, localizer));
            for repair in &self.found {
                content = content.push(self.version(Some(repair), localizer));
            }
        }
        if let Some(words) = self.state_words(localizer) {
            content = content.push(note(words));
        }
        let has_choice = !self.ended || !self.found.is_empty();
        let close = if has_choice {
            "repair-cancel"
        } else {
            "repair-close"
        };
        let close = small_button(localizer.text(close), style::ghost).on_press(Message::Close);
        let mut buttons = row![].spacing(gap::S);
        if !self.found.is_empty() {
            let use_it = small_button(localizer.text("repair-use"), style::primary)
                .on_press_maybe(self.shown_repair().map(|_| Message::Use));
            buttons = buttons.push(use_it);
        }
        container(content.push(container(buttons.push(close)).padding([gap::XS, gap::S])))
            .padding(padding::left(gap::L))
            .width(Fill)
            .into()
    }

    fn state_words(&self, localizer: &Localizer) -> Option<String> {
        let mut args = FluentArgs::new();
        match (self.ended, self.trials) {
            (false, trials) => {
                let (number, count) = trials.unwrap_or_default();
                if count == 0 {
                    return Some(localizer.text("repair-starts"));
                }
                args.set("number", (number + 1).min(count));
                args.set("count", count);
                Some(localizer.format("repair-tries", &args))
            }
            (true, None) => Some(localizer.text("repair-no-source")),
            (true, Some(_)) => self.found.is_empty().then(|| localizer.text("repair-none")),
        }
    }

    fn version<'a>(&self, repair: Option<&Repair>, localizer: &Localizer) -> Element<'a, Message> {
        let change = repair.map(|repair| repair.change);
        let name = match change {
            None => localizer.text("repair-before"),
            Some(0) => localizer.text("repair-normal"),
            Some(change) => {
                let mut args = FluentArgs::new();
                args.set("change", percent(localizer, change));
                localizer.format("repair-change", &args)
            }
        };
        let mut words = column![text(name).size(font_size::SMALL)];
        if let Some(repair) = repair {
            words = words.push(
                text(pages(repair, &self.page_names, localizer))
                    .size(font_size::SMALL)
                    .style(style::muted),
            );
        }
        let id = change.map_or_else(|| "before".to_owned(), |change| change.to_string());
        let version = button(words)
            .padding([gap::XXS, gap::S])
            .width(Fill)
            .style(style::list_item(self.shown == change))
            .on_press(Message::Show(change));
        container(version).id(format!("repair-{id}")).into()
    }
}

impl Drop for RepairSearch {
    fn drop(&mut self) {
        self.stop.cancel();
    }
}

fn percent(localizer: &Localizer, change: i32) -> String {
    let sign = if change < 0 { '\u{2212}' } else { '+' };
    let change = f64::from(change.abs()) / 100.0;
    numbers::percent(localizer, format!("{sign}{change}"))
}

fn pages(repair: &Repair, names: &PageNames, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("count", repair.pages.len());
    args.set(
        "page",
        names.name(repair.pages.first().copied().unwrap_or(0)),
    );
    localizer.format("repair-pages", &args)
}
