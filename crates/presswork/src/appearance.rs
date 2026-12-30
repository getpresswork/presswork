use std::ops::RangeInclusive;
use std::path::PathBuf;

use presswork_i18n::{Language, Region};
use presswork_project::{read_kept, write_kept};
use presswork_ui::theme::{Mode, Scheme};
use serde::{Deserialize, Serialize};

use crate::i18n::Localizer;

const FILE: &str = "appearance.json";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Brightness {
    #[default]
    System,
    Light,
    Dark,
}

impl Brightness {
    pub(crate) const ALL: [Self; 3] = [Self::System, Self::Light, Self::Dark];

    fn name(self) -> &'static str {
        match self {
            Self::System => "system",
            Self::Light => "light",
            Self::Dark => "dark",
        }
    }

    pub(crate) fn mode(self, system: Mode) -> Mode {
        match self {
            Self::System => system,
            Self::Light => Mode::Light,
            Self::Dark => Mode::Dark,
        }
    }
}

const SCALES: [u16; 9] = [75, 80, 90, 100, 110, 125, 150, 175, 200];
const USUAL_SCALE: u16 = 100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Scale(u16);

impl Default for Scale {
    fn default() -> Self {
        Self(USUAL_SCALE)
    }
}

impl Scale {
    pub(crate) const LIMITS: RangeInclusive<u16> = SCALES[0]..=SCALES[SCALES.len() - 1];

    fn saved(percent: u16) -> Self {
        if Self::LIMITS.contains(&percent) {
            Self(percent)
        } else {
            Self::default()
        }
    }

    pub(crate) fn of(percent: u16) -> Self {
        Self(percent.clamp(*Self::LIMITS.start(), *Self::LIMITS.end()))
    }

    pub(crate) fn percent(self) -> u16 {
        self.0
    }

    pub(crate) fn factor(self) -> f32 {
        f32::from(self.0) / f32::from(USUAL_SCALE)
    }

    pub(crate) fn larger(self) -> Self {
        SCALES
            .into_iter()
            .find(|percent| *percent > self.0)
            .map_or(self, Self)
    }

    pub(crate) fn smaller(self) -> Self {
        SCALES
            .into_iter()
            .rfind(|percent| *percent < self.0)
            .map_or(self, Self)
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
struct Notices {
    #[serde(default = "on")]
    busy_notice: bool,
}

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Appearance {
    file: Option<PathBuf>,
    scheme: Scheme,
    brightness: Brightness,
    vim: bool,
    motion: bool,
    autosave: bool,
    notices: Notices,
    scale: Scale,
    /// Without a language, Presswork uses the language of the system.
    language: Option<Language>,
}

#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    scheme: String,
    #[serde(default)]
    brightness: String,
    #[serde(default)]
    vim: bool,
    #[serde(default = "on")]
    motion: bool,
    #[serde(default = "on")]
    autosave: bool,
    #[serde(flatten)]
    notices: Notices,
    #[serde(default)]
    scale: Option<u16>,
    #[serde(default)]
    language: Option<String>,
}

fn on() -> bool {
    true
}

impl Appearance {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let saved = file.as_deref().and_then(read_kept::<Saved>);
        let vim = saved.as_ref().is_some_and(|saved| saved.vim);
        let motion = saved.as_ref().is_none_or(|saved| saved.motion);
        let autosave = saved.as_ref().is_none_or(|saved| saved.autosave);
        let notices = saved
            .as_ref()
            .map_or(Notices { busy_notice: true }, |saved| saved.notices);
        let scale = saved
            .as_ref()
            .and_then(|saved| saved.scale)
            .map_or_else(Scale::default, Scale::saved);
        let brightness = saved
            .as_ref()
            .and_then(|saved| {
                Brightness::ALL
                    .into_iter()
                    .find(|brightness| brightness.name() == saved.brightness)
            })
            .unwrap_or_default();
        let language = saved
            .as_ref()
            .and_then(|saved| saved.language.as_deref())
            .and_then(|tag| {
                Language::ALL
                    .into_iter()
                    .find(|language| language.tag() == tag)
            });
        let scheme = saved
            .and_then(|saved| {
                Scheme::ALL
                    .into_iter()
                    .find(|scheme| scheme.name() == saved.scheme)
            })
            .unwrap_or_default();
        Self {
            file,
            scheme,
            brightness,
            vim,
            motion,
            autosave,
            notices,
            scale,
            language,
        }
    }

