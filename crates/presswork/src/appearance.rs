use std::fs;
use std::path::PathBuf;

use presswork_ui::theme::{Mode, Scheme};
use serde::{Deserialize, Serialize};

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

#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Appearance {
    file: Option<PathBuf>,
    scheme: Scheme,
    brightness: Brightness,
    vim: bool,
    motion: bool,
    autosave: bool,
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
}

fn on() -> bool {
    true
}

impl Appearance {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let saved = file
            .as_deref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<Saved>(&text).ok());
        let vim = saved.as_ref().is_some_and(|saved| saved.vim);
        let motion = saved.as_ref().is_none_or(|saved| saved.motion);
        let autosave = saved.as_ref().is_none_or(|saved| saved.autosave);
        let brightness = saved
            .as_ref()
            .and_then(|saved| {
                Brightness::ALL
                    .into_iter()
                    .find(|brightness| brightness.name() == saved.brightness)
            })
            .unwrap_or_default();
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
        }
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
        };
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| {
                let text = serde_json::to_string_pretty(&saved).map_err(std::io::Error::other)?;
                fs::write(file, text)
            });
        if let Err(error) = written {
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
    use super::*;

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
