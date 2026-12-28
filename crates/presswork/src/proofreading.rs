use std::fs;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use futures::channel::oneshot;
use iced::Task;
use presswork_editor::{Mark, MarkKind};
use presswork_language::{Dictionaries, Dictionary, HouseStyle, RuleProblem, StyleError, WordList};
use presswork_project::write_whole;
use presswork_project::{HOUSE_STYLE, SourceChecks, WORD_LIST};
use presswork_text::Position;
use presswork_typst::{
    Analysis, Misspelling, SourceCheck, SourceProblem, SourceRange, Spelling, StyleProblem,
};

use crate::chrome::shortcut;
use crate::i18n::{FluentArgs, Localizer};
use crate::toolchain_panel::sentence;

const PERSONAL_WORDS: &str = "personal-words.txt";

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Loaded(Arc<Dictionaries>),
    Checked {
        revisions: Revisions,
        findings: Arc<Findings>,
    },
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Revisions {
    pub(crate) main: u64,
    pub(crate) files: Vec<(PathBuf, u64)>,
}

impl From<u64> for Revisions {
    fn from(main: u64) -> Self {
        Self {
            main,
            files: Vec::new(),
        }
    }
}

impl Revisions {
    pub(crate) fn of(&self, file: Option<&Path>) -> Option<u64> {
        match file {
            None => Some(self.main),
            Some(file) => self
                .files
                .iter()
                .find(|(path, _)| path == file)
                .map(|(_, revision)| *revision),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Findings {
    spelling: Spelling,
    style: Vec<StyleProblem>,
    house_style: Arc<JoinedStyle>,
    source: Vec<SourceProblem>,
}

#[derive(Debug, Default)]
struct JoinedStyle {
    rules: HouseStyle,
    of_project: usize,
}

impl JoinedStyle {
    fn new(project: &HouseStyle, organization: &HouseStyle) -> Self {
        Self {
            rules: HouseStyle::joined(project, organization),
            of_project: project.len(),
        }
    }

    fn is_shared(&self, rule: usize) -> bool {
        rule >= self.of_project
    }
}

enum Finding<'a> {
    Spelling(&'a Misspelling),
    Style(&'a StyleProblem),
    Source(&'a SourceProblem),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Correction {
    Replacement {
        range: Range<usize>,
        text: String,
    },
    Spelling {
        range: Range<usize>,
        word: String,
        language: String,
    },
    Source {
        range: Range<usize>,
        check: SourceCheck,
        text: Option<String>,
    },
}

#[derive(Debug, Default)]
pub(crate) struct Proofreader {
    dictionaries: Arc<Dictionaries>,
    words: WordList,
    words_text: String,
    style: Arc<JoinedStyle>,
    project_style: HouseStyle,
    style_text: String,
    source_checks: SourceChecks,
    organization_style: HouseStyle,
    organization_text: String,
    checked: Option<(Revisions, Arc<Findings>)>,
    running: bool,
    queued: Option<(Analysis, Revisions)>,
    personal_path: Option<PathBuf>,
    personal: WordList,
    personal_text: String,
}

impl Proofreader {
    pub(crate) fn set_personal_list(&mut self, path: Option<PathBuf>) {
        self.personal_path = path;
    }

    pub(crate) fn has_personal_list(&self) -> bool {
        self.personal_path.is_some()
    }

    pub(crate) fn read_personal(&mut self) {
        let Some(path) = &self.personal_path else {
            return;
        };
        let text = fs::read_to_string(path).unwrap_or_default();
        if text != self.personal_text {
            self.personal = WordList::parse(&text);
            self.personal_text = text;
        }
    }

    pub(crate) fn personal_list_file(&self) -> std::io::Result<PathBuf> {
        let path = self.personal_path.clone().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "no personal dictionary")
        })?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        fs::OpenOptions::new()
            .append(true)
            .create(true)
            .open(&path)?;
        Ok(path)
    }

    pub(crate) fn add_personal_word(&mut self, word: &str) -> std::io::Result<()> {
        let path = self.personal_path.clone().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "no personal dictionary")
        })?;
        if let Some(folder) = path.parent() {
            fs::create_dir_all(folder)?;
        }
        let text = append_word(&path, word)?;
        self.personal = WordList::parse(&text);
        self.personal_text = text;
        Ok(())
    }

    pub(crate) fn read_project(&mut self, root: &Path) -> Option<StyleError> {
        let words = fs::read_to_string(root.join(WORD_LIST)).unwrap_or_default();
        if words != self.words_text {
            self.words = WordList::parse(&words);
            self.words_text = words;
        }
        let style = fs::read_to_string(root.join(HOUSE_STYLE)).unwrap_or_default();
        if style == self.style_text {
            return None;
        }
        let parsed = HouseStyle::parse(&style);
        self.style_text = style;
        let (style, error) = match parsed {
            Ok(style) => (style, None),
            Err(error) => (HouseStyle::default(), Some(error)),
        };
        self.project_style = style;
        self.join_styles();
        error
    }

    pub(crate) fn set_organization_style(&mut self, text: &str) -> bool {
        if text == self.organization_text {
            return false;
        }
        text.clone_into(&mut self.organization_text);
        self.organization_style = HouseStyle::parse(text).unwrap_or_else(|error| {
            tracing::warn!(%error, "The house style of the organization is not valid");
            HouseStyle::default()
        });
        self.join_styles();
        true
    }

    fn join_styles(&mut self) {
        self.style = Arc::new(JoinedStyle::new(
            &self.project_style,
            &self.organization_style,
        ));
        self.checked = None;
    }

    pub(crate) fn add_word(&mut self, root: &Path, word: &str) -> std::io::Result<()> {
        let text = append_word(&root.join(WORD_LIST), word)?;
        self.words = WordList::parse(&text);
        self.words_text = text;
        Ok(())
    }

    pub(crate) fn close_project(&mut self) {
        self.words = WordList::default();
        self.words_text.clear();
        self.project_style = HouseStyle::default();
        self.style_text.clear();
        self.source_checks = SourceChecks::default();
        self.organization_style = HouseStyle::default();
        self.organization_text.clear();
        self.join_styles();
    }

    pub(crate) fn set_source_checks(&mut self, checks: &SourceChecks) {
        checks.clone_into(&mut self.source_checks);
    }

    pub(crate) fn check(&mut self, analysis: Analysis, revisions: Revisions) -> Task<Message> {
        if self.running {
            self.queued = Some((analysis, revisions));
            return Task::none();
        }
        self.running = true;
        let dictionaries = Arc::clone(&self.dictionaries);
        let style = Arc::clone(&self.style);
        let checks = self.source_checks.clone();
        Task::perform(
            background(move || findings(&analysis, &dictionaries, style, &checks)),
            move |findings| Message::Checked {
                revisions,
                findings: Arc::new(findings.unwrap_or_default()),
            },
        )
    }

    pub(crate) fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::Loaded(dictionaries) => {
                self.dictionaries = dictionaries;
                self.checked = None;
                Task::none()
            }
            Message::Checked {
                revisions,
                findings,
            } => {
                self.running = false;
                self.checked = Some((revisions, findings));
                match self.queued.take() {
                    Some((analysis, revisions)) => self.check(analysis, revisions),
                    None => Task::none(),
                }
            }
        }
    }

    pub(crate) fn marks(&self, file: Option<&Path>, revision: u64) -> Vec<Mark> {
        self.found(file, revision)
            .map(|(range, finding)| Mark {
                range: Position::new(range.start)..Position::new(range.end),
                kind: match finding {
                    Finding::Spelling(_) => MarkKind::Spelling,
                    Finding::Style(_) | Finding::Source(_) => MarkKind::Style,
                },
            })
            .collect()
    }

    pub(crate) fn tooltip(
        &self,
        localizer: &Localizer,
        file: Option<&Path>,
        revision: u64,
        offset: usize,
    ) -> Option<String> {
        let (_, findings) = self
            .checked
            .as_ref()
            .filter(|(checked, _)| checked.of(file) == Some(revision))?;
        let texts: Vec<String> = self
            .found(file, revision)
            .filter(|(range, _)| range.contains(&offset))
            .map(|(_, finding)| finding_text(localizer, findings, &finding))
            .collect();
        (!texts.is_empty()).then(|| texts.join("\n"))
    }

    pub(crate) fn correction_at(
        &self,
        file: Option<&Path>,
        revision: u64,
        offset: usize,
    ) -> Option<Correction> {
        self.found(file, revision)
            .filter(|(range, _)| range.start <= offset && offset <= range.end)
            .find_map(|(range, finding)| match finding {
                Finding::Spelling(misspelling) => Some(Correction::Spelling {
                    range,
                    word: misspelling.word.clone(),
                    language: misspelling.language.clone(),
                }),
                Finding::Style(problem) => Some(Correction::Replacement {
                    range,
                    text: problem.replacement.clone()?,
                }),
                Finding::Source(problem) => Some(Correction::Source {
                    range,
                    check: problem.check,
                    text: problem.correction.clone(),
                }),
            })
    }

    pub(crate) fn dictionaries(&self) -> Arc<Dictionaries> {
        Arc::clone(&self.dictionaries)
    }

    fn found(
        &self,
        file: Option<&Path>,
        revision: u64,
    ) -> impl Iterator<Item = (Range<usize>, Finding<'_>)> {
        let findings = self
            .checked
            .as_ref()
            .filter(|(checked, _)| checked.of(file) == Some(revision))
            .map(|(_, findings)| findings.as_ref());
        let misspellings = findings
            .into_iter()
            .flat_map(|findings| &findings.spelling.misspellings)
            .filter(|misspelling| !self.is_known(&misspelling.word))
            .filter_map(move |misspelling| {
                Some((
                    range_in(&misspelling.source, file)?,
                    Finding::Spelling(misspelling),
                ))
            });
        let style = findings
            .into_iter()
            .flat_map(|findings| &findings.style)
            .filter_map(move |problem| {
                Some((range_in(&problem.source, file)?, Finding::Style(problem)))
            });
        let source = findings
            .into_iter()
            .flat_map(|findings| &findings.source)
            .filter_map(move |problem| {
                Some((range_in(&problem.source, file)?, Finding::Source(problem)))
            });
        misspellings.chain(style).chain(source)
    }

    pub(crate) fn source_problems(&self) -> &[SourceProblem] {
        self.checked
            .as_ref()
            .map_or(&[], |(_, findings)| &findings.source)
    }

    pub(crate) fn sources(&self) -> impl Iterator<Item = &SourceRange> {
        let findings = self.checked.as_ref().map(|(_, findings)| findings.as_ref());
        let misspellings = findings
            .into_iter()
            .flat_map(|findings| &findings.spelling.misspellings)
            .filter(|misspelling| !self.is_known(&misspelling.word))
            .map(|misspelling| &misspelling.source);
        let style = findings
            .into_iter()
            .flat_map(|findings| &findings.style)
            .map(|problem| &problem.source);
        misspellings.chain(style)
    }

    fn is_known(&self, word: &str) -> bool {
        self.words.contains(word) || self.personal.contains(word)
    }

    #[cfg(test)]
    pub(crate) fn check_now(&mut self, analysis: &Analysis, revisions: impl Into<Revisions>) {
        let findings = findings(
            analysis,
            &self.dictionaries,
            Arc::clone(&self.style),
            &self.source_checks,
        );
        let _ = self.update(Message::Checked {
            revisions: revisions.into(),
            findings: Arc::new(findings),
        });
    }
}

