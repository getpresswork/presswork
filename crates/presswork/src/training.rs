//! The training videos. Each one has a script that does the work of a person, and the same
//! script is a test: if the application changes and a step does not find its button, the test
//! names the video and the step.
//!
//! A script points only at ids and at words of the application. The captions take the names of
//! the buttons from the messages of the application.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::time::Duration;

use iced::keyboard::{Key, Modifiers};
use presswork_preview::Action as PreviewAction;
use presswork_ui::split::{Change, Extent};
use serde::Deserialize;

use crate::app::{Message, send};
use crate::file_panel::Message as FilesMessage;
use crate::film::{
    PREVIEW_PAGES, Reel, Script, Sight, Stage, Target, Window, film_folder, pictures_in,
    record_scene, rehearse,
};
use crate::film_scenes::EDITOR;
use crate::i18n::Localizer;
use crate::panes::{Edge, Message as PanesMessage};

mod book;
mod design;
mod export;
mod layout;
mod packages;
mod pictures;
mod proof;
mod python;
mod scan;
mod sources;
mod start;
mod tasks;
mod together;
mod versions;
mod write;

/// A free place on the pages.
const BELOW_THE_TEXT: Target = Target::In {
    id: PREVIEW_PAGES,
    x: 0.5,
    y: 0.75,
};
/// The pages get more space than the text, so the words on them are large.
const PANES: [PanesMessage; 2] = [
    PanesMessage(Edge::Side, Change::Drag(Extent::Pixels(200.0))),
    PanesMessage(Edge::Preview, Change::Drag(Extent::Share(0.4))),
];
/// The page of a new book is a little larger with this size, and all of it shows.
const LARGE: Message = Message::Preview(PreviewAction::ZoomTo(90));
const START: Target = Target::Window { x: 0.5, y: 0.5 };
/// The first caption has the name of the video. The work starts after this time.
const OPENING: u64 = 1500;
/// The least time between a caption and the work.
const READ: u64 = 700;
const WAY: u64 = 1000;
const DRAG: u64 = 1500;
/// The pointer stands still before a click.
const AIM: u64 = 400;
/// The least time between the work and the next caption.
const RESULT: u64 = 500;
const PACE: u64 = 55;
/// The limits for the time of a rest.
const LEAST_REST: Duration = Duration::from_millis(300);
const MOST_REST: Duration = Duration::from_millis(1500);
const TIME_FOR_A_WORD: Duration = Duration::from_millis(280);
const TIME_FOR_A_CAPTION: Duration = Duration::from_millis(1000);
/// A longer caption does not go into one line.
const CAPTION: usize = 78;

/// The parts of `film/training/training.json` that the recorder uses.
#[derive(Debug, Deserialize)]
struct Series {
    rate: u32,
    /// The length of each video in milliseconds.
    length: u64,
    window: Window,
    videos: Vec<Video>,
}

#[derive(Debug, Deserialize)]
struct Video {
    name: String,
    title: String,
    /// The page of the guide, and the heading on it.
    guide: String,
}

struct Lesson {
    name: &'static str,
    stage: fn() -> Stage,
    course: fn(Course, &Path) -> Course,
}

/// Makes the list of the videos, and two tests for each. One does the steps in each test run,
/// and the other one records the pictures.
macro_rules! lessons {
    ($($name:ident),+) => {
        const LESSONS: &[Lesson] = &[$(Lesson {
            name: stringify!($name),
            stage: $name::stage,
            course: $name::course,
        }),+];

        mod rehearsal {
            $(
                #[test]
                fn $name() {
                    super::do_without_pictures(stringify!($name));
                }
            )+
        }

        mod record {
            $(
                #[test]
                #[ignore = "writes the pictures of a training video"]
                fn $name() {
                    super::take_pictures(stringify!($name));
                }
            )+
        }
    };
}

lessons!(
    start, write, pictures, sources, design, layout, together, tasks, proof, versions, export,
    packages, python, scan
);

impl Series {
    fn read() -> Self {
        let file = film_folder().join("training/training.json");
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    fn video(&self, name: &str) -> &Video {
        let found = self.videos.iter().find(|video| video.name == name);
        found.unwrap_or_else(|| panic!("training.json has no video {name}"))
    }

    fn reel(&self, rate: u32) -> Reel {
        Reel {
            rate,
            window: self.window,
            shown: 1.0,
            pictures: pictures_in(self.length(), rate),
            works_alone: true,
        }
    }

    fn length(&self) -> Duration {
        Duration::from_millis(self.length)
    }
}

impl Lesson {
    fn of(name: &str) -> &'static Self {
        LESSONS.iter().find(|lesson| lesson.name == name).unwrap()
    }

