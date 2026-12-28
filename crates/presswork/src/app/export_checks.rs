use iced::Task;
use presswork_toolchain::Checker;

use super::{App, Message, export_profiles};
use crate::export_check::{self, CheckState, Job, Step};
use crate::publish_view;

impl App {
    /// Checks a finished export. If the checker is not on this computer, the
    /// profile only offers it, because the download is large.
    pub(super) fn check_export(&mut self, index: usize) -> Task<Message> {
        let Some(job) = self.check_job(index) else {
            return Task::none();
        };
        if job.checkers.is_installed(job.checker) {
            return self.start_check(index, job);
        }
        if let Some(bytes) = job.checkers.missing_bytes(job.checker) {
            let offer = CheckState::Offered(job.checker, bytes);
            self.publish.set_check(index, offer);
        }
        Task::none()
    }

    /// The person asks for the check, so it can download the checker.
    pub(super) fn check_or_download(&mut self, index: usize) -> Task<Message> {
        self.check_job(index)
            .map_or_else(Task::none, |job| self.start_check(index, job))
    }

    /// A checker that is ready also checks the other files that wait for it. A
    /// different checker then has a smaller download, because Java is there.
    pub(super) fn check_step(&mut self, index: usize, run: u64, step: Step) -> Task<Message> {
        let is_ready = matches!(step, Step::Started);
        self.publish.check_step(index, run, step);
        if !is_ready {
            return Task::none();
        }
        let waiting = self.publish.offered();
        Task::batch(waiting.into_iter().map(|index| self.check_export(index)))
    }

    fn start_check(&mut self, index: usize, job: Job) -> Task<Message> {
        let state = if job.checkers.is_installed(job.checker) {
            CheckState::Running(job.checker)
        } else {
            CheckState::Downloading(job.checker, 0)
        };
        let run = self.publish.set_check(index, state);
        let client = self.toolchains.client();
        Task::run(export_check::run(job, client), move |step| {
            Message::Publish(publish_view::Message::CheckStep { index, run, step })
        })
    }

    fn checker_of(&self, index: usize) -> Option<Checker> {
        let (profiles, _) = export_profiles(self.project.as_ref()?);
        Checker::of(profiles.get(index)?)
    }

    fn check_job(&self, index: usize) -> Option<Job> {
        let project = self.project.as_ref()?;
        let checker = self.checker_of(index)?;
        let (file, report) = self.publish.exported(index)?;
        let standards = export_profiles(project).0.into_iter().nth(index)?.standards;
        Some(Job {
            checkers: self.toolchains.checkers()?.clone(),
            checker,
            standards,
            root: project.root().to_path_buf(),
            file: file.to_path_buf(),
            report: report.to_path_buf(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::super::send;
    use super::*;

    const PDF: &str = "[project]\nname = \"Book\"\n\n[[export]]\nname = \"print\"\n\
        output = \"book.pdf\"\n";
    const ARCHIVE: &str = "standards = [\"a-2b\"]\n";

    fn opened(folder: &tempfile::TempDir, manifest: &str) -> App {
        let project = folder.path().join("book");
        std::fs::create_dir(&project).unwrap();
        std::fs::write(project.join("presswork.toml"), manifest).unwrap();
        std::fs::write(project.join("main.typ"), "One page.").unwrap();
        let toolchains = folder.path().join("toolchains");
        let store = presswork_log::LogStore::with_capacity(10);
        let mut app = App::with_toolchains(store, Some(toolchains));
        send(&mut app, Message::FolderPicked(Some(project)));
        app.compile_now();
        app
    }

    fn publish(app: &mut App, message: publish_view::Message) {
        send(app, Message::Publish(message));
    }

    #[test]
    fn an_export_for_an_archive_offers_its_checker() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &format!("{PDF}{ARCHIVE}"));

        app.export_now(0);

        assert_eq!(app.publish.offered(), [0]);
        assert!(!folder.path().join("checkers").exists());
    }

    #[test]
    fn a_file_without_a_reference_program_has_no_check() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, PDF);

        app.export_now(0);

        assert!(app.publish.exported(0).is_some());
        assert_eq!(app.publish.offered(), [] as [usize; 0]);
    }

    #[test]
    fn the_checker_downloads_only_after_a_click() {
        let folder = tempfile::tempdir().unwrap();
        let mut app = opened(&folder, &format!("{PDF}{ARCHIVE}"));
        app.export_now(0);
        assert!(!app.publish.is_downloading());

        publish(&mut app, publish_view::Message::Check(0));

        assert!(app.publish.is_downloading());
    }

    #[cfg(unix)]
    #[test]
    fn a_checker_that_is_ready_also_checks_the_other_files() {
        let folder = tempfile::tempdir().unwrap();
        let second = "\n[[export]]\nname = \"archive\"\noutput = \"archive.pdf\"\n";
        let mut app = opened(&folder, &format!("{PDF}{ARCHIVE}{second}{ARCHIVE}"));
        app.export_now(0);
        app.export_now(1);
        assert_eq!(app.publish.offered(), [0, 1]);
        let waiting = CheckState::Downloading(Checker::VeraPdf, 99);
        let run = app.publish.set_check(0, waiting);

        let root = folder.path().join("checkers");
        presswork_toolchain::install_fake_checkers(&root, "").unwrap();
        let step = Step::Started;
        publish(
            &mut app,
            publish_view::Message::CheckStep {
                index: 0,
                run,
                step,
            },
        );

        assert_eq!(app.publish.offered(), [] as [usize; 0]);
        assert!(!app.publish.is_downloading());
    }
}
