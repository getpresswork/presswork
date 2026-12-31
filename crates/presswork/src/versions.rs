use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill, Padding};
use jiff::tz::TimeZone;
use jiff::{SignedDuration, Timestamp};
use presswork_editor::Editor;
use presswork_i18n::dates;
use presswork_project::write_whole;
use presswork_text::ComparedLine;
use presswork_ui::color::Colors;
use presswork_ui::style;
use presswork_ui::widget::{scrollable, small_button, text};
use presswork_ui::{font, font_size, space as gap};

use crate::history_view::{changed_lines, compared_with_editor, has_changes, text_now};
use crate::i18n::{FluentArgs, Localizer};
use crate::server_project;
use crate::tool_header;

const LOCAL_DATA: &str = ".presswork";
const FOLDER: &str = ".presswork/history";
const EXTENSION: &str = "txt";
const SPACE: SignedDuration = SignedDuration::from_mins(5);
const EACH_VERSION: SignedDuration = SignedDuration::from_hours(7 * 24);
const EACH_DAY: SignedDuration = SignedDuration::from_hours(365 * 24);
const LARGE_REMOVAL: usize = 200;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 8] = [
    "versions-of",
    "versions-more-words",
    "versions-fewer-words",
    "versions-empty",
    "versions-changes",
    "versions-no-changes",
    "versions-unreadable",
    "history-restore",
];

struct Old<'a> {
    text: &'a str,
    time: Timestamp,
    always: bool,
}

pub(crate) fn keep(root: &Path, file: &Path, text: &str) -> io::Result<()> {
    keep_disk(root, file, text, false)
}

pub(crate) fn keep_outside(root: &Path, file: &Path) -> io::Result<()> {
    keep_disk(root, file, "", true)
}

fn keep_disk(root: &Path, file: &Path, text: &str, always: bool) -> io::Result<()> {
    if root.join(server_project::INDEX).is_file() {
        return Ok(());
    }
    let path = root.join(file);
    let old = match fs::read_to_string(&path) {
        Ok(old) => old,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::InvalidData
            ) =>
        {
            return Ok(());
        }
        Err(error) => return Err(error),
    };
    let now = Timestamp::now();
    let time = Timestamp::try_from(fs::metadata(&path)?.modified()?).unwrap_or(now);
    let old = Old {
        text: &old,
        time,
        always,
    };
    keep_old(root, file, &old, text, now)
}

fn keep_old(root: &Path, file: &Path, old: &Old<'_>, new: &str, now: Timestamp) -> io::Result<()> {
    if old.text == new || old.text.trim().is_empty() {
        return Ok(());
    }
    let newest = list(root, file).first().copied();
    if let Some(newest) = newest {
        let is_far = |from: Timestamp, to: Timestamp| to.duration_since(from) >= SPACE;
        let is_wanted = old.always
            || is_far(newest, old.time)
            || is_far(old.time, now)
            || old.text.len() >= new.len() + LARGE_REMOVAL;
        if !is_wanted || read(root, file, newest).is_ok_and(|kept| kept == old.text) {
            return Ok(());
        }
    }
    let second = newest.map_or(old.time.as_second(), |newest| {
        old.time.as_second().max(newest.as_second() + 1)
    });
    fs::create_dir_all(folder(root, file))?;
    keep_out_of_git(root)?;
    write_whole(&folder(root, file).join(name(second)), old.text)?;
    for version in superfluous(&list(root, file), now) {
        fs::remove_file(folder(root, file).join(name(version.as_second())))?;
    }
    Ok(())
}

/// A file in the project folder that belongs only to this computer.
pub(crate) fn local_file(root: &Path, name: &str) -> PathBuf {
    root.join(LOCAL_DATA).join(name)
}

pub(crate) fn write_local(root: &Path, name: &str, text: &str) -> io::Result<()> {
    fs::create_dir_all(root.join(LOCAL_DATA))?;
    keep_out_of_git(root)?;
    let file = local_file(root, name);
    write_whole(&file, text)
}

fn keep_out_of_git(root: &Path) -> io::Result<()> {
    let rules = root.join(LOCAL_DATA).join(".gitignore");
    if rules.exists() {
        return Ok(());
    }
    fs::write(rules, "*\n")
}