    fn stage(&self) -> Stage {
        let mut stage = (self.stage)();
        // The captions name the menu of the window, and macOS has a different one.
        stage.app.use_own_controls();
        for change in PANES {
            send(&mut stage.app, Message::Panes(change));
        }
        stage
    }

    /// The script with the exact length of a video.
    fn script(&self, series: &Series, folder: &Path) -> Script {
        let course = Course::new(&series.video(self.name).title);
        let fitted = (self.course)(course, folder).fitted(series.length());
        fitted.unwrap_or_else(|problem| panic!("{}: {problem}", self.name))
    }
}

fn do_without_pictures(name: &str) {
    let (series, lesson) = (Series::read(), Lesson::of(name));
    let stage = lesson.stage();
    let script = lesson.script(&series, &folder_of(&stage));
    rehearse(name, stage, script, series.reel(series.rate));
}

fn take_pictures(name: &str) {
    let (series, lesson) = (Series::read(), Lesson::of(name));
    let stage = lesson.stage();
    let script = lesson.script(&series, &folder_of(&stage));
    let rate = crate::film::rate().unwrap_or(series.rate);
    record_scene(name, stage, script, series.reel(rate));
}

fn folder_of(stage: &Stage) -> PathBuf {
    let folder = stage.folder.as_ref().map(tempfile::TempDir::path);
    folder.unwrap_or(Path::new("")).to_path_buf()
}

/// The steps of a video. The time that the steps do not need goes in equal parts to the rests,
/// so each video has the same length.
struct Course {
    script: Script,
    localizer: Localizer,
    /// The places for more time, as the number of the steps before them.
    rests: Vec<usize>,
    /// The captions with their times.
    captions: Vec<(usize, String)>,
}

impl Course {
    fn new(title: &str) -> Self {
        let course = Self {
            script: Script::default(),
            localizer: Localizer::english(),
            rests: Vec::new(),
            captions: Vec::new(),
        };
        course
            .with(|script| script.moves(START, 0))
            .shows(format!("**{title}**"))
            .waits(OPENING)
    }

    fn with(mut self, change: impl FnOnce(Script) -> Script) -> Self {
        self.script = change(std::mem::take(&mut self.script));
        self
    }

    fn shows(mut self, words: String) -> Self {
        self.captions
            .push((self.script.steps().len(), words.clone()));
        self.with(|script| script.caption(words))
    }

    /// The next thing to do. The name of a message in braces stands for the words of the
    /// application: `Click **{home-new-project}**.`
    fn says(self, words: &str) -> Self {
        let words = with_names(&self.localizer, words);
        let course = if self.captions.len() > 1 {
            self.waits(RESULT).rests()
        } else {
            self
        };
        course.shows(words)
    }

    /// The person reads the caption before the work.
    fn reads(self) -> Self {
        self.rests().waits(READ)
    }

    fn rests(mut self) -> Self {
        self.rests.push(self.script.steps().len());
        self
    }

    fn waits(self, milliseconds: u64) -> Self {
        self.with(|script| script.wait(milliseconds))
    }

    /// The camera goes to these things while the person reads the caption.
    fn near(self, things: impl IntoIterator<Item = Target>) -> Self {
        let things = things.into_iter().collect();
        self.with(|script| script.looks_at(things))
    }

    fn near_files_and_text(self) -> Self {
        let title = self.words("files-title");
        self.near([title, Target::Id(EDITOR)])
    }

    /// The empty side of the pages stays outside, so the words are larger.
    fn near_text_and_pages(self) -> Self {
        let title = self.words("pane-preview");
        let pages = Target::In {
            id: PREVIEW_PAGES,
            x: 0.89,
            y: 0.0,
        };
        self.near([title, Target::Id(EDITOR), pages])
    }

    fn near_pages(self) -> Self {
        let edge = Target::Window { x: 1.0, y: 0.5 };
        self.near([Target::Id(PREVIEW_PAGES), edge])
    }

    fn starts_with(self, message: Message) -> Self {
        self.with(|script| script.at(0).tell(message).wait(OPENING))
    }

