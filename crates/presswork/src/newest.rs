use iced::Task;
use iced::task::Handle;

/// Lets only the newest question to the server come to its end.
///
/// A new question stops the one before it. The owner of the answer has this value. So a question
/// also stops when its owner goes, for example when a person opens a different project.
#[derive(Debug, Default)]
pub(crate) struct Newest(Option<Handle>);

impl Newest {
    pub(crate) fn only<T: 'static>(&mut self, question: Task<T>) -> Task<T> {
        let (question, handle) = question.abortable();
        self.0 = Some(handle.abort_on_drop());
        question
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::run_task;

    #[test]
    fn only_the_newest_question_gets_an_answer() {
        let mut newest = Newest::default();
        let first = newest.only(Task::done("first"));
        let second = newest.only(Task::done("second"));

        assert_eq!(run_task(first), <[&str; 0]>::default());
        assert_eq!(run_task(second), ["second"]);
    }

    #[test]
    fn a_question_stops_with_its_owner() {
        let mut newest = Newest::default();
        let question = newest.only(Task::done("late"));
        drop(newest);

        assert_eq!(run_task(question), <[&str; 0]>::default());
    }
}
