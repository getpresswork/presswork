use std::path::PathBuf;
use std::sync::Arc;

use futures::channel::oneshot;
use presswork_typst::{Analysis, Completions, Definition, Signature, Tooltip};

pub(crate) fn definition(
    analysis: Analysis,
    file: Option<PathBuf>,
    text: Arc<str>,
    offset: usize,
) -> impl Future<Output = Option<Definition>> + Send + 'static {
    run(move || analysis.definition(file.as_deref(), &text, offset))
}

pub(crate) fn tooltip(
    analysis: Analysis,
    file: Option<PathBuf>,
    text: Arc<str>,
    offset: usize,
) -> impl Future<Output = Option<Tooltip>> + Send + 'static {
    run(move || analysis.tooltip(file.as_deref(), &text, offset))
}

pub(crate) fn completions(
    analysis: Analysis,
    file: Option<PathBuf>,
    text: Arc<str>,
    offset: usize,
    explicit: bool,
) -> impl Future<Output = Option<Completions>> + Send + 'static {
    run(move || analysis.completions(file.as_deref(), &text, offset, explicit))
}

pub(crate) fn signature(
    analysis: Analysis,
    file: Option<PathBuf>,
    text: Arc<str>,
    offset: usize,
) -> impl Future<Output = Option<Signature>> + Send + 'static {
    run(move || analysis.signature(file.as_deref(), &text, offset))
}

pub(crate) fn run<T: Send + 'static>(
    job: impl FnOnce() -> Option<T> + Send + 'static,
) -> impl Future<Output = Option<T>> + Send + 'static {
    run_on(presswork_typst::thread("editor-help"), job)
}

/// The thread starts at the first poll, so a job that nobody waits for does not run.
pub(crate) async fn run_on<T: Send + 'static>(
    thread: std::thread::Builder,
    job: impl FnOnce() -> Option<T> + Send + 'static,
) -> Option<T> {
    let (sender, receiver) = oneshot::channel();
    let spawned = thread.spawn(move || {
        let _ = sender.send(job());
    });
    if let Err(error) = spawned {
        tracing::error!(%error, "The editor help thread did not start");
    }
    receiver.await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::Compiler;

    fn analysis(text: &str) -> Analysis {
        Compiler::new().run_now(text).unwrap().analysis.unwrap()
    }

    #[test]
    fn a_job_that_nobody_waits_for_does_not_run() {
        let (sender, receiver) = std::sync::mpsc::channel();

        drop(run(move || sender.send(()).ok()));

        assert!(receiver.recv().is_err());
    }

    #[test]
    fn the_tooltip_job_gives_the_tooltip_of_the_text() {
        let text = "#let gap = 10pt";

        let tooltip = futures::executor::block_on(tooltip(
            analysis(text),
            None,
            text.into(),
            text.find("10pt").unwrap() + 1,
        ));

        assert!(
            matches!(&tooltip, Some(Tooltip::Code(code)) if code.starts_with("10pt")),
            "{tooltip:?}"
        );
    }

    #[test]
    fn the_definition_job_gives_the_definition_of_a_name() {
        let text = "#let gap = 1pt\n#gap";

        let definition = futures::executor::block_on(definition(
            analysis(text),
            None,
            text.into(),
            text.rfind("gap").unwrap() + 1,
        ));

        assert_eq!(definition, Some(Definition::Main(5..8)));
    }

    #[test]
    fn the_completion_job_gives_the_completions_at_the_cursor() {
        let text = "#te";

        let completions = futures::executor::block_on(completions(
            analysis(text),
            None,
            text.into(),
            text.len(),
            false,
        ));

        assert!(
            completions.is_some_and(|completions| completions
                .items
                .iter()
                .any(|item| item.label == "text")),
            "no completion for text"
        );
    }
}
