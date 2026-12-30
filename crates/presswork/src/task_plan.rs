//! The tasks of a template as a text that a person can read and change.
//!
//! ```text
//! 90: Copyedit
//! > Use the house style.
//! - Names and dates
//! - Captions
//! 0: Send to the printer
//! ```

use jiff::civil::Date;
use jiff::{ToSpan as _, Unit};
use presswork_api::{NewTask, Task, TemplateStep};

use crate::i18n::{FluentArgs, Localizer};

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 9] = [
    "plan-book",
    "plan-book-tasks",
    "plan-issue",
    "plan-issue-tasks",
    "plan-report",
    "plan-report-tasks",
    "plan-problem-days",
    "plan-problem-title",
    "plan-problem-first",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fault {
    /// A checklist item or a description comes before the first task.
    First,
    /// A task has a number of days and no title.
    Title,
    /// The number of days is too large.
    Days,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct PlanError {
    /// The number of the line, from 1.
    pub(crate) line: usize,
    pub(crate) fault: Fault,
}

impl PlanError {
    pub(crate) fn text(self, localizer: &Localizer) -> String {
        let id = match self.fault {
            Fault::First => "plan-problem-first",
            Fault::Title => "plan-problem-title",
            Fault::Days => "plan-problem-days",
        };
        let mut args = FluentArgs::new();
        args.set("line", self.line);
        localizer.format(id, &args)
    }
}

/// The templates that come with Presswork.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ready {
    Book,
    Issue,
    Report,
}

impl Ready {
    pub(crate) const ALL: [Self; 3] = [Self::Book, Self::Issue, Self::Report];

    fn text_ids(self) -> (&'static str, &'static str) {
        match self {
            Self::Book => ("plan-book", "plan-book-tasks"),
            Self::Issue => ("plan-issue", "plan-issue-tasks"),
            Self::Report => ("plan-report", "plan-report-tasks"),
        }
    }

    pub(crate) fn name(self, localizer: &Localizer) -> String {
        localizer.text(self.text_ids().0)
    }

    pub(crate) fn steps(self, localizer: &Localizer) -> Vec<TemplateStep> {
        read(&localizer.text(self.text_ids().1)).unwrap_or_default()
    }
}

pub(crate) fn read(text: &str) -> Result<Vec<TemplateStep>, PlanError> {
    let mut steps: Vec<TemplateStep> = Vec::new();
    for (index, line) in text.lines().enumerate() {
        let line = line.trim();
        let failed = |fault| PlanError {
            line: index + 1,
            fault,
        };
        if line.is_empty() {
            continue;
        }
        if let Some(item) = line.strip_prefix('-') {
            let step = steps.last_mut().ok_or(failed(Fault::First))?;
            let item = item.trim();
            if !item.is_empty() {
                step.checklist.push(item.to_owned());
            }
        } else if let Some(words) = line.strip_prefix('>') {
            let step = steps.last_mut().ok_or(failed(Fault::First))?;
            if !step.description.is_empty() {
                step.description.push('\n');
            }
            step.description
                .push_str(words.strip_prefix(' ').unwrap_or(words));
        } else {
            steps.push(read_task(line).map_err(failed)?);
        }
    }
    Ok(steps)
}

fn read_task(line: &str) -> Result<TemplateStep, Fault> {
    let (days_before, title) = match line.split_once(':') {
        Some(("", title)) => (None, title.trim()),
        Some((days, title)) if days.bytes().all(|byte| byte.is_ascii_digit()) => {
            (Some(days.parse().map_err(|_| Fault::Days)?), title.trim())
        }
        _ => (None, line),
    };
    if title.is_empty() {
        return Err(Fault::Title);
    }
    Ok(TemplateStep {
        title: title.to_owned(),
        days_before,
        ..TemplateStep::default()
    })
}

pub(crate) fn write(steps: &[TemplateStep]) -> String {
    let mut text = String::new();
    let mut add = |start: &str, words: &str| {
        text.push_str(start);
        text.push_str(words);
        text.push('\n');
    };
    for step in steps {
        let title = one_line(&step.title);
        match step.days_before {
            Some(days) => add(&format!("{days}: "), &title),
            None if reads_as_other(&title) => add(": ", &title),
            None => add("", &title),
        }
        if !step.description.is_empty() {
            for line in step.description.split('\n') {
                add("> ", line);
            }
        }
        for item in &step.checklist {
            add("- ", &one_line(item));
        }
    }
    text
}

fn one_line(words: &str) -> String {
    words.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// If a title without days is alone on its line, it can look like a different part.
fn reads_as_other(title: &str) -> bool {
    title.starts_with(['-', '>', ':'])
        || title
            .split_once(':')
            .is_some_and(|(days, _)| days.bytes().all(|byte| byte.is_ascii_digit()))
}

pub(crate) fn due_date(step: &TemplateStep, publication: Option<Date>) -> Option<Date> {
    let days = i64::from(step.days_before?);
    publication?.checked_sub(days.days()).ok()
}

pub(crate) fn new_tasks(steps: &[TemplateStep], publication: Option<Date>) -> Vec<NewTask> {
    steps
        .iter()
        .map(|step| NewTask {
            title: step.title.clone(),
            description: step.description.clone(),
            assignee_id: None,
            due_date: due_date(step, publication),
            checklist: step.checklist.clone(),
        })
        .collect()
}

/// The tasks of a project as the steps of a template. The last due date is the day of the
/// publication.
pub(crate) fn steps_of(tasks: &[Task]) -> Vec<TemplateStep> {
    let last = tasks.iter().filter_map(|task| task.due_date).max();
    let mut tasks: Vec<&Task> = tasks.iter().collect();
    tasks.sort_by_key(|task| (task.due_date.is_none(), task.due_date));
    tasks
        .into_iter()
        .map(|task| TemplateStep {
            title: task.title.clone(),
            description: task.description.clone(),
            days_before: days_between(task.due_date, last),
            checklist: task
                .checklist
                .iter()
                .flatten()
                .map(|item| item.text.clone())
                .collect(),
        })
        .collect()
}

fn days_between(date: Option<Date>, last: Option<Date>) -> Option<u16> {
    let span = date?.until((Unit::Day, last?)).ok()?;
    u16::try_from(span.get_days()).ok()
}

#[cfg(test)]
mod tests {
    use jiff::Timestamp;
    use jiff::civil::date;
    use presswork_api::{ChecklistItem, TaskState};
    use presswork_i18n::Language;
    use uuid::Uuid;

    use super::*;

    fn step(title: &str, days_before: Option<u16>) -> TemplateStep {
        TemplateStep {
            title: title.to_owned(),
            days_before,
            ..TemplateStep::default()
        }
    }

    fn task(title: &str, due_date: Option<Date>) -> Task {
        Task {
            id: Uuid::nil(),
            project_id: Uuid::nil(),
            title: title.to_owned(),
            description: String::new(),
            state: TaskState::Done,
            assignee_id: None,
            due_date,
            created_by: None,
            created_at: Timestamp::UNIX_EPOCH,
            updated_at: Timestamp::UNIX_EPOCH,
            number: 1,
            comment_count: 0,
            checklist: None,
        }
    }

    #[test]
    fn a_text_gives_the_tasks_with_their_days_descriptions_and_checklists() {
        let steps = read(
            "90: Copyedit\n> Use the house style.\n>\n> Keep the quotations.\n\n  - Names and dates\n-Captions\n\
             Order the paper\n0: Send to the printer\n",
        )
        .unwrap();

        assert_eq!(
            steps,
            [
                TemplateStep {
                    description: "Use the house style.\n\nKeep the quotations.".to_owned(),
                    checklist: vec!["Names and dates".to_owned(), "Captions".to_owned()],
                    ..step("Copyedit", Some(90))
                },
                step("Order the paper", None),
                step("Send to the printer", Some(0)),
            ]
        );
    }

    #[test]
    fn a_colon_after_words_is_a_part_of_the_title() {
        assert_eq!(
            read("Proof: the cover").unwrap(),
            [step("Proof: the cover", None)]
        );
    }

    #[test]
    fn an_error_tells_the_line_and_the_fault() {
        for (text, line, fault) in [
            ("- Names\nCopyedit", 1, Fault::First),
            ("\n> Use the house style.", 2, Fault::First),
            ("Copyedit\n90:", 2, Fault::Title),
            ("90000: Copyedit", 1, Fault::Days),
        ] {
            assert_eq!(read(text), Err(PlanError { line, fault }), "{text}");
        }
    }

    #[test]
    fn a_written_template_reads_as_the_same_template() {
        let steps = [
            TemplateStep {
                description: "First line\n\n- not an item\n> not a quotation".to_owned(),
                checklist: vec!["- 1".to_owned(), "90: names".to_owned()],
                ..step("Copyedit", Some(90))
            },
            step("12: a title with a number", None),
            step("- a title with a hyphen", None),
            step("> a title with an arrow", None),
            step(": a title with a colon", None),
            step("12: a title with a number", Some(3)),
        ];

        assert_eq!(read(&write(&steps)).unwrap(), steps);
    }

    #[test]
    fn the_due_dates_count_back_from_the_publication() {
        let steps = [
            step("Copyedit", Some(90)),
            step("Order the paper", None),
            step("Send to the printer", Some(0)),
        ];

        let due = |publication| {
            new_tasks(&steps, publication)
                .into_iter()
                .map(|task| task.due_date)
                .collect::<Vec<_>>()
        };

        assert_eq!(
            due(Some(date(2027, 3, 31))),
            [Some(date(2026, 12, 31)), None, Some(date(2027, 3, 31))]
        );
        assert_eq!(due(None), [None; 3]);
    }

    #[test]
    fn the_tasks_of_a_project_become_a_template_by_due_date() {
        let mut proof = task("Proof", Some(date(2027, 3, 1)));
        proof.checklist = Some(vec![ChecklistItem {
            id: Uuid::nil(),
            text: "Page numbers".to_owned(),
            done_by: None,
            done_at: Some(Timestamp::UNIX_EPOCH),
        }]);
        let tasks = [
            task("Order the paper", None),
            task("Send to the printer", Some(date(2027, 3, 31))),
            proof,
        ];

        let steps = steps_of(&tasks);

        assert_eq!(
            steps,
            [
                TemplateStep {
                    checklist: vec!["Page numbers".to_owned()],
                    ..step("Proof", Some(30))
                },
                step("Send to the printer", Some(0)),
                step("Order the paper", None),
            ]
        );
    }

    #[test]
    fn each_template_of_presswork_reads_without_an_error_in_each_language() {
        for language in Language::ALL {
            let localizer = Localizer::new(language);
            let mut shapes = Vec::new();
            for ready in Ready::ALL {
                let (name, text) = ready.text_ids();
                assert_ne!(localizer.text(name), name);

                let steps = read(&localizer.text(text)).unwrap();

                assert!(steps.len() >= 4, "{ready:?}");
                assert_eq!(steps.last().unwrap().days_before, Some(0), "{ready:?}");
                assert!(
                    steps.is_sorted_by_key(|step| std::cmp::Reverse(step.days_before)),
                    "{ready:?}"
                );
                shapes.push(
                    steps
                        .iter()
                        .map(|step| (step.days_before, step.checklist.len()))
                        .collect::<Vec<_>>(),
                );
            }
            let english = Localizer::english();
            for (ready, shape) in Ready::ALL.into_iter().zip(shapes) {
                let same: Vec<_> = ready
                    .steps(&english)
                    .iter()
                    .map(|step| (step.days_before, step.checklist.len()))
                    .collect();
                assert_eq!(shape, same, "{ready:?}");
            }
        }
    }

    #[test]
    fn each_text_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }
}