pub(crate) fn personal_word_list() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|directories| directories.data_dir().join(PERSONAL_WORDS))
}

fn append_word(path: &Path, word: &str) -> std::io::Result<String> {
    let mut text = match fs::read_to_string(path) {
        Ok(text) => text,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error),
    };
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    if !text.is_empty() && !text.ends_with('\n') {
        text.push_str(newline);
    }
    text.push_str(word);
    text.push_str(newline);
    write_whole(path, &text)?;
    Ok(text)
}

pub(crate) async fn suggestions(
    dictionaries: Arc<Dictionaries>,
    word: String,
    language: String,
) -> Vec<String> {
    background(move || {
        let (language, region) = match language.split_once('-') {
            Some((language, region)) => (language, Some(region)),
            None => (language.as_str(), None),
        };
        dictionaries
            .find(language, region)
            .map_or_default(|dictionary| dictionary.suggest(&word))
    })
    .await
    .unwrap_or_default()
}

fn findings(
    analysis: &Analysis,
    dictionaries: &Dictionaries,
    house_style: Arc<JoinedStyle>,
    checks: &SourceChecks,
) -> Findings {
    let spelling = if dictionaries.is_empty() {
        Spelling::default()
    } else {
        analysis.spelling(dictionaries)
    };
    Findings {
        spelling,
        style: analysis.style(&house_style.rules),
        house_style,
        source: analysis.source_problems(checks),
    }
}