fn superfluous(versions: &[Timestamp], now: Timestamp) -> Vec<Timestamp> {
    let mut day = None;
    versions
        .iter()
        .copied()
        .filter(|version| {
            let age = now.duration_since(*version);
            if age < EACH_VERSION {
                return false;
            }
            let date = version.to_zoned_datetime(TimeZone::UTC).date();
            let is_last_of_day = day.replace(date) != Some(date);
            !is_last_of_day || age >= EACH_DAY
        })
        .collect()
}

fn folder(root: &Path, file: &Path) -> PathBuf {
    root.join(FOLDER).join(file)
}

fn name(second: i64) -> String {
    format!("{second}.{EXTENSION}")
}

pub(crate) fn list(root: &Path, file: &Path) -> Vec<Timestamp> {
    let Ok(entries) = fs::read_dir(folder(root, file)) else {
        return Vec::new();
    };
    let mut versions: Vec<Timestamp> = entries
        .flatten()
        .filter_map(|entry| {
            let path = entry.path();
            let is_version = path
                .extension()
                .is_some_and(|extension| extension == EXTENSION);
            let second = path.file_stem()?.to_str()?.parse().ok()?;
            is_version.then(|| Timestamp::from_second(second).ok())?
        })
        .collect();
    versions.sort_unstable_by(|one, other| other.cmp(one));
    versions
}

pub(crate) fn read(root: &Path, file: &Path, version: Timestamp) -> io::Result<String> {
    fs::read_to_string(folder(root, file).join(name(version.as_second())))
}

pub(crate) fn rename(root: &Path, old: &Path, new: &Path) -> io::Result<()> {
    let versions = list(root, old);
    if versions.is_empty() {
        return Ok(());
    }
    let (from, to) = (folder(root, old), folder(root, new));
    fs::create_dir_all(&to)?;
    for version in versions {
        let name = name(version.as_second());
        fs::rename(from.join(&name), to.join(&name))?;
    }
    fs::remove_dir(from)
}

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Select(Timestamp),
    Back,
    Restore,
}

#[derive(Debug)]
struct Compared {
    version: Timestamp,
    old: String,
    lines: Vec<ComparedLine>,
    editor: Option<(u64, u64)>,
}

#[derive(Debug)]
struct Shown {
    root: PathBuf,
    file: PathBuf,
    saved: u64,
}

#[derive(Debug, Default)]
pub(crate) struct Versions {
    shown: Option<Shown>,
    times: Vec<Timestamp>,
    words: BTreeMap<Timestamp, usize>,
    now: Option<((u64, u64), usize)>,
    compared: Option<Compared>,
}

impl Versions {
    pub(crate) fn follow(&mut self, root: &Path, file: &Path, saved: u64) {
        // The main file has the same name in most projects.
        let is_same_file = |shown: &Shown| shown.root == root && shown.file == file;
        let before = self.shown.take_if(|shown| is_same_file(shown));
        self.shown = Some(Shown {
            root: root.to_path_buf(),
            file: file.to_path_buf(),
            saved,
        });
        if before.as_ref().is_some_and(|before| before.saved == saved) {
            return;
        }
        if before.is_none() {
            self.compared = None;
            self.words.clear();
        }
        self.times = list(root, file);
        let known = std::mem::take(&mut self.words);
        let count = |time: &Timestamp| {
            let text = || read(root, file, *time).ok();
            known
                .get(time)
                .copied()
                .or_else(|| text().map(|text| count_words(&text)))
        };
        self.words = self
            .times
            .iter()
            .filter_map(|time| Some((*time, count(time)?)))
            .collect();
    }

    pub(crate) fn compare(&mut self, version: Timestamp, old: String) {
        self.compared = Some(Compared {
            version,
            old,
            lines: Vec::new(),
            editor: None,
        });
    }

    pub(crate) fn refresh(&mut self, editor: &Editor) {
        let version = (editor.id(), editor.revision());
        if self.now.is_none_or(|(counted, _)| counted != version) {
            self.now = Some((version, count_words(&text_now(editor))));
        }
        let Some(compared) = &mut self.compared else {
            return;
        };
        let version = Some(version);
        if compared.editor != version {
            compared.lines = compared_with_editor(&compared.old, editor);
            compared.editor = version;
        }
    }

    pub(crate) fn back(&mut self) {
        self.compared = None;
    }

