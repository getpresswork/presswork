use std::fs;
use std::path::PathBuf;

use presswork_ui::theme::Scheme;
use serde::{Deserialize, Serialize};

const FILE: &str = "appearance.json";

#[derive(Debug, Default)]
pub(crate) struct Appearance {
    file: Option<PathBuf>,
    scheme: Scheme,
    vim: bool,
}

#[derive(Debug, Serialize, Deserialize)]
struct Saved {
    scheme: String,
    #[serde(default)]
    vim: bool,
}

impl Appearance {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let saved = file
            .as_deref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str::<Saved>(&text).ok());
        let vim = saved.as_ref().is_some_and(|saved| saved.vim);
        let scheme = saved
            .and_then(|saved| {
                Scheme::ALL
                    .into_iter()
                    .find(|scheme| scheme.name() == saved.scheme)
            })
            .unwrap_or_default();
        Self { file, scheme, vim }
    }

    pub(crate) fn scheme(&self) -> Scheme {
        self.scheme
    }

    pub(crate) fn choose(&mut self, scheme: Scheme) {
        self.scheme = scheme;
        self.save();
    }

    pub(crate) fn vim(&self) -> bool {
        self.vim
    }

    pub(crate) fn set_vim(&mut self, vim: bool) {
        self.vim = vim;
        self.save();
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let saved = Saved {
            scheme: self.scheme.name().to_owned(),
            vim: self.vim,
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