fn finding_text(localizer: &Localizer, findings: &Findings, finding: &Finding<'_>) -> String {
    let mut args = FluentArgs::new();
    args.set("shortcut", shortcut(localizer, '.'));
    match finding {
        Finding::Spelling(misspelling) => {
            args.set("word", misspelling.word.clone());
            args.set("language", misspelling.language.clone());
            format!(
                "{}\n{}",
                localizer.format("proofreading-spelling", &args),
                localizer.format("proofreading-suggestions", &args)
            )
        }
        Finding::Style(problem) => {
            args.set("text", problem.text.clone());
            let mut message = findings
                .house_style
                .rules
                .message(problem.rule)
                .map_or_else(
                    || localizer.format("proofreading-style", &args),
                    str::to_owned,
                );
            if findings.house_style.is_shared(problem.rule) {
                message.push('\n');
                message.push_str(&localizer.text("proofreading-shared-rule"));
            }
            match &problem.replacement {
                Some(replacement) => {
                    args.set("replacement", replacement.clone());
                    let hint = localizer.format("proofreading-replacement", &args);
                    format!("{message}\n{hint}")
                }
                None => message,
            }
        }
        Finding::Source(problem) => {
            format!(
                "{}\n{}",
                source_sentence(problem, localizer),
                localizer.format("proofreading-suggestions", &args)
            )
        }
    }
}