    pub(crate) fn language(&self) -> Option<Language> {
        self.language
    }

    pub(crate) fn set_language(&mut self, language: Option<Language>) {
        self.language = language;
        self.save();
    }

    pub(crate) fn localizer(&self) -> Localizer {
        Localizer::new(self.language.unwrap_or_else(Language::of_system))
            .in_region(Region::of_system())
    }

    pub(crate) fn scale(&self) -> Scale {
        self.scale
    }

    pub(crate) fn set_scale(&mut self, scale: Scale) {
        self.scale = scale;
        self.save();
    }

    pub(crate) fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub(crate) fn choose(&mut self, scheme: Scheme) {
        self.scheme = scheme;
        self.save();
    }

    pub(crate) fn brightness(&self) -> Brightness {
        self.brightness
    }

    pub(crate) fn set_brightness(&mut self, brightness: Brightness) {
        self.brightness = brightness;
        self.save();
    }

    pub(crate) fn vim(&self) -> bool {
        self.vim
    }

    pub(crate) fn set_vim(&mut self, vim: bool) {
        self.vim = vim;
        self.save();
    }

    pub(crate) fn motion(&self) -> bool {
        self.motion
    }

    pub(crate) fn set_motion(&mut self, motion: bool) {
        self.motion = motion;
        self.save();
    }

    pub(crate) fn autosave(&self) -> bool {
        self.autosave
    }

    pub(crate) fn set_autosave(&mut self, autosave: bool) {
        self.autosave = autosave;
        self.save();
    }

    pub(crate) fn busy_notice(&self) -> bool {
        self.notices.busy_notice
    }

    pub(crate) fn set_busy_notice(&mut self, busy_notice: bool) {
        self.notices.busy_notice = busy_notice;
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let saved = Saved {
            scheme: self.scheme.name().to_owned(),
            brightness: self.brightness.name().to_owned(),
            vim: self.vim,
            motion: self.motion,
            autosave: self.autosave,
            notices: self.notices,
            scale: Some(self.scale.percent()),
            language: self.language.map(Language::tag),
        };
        if let Err(error) = write_kept(file, &saved) {
            tracing::warn!(%error, path = %file.display(), "The appearance was not saved");
        }
    }
}