    /// The pages of a file show from the start.
    fn starts_in(self, file: &str) -> Self {
        self.starts_with(Message::Files(FilesMessage::Open(file.into())))
    }

    fn far(self) -> Self {
        self.near([])
    }

    fn points_at(self, target: Target) -> Self {
        self.reads()
            .with(|script| script.moves(target, WAY).wait(AIM))
    }

    fn clicks(self, target: Target) -> Self {
        self.points_at(target).with(Script::click)
    }

    /// The pointer is at its place already.
    fn right_clicks(self) -> Self {
        self.reads().with(Script::right_click)
    }

    fn double_clicks(self, target: Target) -> Self {
        self.points_at(target).with(Script::double_click)
    }

    /// Clicks a button that has only a picture. Its name shows first.
    fn clicks_tool(self, id: &'static str) -> Self {
        self.points_at(Target::Id(id))
            .with(|script| script.shows_tip().wait(READ).click())
    }

    /// The words of a message of the application.
    fn clicks_on(self, id: &str) -> Self {
        let words = self.words(id);
        self.clicks(words)
    }

    fn words(&self, id: &str) -> Target {
        Target::Words(self.name(id))
    }

    fn name(&self, id: &str) -> String {
        text(&self.localizer, id)
    }

    /// The control on the right of a label.
    fn control(&self, label: &str) -> Target {
        Target::Control(self.name(label))
    }

    /// Selects a row of the open list. The message of the row has this value.
    fn chooses(self, value: impl Debug) -> Self {
        self.clicks(Target::Choice(format!("{value:?}")))
    }

    fn drags(self, thing: Target, to: Target) -> Self {
        self.points_at(thing).with(|script| script.drags(to, DRAG))
    }

    fn pushes(self, key: Key, held: Modifiers) -> Self {
        self.reads().with(|script| script.strikes_keys(key, held))
    }

    /// The pointer goes away while a person writes.
    fn writes(self, words: &str) -> Self {
        self.reads().with(|script| {
            let typed = script.leaves().types(words, PACE);
            typed.wait(RESULT).returns()
        })
    }

    /// An answer from outside of the window, for example from a dialog of the system. The
    /// pointer was there too.
    fn gets_from_outside(self, message: Message) -> Self {
        self.with(|script| {
            let script = script.leaves().tell(message);
            script.wait(RESULT).moves(START, 0)
        })
    }

    fn sees(self, target: Target) -> Self {
        self.with(|script| script.expects(Sight::Thing(target)))
    }

    fn sees_on_the_pages(self, words: &str) -> Self {
        self.with(|script| script.expects(Sight::OnThePages(words.to_owned())))
    }

    /// Gives each rest the same part of the free time.
    fn fitted(mut self, length: Duration) -> Result<Script, String> {
        self = self.waits(RESULT).rests();
        let needed = self.script.length();
        let free = length
            .checked_sub(needed)
            .ok_or_else(|| format!("The steps need {needed:?}, and the video has {length:?}."))?;
        let rest = free / u32::try_from(self.rests.len()).unwrap();
        if !(LEAST_REST..=MOST_REST).contains(&rest) {
            return Err(format!(
                "Each rest has {rest:?}. The limits are {LEAST_REST:?} and {MOST_REST:?}."
            ));
        }
        let script = self.script.stretched(&self.rests, rest);
        let times = self
            .captions
            .iter()
            .map(|(step, _)| script.steps()[*step].0);
        let ends = times.clone().skip(1).chain([length]);
        for (((_, words), start), end) in self.captions.iter().zip(times).zip(ends).skip(1) {
            examine_caption(words, end.saturating_sub(start))?;
        }
        Ok(script)
    }
}

fn time_for(words: &str) -> Duration {
    let count = u32::try_from(words.split_whitespace().count()).unwrap();
    TIME_FOR_A_CAPTION + TIME_FOR_A_WORD * count
}

fn examine_caption(words: &str, shown: Duration) -> Result<(), String> {
    let letters = words.replace("**", "").chars().count();
    if letters > CAPTION {
        return Err(format!(
            "“{words}” has {letters} letters. Use {CAPTION} or fewer."
        ));
    }
    let needed = time_for(words);
    if shown < needed {
        return Err(format!(
            "“{words}” shows for {shown:?} and needs {needed:?}."
        ));
    }
    Ok(())
}