pub(crate) fn source_sentence(problem: &SourceProblem, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("name", problem.name.clone());
    localizer.format(&format!("source-{}", problem.check.name()), &args)
}

fn range_in(source: &SourceRange, file: Option<&Path>) -> Option<Range<usize>> {
    match (source, file) {
        (SourceRange::Main(range), None) => Some(range.clone()),
        (SourceRange::File(path, range), Some(file)) if path == file => Some(range.clone()),
        _ => None,
    }
}

pub(crate) fn style_error_text(localizer: &Localizer, error: &StyleError) -> String {
    let mut args = FluentArgs::new();
    args.set("file", HOUSE_STYLE);
    let id = style_error_id(error, &mut args);
    localizer.format(id, &args)
}

pub(crate) fn shared_style_error_text(localizer: &Localizer, error: &StyleError) -> String {
    let mut args = FluentArgs::new();
    let id = style_error_id(error, &mut args);
    localizer.format(&format!("house-{id}"), &args)
}

fn style_error_id(error: &StyleError, args: &mut FluentArgs<'_>) -> &'static str {
    match error {
        StyleError::File(problem) => {
            args.set("problem", sentence(problem));
            "style-error-file"
        }
        StyleError::Rule { rule, problem } => {
            args.set("rule", *rule);
            match problem {
                RuleProblem::Missing => "style-error-missing",
                RuleProblem::Both => "style-error-both",
                RuleProblem::Empty => "style-error-empty",
                RuleProblem::Pattern(problem) => {
                    args.set("problem", problem.clone());
                    "style-error-pattern"
                }
            }
        }
    }
}

pub(crate) fn load(root: Option<&Path>) -> Dictionaries {
    let mut dictionaries = Dictionaries::default();
    let (Some(root), Ok(catalog)) = (root, presswork_toolchain::catalog()) else {
        return dictionaries;
    };
    let installed = presswork_toolchain::Dictionaries::new(root, &catalog);
    for source in &catalog.sources {
        let Some((aff, dic)) = installed.read(&source.tag) else {
            continue;
        };
        match Dictionary::new(&aff, &dic) {
            Ok(dictionary) => dictionaries.insert(&source.tag, dictionary),
            Err(error) => {
                tracing::warn!(%error, tag = %source.tag, "The dictionary did not load");
            }
        }
    }
    dictionaries
}

pub(crate) fn load_task(root: Option<std::path::PathBuf>) -> Task<Message> {
    Task::perform(background(move || load(root.as_deref())), |dictionaries| {
        Message::Loaded(Arc::new(dictionaries.unwrap_or_default()))
    })
}

async fn background<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    let (sender, receiver) = oneshot::channel();
    let spawned = std::thread::Builder::new()
        .name("proofreading".to_owned())
        .spawn(move || {
            let _ = sender.send(work());
        });
    if let Err(error) = spawned {
        tracing::error!(%error, "The proofreading thread did not start");
    }
    receiver.await.ok()
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use presswork_typst::{Datetime, Fonts, World, analyze};

    use super::*;

    const TEXT: &str = "The cat sat on the mta.";

    fn english() -> Arc<Dictionaries> {
        let mut dictionaries = Dictionaries::default();
        dictionaries.insert(
            "en-US",
            Dictionary::new(b"SET UTF-8\n", b"5\nthe\ncat\nsat\non\nmat\n").unwrap(),
        );
        Arc::new(dictionaries)
    }

    fn analysis(text: &str) -> Analysis {
        let world = Mutex::new(World::new(
            Arc::new(Fonts::embedded()),
            Datetime::from_ymd(2026, 11, 20),
        ));
        analyze(&world, text).analysis.unwrap()
    }

    fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
        let folder = tempfile::tempdir().unwrap();
        for (path, text) in files {
            fs::write(folder.path().join(path), text).unwrap();
        }
        folder
    }

    fn proofreader(folder: &tempfile::TempDir, dictionaries: Arc<Dictionaries>) -> Proofreader {
        let mut proofreader = Proofreader::default();
        let _ = proofreader.update(Message::Loaded(dictionaries));
        assert_eq!(proofreader.read_project(folder.path()), None);
        proofreader
    }

    fn mark(range: Range<usize>, kind: MarkKind) -> Mark {
        Mark {
            range: Position::new(range.start)..Position::new(range.end),
            kind,
        }
    }

    #[test]
    fn a_misspelled_word_of_the_checked_text_has_a_mark_and_a_tooltip() {
        let folder = project(&[]);
        let mut proofreader = proofreader(&folder, english());
        let localizer = Localizer::english();

        proofreader.check_now(&analysis(TEXT), 7);

        assert_eq!(
            proofreader.marks(None, 7),
            [mark(19..22, MarkKind::Spelling)]
        );
        assert_eq!(proofreader.marks(None, 8), []);
        assert_eq!(
            proofreader.tooltip(&localizer, None, 7, 21),
            Some(format!(
                "The word “mta” is not in the dictionary for en.\n\
                 Push {} to show the corrections.",
                shortcut(&localizer, '.')
            ))
        );
        assert_eq!(proofreader.tooltip(&localizer, None, 7, 22), None);
        assert_eq!(proofreader.tooltip(&localizer, None, 8, 21), None);
    }

    #[test]
    fn a_misspelled_word_of_another_file_has_a_mark_only_in_that_file() {
        let main = "#include \"part.typ\"";
        let folder = project(&[("main.typ", main), ("part.typ", TEXT)]);
        let mut proofreader = proofreader(&folder, english());
        let world = Mutex::new(World::open(
            Arc::new(Fonts::embedded()),
            None,
            folder.path().to_path_buf(),
            Path::new("main.typ"),
        ));
        let analysis = analyze(&world, main).analysis.unwrap();
        let part = Path::new("part.typ");

        proofreader.check_now(
            &analysis,
            Revisions {
                main: 7,
                files: vec![(part.to_path_buf(), 3)],
            },
        );

        assert_eq!(
            proofreader.marks(Some(part), 3),
            [mark(19..22, MarkKind::Spelling)]
        );
        assert_eq!(proofreader.marks(Some(part), 4), []);
        assert_eq!(proofreader.marks(None, 7), []);
        assert!(
            proofreader
                .tooltip(&Localizer::english(), Some(part), 3, 20)
                .is_some()
        );
        assert!(proofreader.correction_at(Some(part), 3, 20).is_some());
    }

    #[test]
    fn the_correction_at_the_cursor_is_a_replacement_or_a_misspelled_word() {
        let styled = project(&[(HOUSE_STYLE, STYLE)]);
        let mut style = proofreader(&styled, Arc::default());
        style.check_now(&analysis(TEXT), 7);
        let plain = project(&[]);
        let mut spelling = proofreader(&plain, english());
        spelling.check_now(&analysis(TEXT), 7);

        let replacement = Some(Correction::Replacement {
            range: 19..22,
            text: "mat".to_owned(),
        });
        assert_eq!(style.correction_at(None, 7, 20), replacement);
        assert_eq!(style.correction_at(None, 7, 22), replacement);
        assert_eq!(style.correction_at(None, 7, 5), None);
        assert_eq!(style.correction_at(None, 8, 20), None);
        assert_eq!(
            spelling.correction_at(None, 7, 19),
            Some(Correction::Spelling {
                range: 19..22,
                word: "mta".to_owned(),
                language: "en".to_owned(),
            })
        );
    }

    #[test]
    fn suggestions_come_from_the_dictionary_of_the_language() {
        let found = |language: &str| {
            futures::executor::block_on(suggestions(
                english(),
                "mta".to_owned(),
                language.to_owned(),
            ))
        };

        assert!(found("en").contains(&"mat".to_owned()), "{:?}", found("en"));
        assert!(found("en-US").contains(&"mat".to_owned()));
        assert_eq!(found("de"), Vec::<String>::new());
    }

    #[test]
    fn a_word_of_the_personal_list_has_no_mark() {
        let folder = project(&[("personal-words.txt", "# Mine\nmta\n")]);
        let mut proofreader = proofreader(&folder, english());
        proofreader.set_personal_list(Some(folder.path().join("personal-words.txt")));

        proofreader.read_personal();
        proofreader.check_now(&analysis(TEXT), 7);

        assert_eq!(proofreader.marks(None, 7), []);
    }

    #[test]
    fn an_added_personal_word_goes_into_the_personal_file_and_loses_its_mark() {
        let folder = project(&[]);
        let path = folder.path().join("data").join("personal-words.txt");
        let mut proofreader = proofreader(&folder, english());
        proofreader.set_personal_list(Some(path.clone()));
        proofreader.check_now(&analysis(TEXT), 7);

        proofreader.add_personal_word("mta").unwrap();

        assert_eq!(fs::read_to_string(&path).unwrap(), "mta\n");
        assert_eq!(proofreader.marks(None, 7), []);
        assert!(!folder.path().join(WORD_LIST).exists());
    }

    #[test]
    fn without_a_personal_list_no_word_can_go_into_it() {
        let mut proofreader = Proofreader::default();

        assert!(proofreader.add_personal_word("mta").is_err());
        assert!(!proofreader.has_personal_list());
        assert!(proofreader.personal_list_file().is_err());
    }

    #[test]
    fn the_personal_list_file_is_made_only_when_it_is_missing() {
        let folder = project(&[]);
        let path = folder.path().join("data").join("personal-words.txt");
        let mut proofreader = Proofreader::default();
        proofreader.set_personal_list(Some(path.clone()));

        assert_eq!(proofreader.personal_list_file().unwrap(), path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "");
        fs::write(&path, "mta\n").unwrap();
        assert_eq!(proofreader.personal_list_file().unwrap(), path);
        assert_eq!(fs::read_to_string(&path).unwrap(), "mta\n");
    }

    #[test]
    fn an_added_word_goes_into_the_list_file_and_loses_its_mark() {
        let folder = project(&[]);
        let mut proofreader = proofreader(&folder, english());
        proofreader.check_now(&analysis(TEXT), 7);

        proofreader.add_word(folder.path(), "mta").unwrap();

        assert_eq!(
            fs::read_to_string(folder.path().join(WORD_LIST)).unwrap(),
            "mta\n"
        );
        assert_eq!(proofreader.marks(None, 7), []);
        assert_eq!(proofreader.read_project(folder.path()), None);
    }

    #[test]
    fn an_added_word_keeps_the_lines_of_the_list_file() {
        let folder = project(&[(WORD_LIST, "# Names\r\nTypst")]);
        let mut proofreader = proofreader(&folder, english());

        proofreader.add_word(folder.path(), "mta").unwrap();

        assert_eq!(
            fs::read_to_string(folder.path().join(WORD_LIST)).unwrap(),
            "# Names\r\nTypst\r\nmta\r\n"
        );
    }

    #[test]
    fn a_word_of_the_project_list_has_no_mark() {
        let folder = project(&[(WORD_LIST, "mta\n")]);
        let mut proofreader = proofreader(&folder, english());

        proofreader.check_now(&analysis(TEXT), 7);

        assert_eq!(proofreader.marks(None, 7), []);
    }

    const STYLE: &str = "[[rule]]\ntext = \"cat\"\nmessage = \"Name the animal.\"\n\n\
        [[rule]]\ntext = \"mta\"\nreplacement = \"mat\"\n";

    #[test]
    fn house_style_problems_have_marks_and_tooltips_also_without_dictionaries() {
        let folder = project(&[(HOUSE_STYLE, STYLE)]);
        let mut proofreader = proofreader(&folder, Arc::default());
        let localizer = Localizer::english();

        proofreader.check_now(&analysis(TEXT), 7);

        assert_eq!(
            proofreader.marks(None, 7),
            [mark(4..7, MarkKind::Style), mark(19..22, MarkKind::Style)]
        );
        assert_eq!(
            proofreader.tooltip(&localizer, None, 7, 4).as_deref(),
            Some("Name the animal.")
        );
        assert_eq!(
            proofreader.tooltip(&localizer, None, 7, 19),
            Some(format!(
                "The house style does not permit “mta”.\n\
                 Push {} to change the text to “mat”.",
                shortcut(&localizer, '.')
            ))
        );
    }

    #[test]
    fn the_rules_of_the_organization_work_together_with_the_rules_of_the_project() {
        let folder = project(&[(HOUSE_STYLE, STYLE)]);
        let mut proofreader = proofreader(&folder, Arc::default());
        let localizer = Localizer::english();

        assert!(proofreader.set_organization_style(
            "[[rule]]\ntext = \"sat\"\nmessage = \"Use a verb of rest.\"\n\n\
             [[rule]]\ntext = \"mta\"\nreplacement = \"rug\"\n"
        ));
        proofreader.check_now(&analysis(TEXT), 7);

        assert_eq!(
            proofreader.marks(None, 7),
            [
                mark(4..7, MarkKind::Style),
                mark(8..11, MarkKind::Style),
                mark(19..22, MarkKind::Style),
                mark(19..22, MarkKind::Style),
            ]
        );
        assert_eq!(
            proofreader.tooltip(&localizer, None, 7, 4).as_deref(),
            Some("Name the animal.")
        );
        assert_eq!(
            proofreader.tooltip(&localizer, None, 7, 8).as_deref(),
            Some("Use a verb of rest.\nThis is a rule of the organization.")
        );
        assert_eq!(
            proofreader.correction_at(None, 7, 20),
            Some(Correction::Replacement {
                range: 19..22,
                text: "mat".to_owned(),
            })
        );
    }

    #[test]
    fn the_rules_of_the_organization_go_away_with_the_project() {
        let folder = project(&[]);
        let mut proofreader = proofreader(&folder, Arc::default());
        let rule = "[[rule]]\ntext = \"cat\"\n";

        assert!(proofreader.set_organization_style(rule));
        assert!(!proofreader.set_organization_style(rule));
        proofreader.check_now(&analysis(TEXT), 7);
        assert_eq!(proofreader.marks(None, 7).len(), 1);

        proofreader.close_project();
        proofreader.check_now(&analysis(TEXT), 8);
        assert_eq!(proofreader.marks(None, 8), []);
        assert!(proofreader.set_organization_style(rule));
        assert!(proofreader.set_organization_style("[[rule]\n"));
        proofreader.check_now(&analysis(TEXT), 9);
        assert_eq!(proofreader.marks(None, 9), []);
    }

    #[test]
    fn the_house_style_file_is_read_again_when_it_changes() {
        let folder = project(&[(HOUSE_STYLE, "[[rule]]\ntext = \"cat\"\n")]);
        let mut proofreader = proofreader(&folder, Arc::default());
        let file = folder.path().join(HOUSE_STYLE);

        fs::write(&file, "[[rule]]\ntext = \"sat\"\n").unwrap();
        assert_eq!(proofreader.read_project(folder.path()), None);
        proofreader.check_now(&analysis(TEXT), 7);
        assert_eq!(proofreader.marks(None, 7), [mark(8..11, MarkKind::Style)]);

        fs::write(&file, "[[rule]]\nmessage = \"No.\"\n").unwrap();
        assert_eq!(
            proofreader.read_project(folder.path()),
            Some(StyleError::Rule {
                rule: 1,
                problem: RuleProblem::Missing
            })
        );
        assert_eq!(proofreader.read_project(folder.path()), None);
        assert_eq!(proofreader.marks(None, 7), []);
    }

    #[test]
    fn each_style_error_has_english_text() {
        let localizer = Localizer::english();
        let rule = |problem| StyleError::Rule { rule: 2, problem };
        let errors = [
            StyleError::File("expected `]]`".to_owned()),
            rule(RuleProblem::Missing),
            rule(RuleProblem::Both),
            rule(RuleProblem::Empty),
            rule(RuleProblem::Pattern("unclosed group".to_owned())),
        ];

        for error in &errors {
            let text = style_error_text(&localizer, error);
            assert!(text.contains("presswork-style.toml"), "{text}");
        }
        assert_eq!(
            style_error_text(&localizer, &errors[4]),
            "The pattern of rule 2 in presswork-style.toml is not valid: unclosed group."
        );
    }

    #[test]
    fn installed_dictionaries_load_in_the_order_of_the_catalog() {
        let root = tempfile::tempdir().unwrap();
        for (tag, word) in [("en-GB", "colour"), ("en-US", "color")] {
            let folder = root.path().join(tag);
            std::fs::create_dir_all(&folder).unwrap();
            std::fs::write(folder.join("dictionary.aff"), "SET UTF-8\n").unwrap();
            std::fs::write(folder.join("dictionary.dic"), format!("1\n{word}\n")).unwrap();
        }

        let dictionaries = load(Some(root.path()));

        assert!(dictionaries.find("en", None).unwrap().check("color"));
        assert!(dictionaries.find("en", Some("GB")).unwrap().check("colour"));
    }
}