pub(crate) fn appearance_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    #[test]
    fn the_size_of_the_interface_stays_and_has_limits() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut appearance = Appearance::load(Some(file.clone()));
        assert_eq!(appearance.scale().percent(), 100);

        appearance.set_scale(appearance.scale().larger().larger());
        assert_eq!(Appearance::load(Some(file.clone())).scale().percent(), 125);
        assert!((appearance.scale().factor() - 1.25).abs() < f32::EPSILON);

        let steps =
            |change: fn(Scale) -> Scale| (0..20).fold(Scale::default(), |scale, _| change(scale));
        assert_eq!(steps(Scale::larger).percent(), 200);
        assert_eq!(steps(Scale::smaller).percent(), 75);
        fs::write(&file, "{ \"scheme\": \"islands\", \"scale\": 900 }").unwrap();
        assert_eq!(Appearance::load(Some(file)).scale(), Scale::default());
    }

    #[test]
    fn the_language_follows_the_system_until_a_person_selects_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        let mut appearance = Appearance::load(Some(file.clone()));
        assert_eq!(appearance.language(), None);

        for language in Language::ALL {
            appearance.set_language(Some(language));

            let again = Appearance::load(Some(file.clone()));
            assert_eq!(again.language(), Some(language));
            assert_eq!(again.localizer().language(), language);
        }
        appearance.set_language(None);
        assert_eq!(Appearance::load(Some(file)).language(), None);
    }

    #[test]
    fn a_language_that_this_version_does_not_have_is_the_one_of_the_system() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        fs::write(&file, r#"{"scheme":"Adwaita","language":"eo"}"#).unwrap();

        assert_eq!(Appearance::load(Some(file)).language(), None);
    }

    #[test]
    fn the_color_scheme_comes_back_from_its_file() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let mut appearance = Appearance::load(Some(file.clone()));
        assert_eq!(appearance.scheme(), Scheme::Islands);

        appearance.choose(Scheme::Adwaita);

        assert_eq!(Appearance::load(Some(file)).scheme(), Scheme::Adwaita);
    }

    #[test]
    fn each_saved_color_scheme_loads_again() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);

        for scheme in Scheme::ALL {
            Appearance::load(Some(file.clone())).choose(scheme);

            assert_eq!(Appearance::load(Some(file.clone())).scheme(), scheme);
        }
    }

    #[test]
    fn the_brightness_follows_the_system_until_a_person_selects_one() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        fs::write(&file, r#"{"scheme":"Adwaita"}"#).unwrap();
        let mut appearance = Appearance::load(Some(file.clone()));
        assert_eq!(appearance.brightness().mode(Mode::Dark), Mode::Dark);
        assert_eq!(appearance.brightness().mode(Mode::Light), Mode::Light);

        appearance.set_brightness(Brightness::Dark);

        let loaded = Appearance::load(Some(file)).brightness();
        assert_eq!(loaded, Brightness::Dark);
        assert_eq!(loaded.mode(Mode::Light), Mode::Dark);
    }

    #[test]
    fn the_notice_about_a_busy_computer_shows_until_a_person_stops_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        assert!(Appearance::load(Some(file.clone())).busy_notice());
        fs::write(&file, r#"{"scheme":"Adwaita"}"#).unwrap();
        let mut appearance = Appearance::load(Some(file.clone()));
        assert!(appearance.busy_notice());

        appearance.set_busy_notice(false);

        assert!(!Appearance::load(Some(file)).busy_notice());
    }

    #[test]
    fn vim_keys_are_off_until_a_person_selects_them() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        fs::write(&file, r#"{"scheme":"Adwaita"}"#).unwrap();
        let mut appearance = Appearance::load(Some(file.clone()));
        assert!(!appearance.vim());

        appearance.set_vim(true);

        let loaded = Appearance::load(Some(file));
        assert!(loaded.vim());
        assert_eq!(loaded.scheme(), Scheme::Adwaita);
    }

    #[test]
    fn animations_are_on_until_a_person_stops_them() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        assert!(Appearance::load(Some(file.clone())).motion());
        fs::write(&file, r#"{"scheme":"Adwaita"}"#).unwrap();
        let mut appearance = Appearance::load(Some(file.clone()));
        assert!(appearance.motion());

        appearance.set_motion(false);

        assert!(!Appearance::load(Some(file)).motion());
    }

    #[test]
    fn presswork_saves_the_text_until_a_person_stops_it() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        assert!(!Appearance::default().autosave());
        assert!(Appearance::load(Some(file.clone())).autosave());
        fs::write(&file, r#"{"scheme":"Adwaita"}"#).unwrap();
        let mut appearance = Appearance::load(Some(file.clone()));
        assert!(appearance.autosave());

        appearance.set_autosave(false);

        let loaded = Appearance::load(Some(file));
        assert!(!loaded.autosave());
        assert!(loaded.motion());
    }

    #[test]
    fn a_broken_file_or_an_unknown_scheme_gives_islands() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);

        for text in ["not json", r#"{"scheme":"Oxblood"}"#] {
            fs::write(&file, text).unwrap();
            assert_eq!(
                Appearance::load(Some(file.clone())).scheme(),
                Scheme::Islands
            );
        }
    }
}