    pub(crate) fn old_text(&self) -> Option<&str> {
        self.compared.as_ref().map(|compared| compared.old.as_str())
    }

    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Element<'a, Message> {
        let content = match &self.compared {
            Some(compared) => comparison(compared, localizer, colors),
            None if self.times.is_empty() => text(localizer.text("versions-empty"))
                .style(style::muted)
                .into(),
            None => self.list_view(localizer),
        };
        let [_, around] = tool_header::AROUND_LISTS;
        let sides = if self.compared.is_none() && !self.times.is_empty() {
            around
        } else {
            gap::M
        };
        container(content)
            .padding([gap::M, sides])
            .width(Fill)
            .height(Fill)
            .style(style::panel)
            .into()
    }

    fn difference(&self, version: Timestamp, localizer: &Localizer) -> Option<String> {
        let (_, now) = self.now?;
        let then = *self.words.get(&version)?;
        let mut args = FluentArgs::new();
        args.set("count", then.abs_diff(now));
        (then != now).then(|| {
            let id = if then > now {
                "versions-more-words"
            } else {
                "versions-fewer-words"
            };
            localizer.format(id, &args)
        })
    }

    fn list_view<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        let file = self.shown.as_ref().map(|shown| shown.file.display());
        args.set(
            "file",
            file.map_or_else(String::new, |file| file.to_string()),
        );
        let subject = text(localizer.format("versions-of", &args))
            .size(font_size::SMALL)
            .style(style::muted);
        let mut rows = column![container(subject).padding([0.0, gap::S])].spacing(gap::XXS);
        let today = Timestamp::now();
        let mut shown = String::new();
        for version in &self.times {
            let day = dates::day_of(localizer, *version, today, &TimeZone::system());
            if day != shown {
                shown.clone_from(&day);
                rows = rows.push(
                    container(text(day).font(font::UI_SEMIBOLD).size(font_size::SMALL))
                        .padding(Padding::from([gap::XXS, gap::S]).top(gap::M)),
                );
            }
            rows =
                rows.push(
                    button(
                        row![text(dates::time(localizer, *version, &TimeZone::system()))]
                            .push(self.difference(*version, localizer).map(|words| {
                                text(words).size(font_size::SMALL).style(style::muted)
                            }))
                            .spacing(gap::S)
                            .align_y(Vertical::Center),
                    )
                    .padding([gap::XS, gap::S])
                    .width(Fill)
                    .style(style::list_item(false))
                    .on_press(Message::Select(*version)),
                );
        }
        scrollable(rows).height(Fill).into()
    }
}

fn count_words(text: &str) -> usize {
    text.split_whitespace().count()
}