fn text(localizer: &Localizer, id: &str) -> String {
    let words = localizer.text(id);
    assert_ne!(words, id, "The application has no message {id}");
    words
}

/// Puts the words of the messages in their places. A caption does not show the three dots of
/// a button that asks for more.
fn with_names(localizer: &Localizer, caption: &str) -> String {
    let mut words = String::new();
    for part in caption.split_inclusive('}') {
        let Some((before, id)) = part.split_once('{') else {
            words.push_str(part);
            continue;
        };
        let name = text(localizer, id.trim_end_matches('}'));
        words.push_str(before);
        words.push_str(name.trim_end_matches('…'));
    }
    words
}

mod tests {
    use super::*;

    const MINUTE: Duration = Duration::from_secs(60);

    fn course(steps: usize) -> Course {
        let course = Course::new("Start a book").waits(25_000);
        (0..steps).fold(course, |course, _| {
            course.says("Click the page.").waits(2500)
        })
    }

    /// The identifier that mdBook gives to a heading.
    fn anchor_of(heading: &str) -> String {
        let words = heading.to_lowercase().replace(' ', "-");
        words
            .chars()
            .filter(|letter| letter.is_alphanumeric() || *letter == '-')
            .collect()
    }

    #[test]
    fn each_video_has_a_script_and_a_place_in_the_guide() {
        let videos = Series::read().videos;
        let names: Vec<&str> = videos.iter().map(|video| video.name.as_str()).collect();
        let scripts: Vec<&str> = LESSONS.iter().map(|lesson| lesson.name).collect();
        assert_eq!(names, scripts);
        for video in &videos {
            let (page, heading) = video.guide.split_once('#').unwrap();
            let file = film_folder().join("../guide/src").join(page);
            let text = std::fs::read_to_string(file).unwrap();
            let mut headings = text.lines().filter(|line| line.starts_with('#'));
            assert!(
                headings.any(|line| anchor_of(line.trim_start_matches('#').trim()) == heading),
                "{}: {page} has no heading {heading}",
                video.name
            );
        }
    }

    #[test]
    fn a_caption_has_the_words_of_the_application() {
        let localizer = Localizer::english();
        let button = localizer.text("home-new-project");

        let caption = with_names(&localizer, "Click **{home-new-project}**.");

        assert_eq!(
            caption,
            format!("Click **{}**.", button.trim_end_matches('…'))
        );
    }

    #[test]
    #[should_panic(expected = "The application has no message home-old")]
    fn a_caption_with_an_unknown_message_stops_the_video() {
        with_names(&Localizer::english(), "Click **{home-old}**.");
    }

    fn rehearse_one(step: impl FnOnce(Script) -> Script) {
        let script = Script::default().caption("Click **Old**.".to_owned());
        rehearse(
            "start",
            start::stage(),
            step(script),
            Series::read().reel(1),
        );
    }

    #[test]
    #[should_panic(expected = "start, at “Click **Old**.”: The window does not show")]
    fn a_control_that_is_gone_stops_the_video_at_its_step() {
        rehearse_one(|script| script.moves(Target::Words("Old".to_owned()), 0));
    }

    #[test]
    #[should_panic(expected = "start, at “Click **Old**.”: The pages do not show “Old”")]
    fn a_result_that_does_not_show_stops_the_video_at_its_step() {
        rehearse_one(|script| script.expects(Sight::OnThePages("Old".to_owned())));
    }

    #[test]
    fn the_rests_give_each_video_the_same_length() {
        for steps in [8, 9, 10] {
            let script = course(steps).fitted(MINUTE).unwrap();
            assert!(MINUTE.saturating_sub(script.length()) < Duration::from_micros(1));
        }
    }

    #[test]
    fn a_video_with_too_many_or_too_few_steps_stops() {
        assert!(course(20).fitted(MINUTE).err().unwrap().contains("need"));
        assert!(course(2).fitted(MINUTE).err().unwrap().contains("rest"));
    }

    #[test]
    fn a_person_has_time_to_read_each_caption() {
        let words = "Click the text, and select all of it.";

        assert!(examine_caption(words, Duration::from_secs(4)).is_ok());
        assert!(examine_caption(words, Duration::from_secs(2)).is_err());
        assert!(examine_caption(&"word ".repeat(20), MINUTE).is_err());
    }
}