fn comparison<'a>(
    compared: &'a Compared,
    localizer: &Localizer,
    colors: &Colors,
) -> Element<'a, Message> {
    let mut args = FluentArgs::new();
    args.set(
        "time",
        dates::day_and_time(
            localizer,
            compared.version,
            Timestamp::now(),
            &TimeZone::system(),
        ),
    );
    let small = |words: String| text(words).size(font_size::SMALL);
    let header = row![
        text(localizer.format("versions-changes", &args))
            .font(font::UI_SEMIBOLD)
            .width(Fill),
        button(small(localizer.text("history-back")))
            .padding([gap::XXS, gap::S])
            .style(style::link)
            .on_press(Message::Back),
    ]
    .align_y(Vertical::Center);
    let content = column![header].spacing(gap::S);
    if !has_changes(&compared.lines) {
        return content
            .push(text(localizer.text("versions-no-changes")).style(style::muted))
            .into();
    }
    content
        .push(
            small_button(localizer.text("history-restore"), style::secondary)
                .on_press(Message::Restore),
        )
        .push(changed_lines(&compared.lines, localizer, colors))
        .into()
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;
    use presswork_ui::color::LIGHT;

    use super::*;

    const START: i64 = 1_766_000_000;

    fn at(seconds: i64) -> Timestamp {
        Timestamp::from_second(START + seconds).unwrap()
    }

    fn chapter() -> PathBuf {
        Path::new("chapters").join("one.typ")
    }

    fn save(root: &Path, (text, time): (&str, i64), new: &str, now: i64) {
        let old = Old {
            text,
            time: at(time),
            always: false,
        };
        keep_old(root, &chapter(), &old, new, at(now)).unwrap();
    }

    fn texts(root: &Path) -> Vec<String> {
        list(root, &chapter())
            .into_iter()
            .map(|version| read(root, &chapter(), version).unwrap())
            .collect()
    }

    #[test]
    fn each_text_of_the_versions_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn the_versions_and_their_changes_start_at_the_edge_of_the_title() {
        let localizer = Localizer::english();
        let mut versions = Versions {
            times: vec![at(0)],
            ..Versions::default()
        };
        let time = dates::time(&localizer, at(0), &TimeZone::system());
        let start = |versions: &Versions, words: &str| {
            let mut ui = simulator(versions.view(&localizer, &LIGHT));
            ui.find(words).unwrap().bounds().x
        };

        let row = start(&versions, &time);
        versions.compare(at(0), String::new());
        let note = start(&versions, &localizer.text("versions-no-changes"));

        assert!((row - gap::M).abs() < 0.01, "{row}");
        assert!((note - gap::M).abs() < 0.01, "{note}");
    }

    #[test]
    fn a_version_stays_each_five_minutes() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();

        save(root, ("one", 0), "one t", 10_000);
        save(root, ("one t", 10_000), "one tw", 10_001);
        save(root, ("one tw", 10_001), "one two", 10_002);
        save(root, ("one two", 10_290), "one two three", 10_291);
        save(
            root,
            ("one two three", 10_300),
            "one two three four",
            10_301,
        );

        assert_eq!(texts(root), ["one two three", "one t", "one"]);
        assert_eq!(list(root, &chapter())[2], at(0));
    }

    #[test]
    fn the_text_of_the_last_session_and_a_removed_part_stay() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let long = "words ".repeat(50);

        save(root, ("start", 0), "a", 1);
        save(root, ("last words", 60), "last word", 9_000);
        assert_eq!(texts(root), ["last words", "start"]);
        save(root, (&long, 61), "", 62);

        assert_eq!(texts(root), [long.as_str(), "last words", "start"]);
        assert_eq!(list(root, &chapter())[0], at(61));
    }

    #[test]
    fn the_same_text_or_an_empty_text_makes_no_version() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();

        save(root, ("same", 0), "same", 1);
        save(root, (" \n", 0), "new", 1);
        assert_eq!(texts(root), [] as [&str; 0]);
        save(root, ("same", 0), "other", 1);
        save(root, ("same", 5_000), "different", 90_000);

        assert_eq!(texts(root), ["same"]);
    }

    #[test]
    fn old_versions_stay_one_for_each_day() {
        let day = 86_400;
        let now = at(0);
        let versions: Vec<Timestamp> =
            [-60, -6 * day, -8 * day, -8 * day - 60, -9 * day, -400 * day]
                .map(at)
                .to_vec();

        assert_eq!(superfluous(&versions, now), [versions[3], versions[5]]);
    }

    #[test]
    fn a_save_keeps_the_text_that_was_on_the_disk() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let main = Path::new("main.typ");

        keep(root, main, "new").unwrap();
        fs::write(root.join(main), [0xff, 0xfe]).unwrap();
        keep(root, main, "new").unwrap();
        assert_eq!(list(root, main), []);
        fs::write(root.join(main), "old").unwrap();
        keep(root, main, "new").unwrap();

        let versions = list(root, main);
        assert_eq!(read(root, main, versions[0]).unwrap(), "old");
    }

    #[test]
    fn git_ignores_the_local_data() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let rules = root.join(".presswork").join(".gitignore");

        save(root, ("one", 0), "one t", 10_000);
        assert_eq!(fs::read_to_string(&rules).unwrap(), "*\n");
        fs::write(&rules, "history/\n").unwrap();
        save(root, ("one t", 10_000), "two", 20_000);

        assert_eq!(fs::read_to_string(&rules).unwrap(), "history/\n");
    }

    #[test]
    fn a_project_of_the_server_keeps_no_local_versions() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let index = root.join(server_project::INDEX);
        fs::create_dir_all(index.parent().unwrap()).unwrap();
        fs::write(index, "{}").unwrap();
        fs::write(root.join("main.typ"), "old").unwrap();

        keep(root, Path::new("main.typ"), "new").unwrap();

        assert_eq!(list(root, Path::new("main.typ")), []);
    }

    #[test]
    fn the_versions_follow_a_new_file_name() {
        let folder = tempfile::tempdir().unwrap();
        let root = folder.path();
        let new = Path::new("two.typ");
        save(root, ("one", 0), "one t", 10_000);

        rename(root, &chapter(), new).unwrap();
        rename(root, Path::new("none.typ"), new).unwrap();

        assert_eq!(list(root, &chapter()), []);
        assert_eq!(read(root, new, at(0)).unwrap(), "one");
    }
}
