use std::sync::LazyLock;

pub use iced::Theme;
pub use iced::theme::Mode;
use iced::theme::Palette;

use crate::color::{ADWAITA_DARK, ADWAITA_LIGHT, Colors, ISLANDS_DARK, ISLANDS_LIGHT};

static ISLANDS_LIGHT_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Islands Light", &ISLANDS_LIGHT));
static ISLANDS_DARK_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Islands Dark", &ISLANDS_DARK));
static ADWAITA_LIGHT_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Adwaita Light", &ADWAITA_LIGHT));
static ADWAITA_DARK_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Adwaita Dark", &ADWAITA_DARK));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scheme {
    #[default]
    Islands,
    Adwaita,
}

impl Scheme {
    pub const ALL: [Self; 2] = [Self::Islands, Self::Adwaita];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Islands => "Islands",
            Self::Adwaita => "Adwaita",
        }
    }

    #[must_use]
    pub fn theme(self, mode: Mode) -> Theme {
        match (self, mode) {
            (Self::Islands, Mode::Light | Mode::None) => ISLANDS_LIGHT_THEME.clone(),
            (Self::Islands, Mode::Dark) => ISLANDS_DARK_THEME.clone(),
            (Self::Adwaita, Mode::Light | Mode::None) => ADWAITA_LIGHT_THEME.clone(),
            (Self::Adwaita, Mode::Dark) => ADWAITA_DARK_THEME.clone(),
        }
    }
}

#[must_use]
pub fn light() -> Theme {
    Scheme::Islands.theme(Mode::Light)
}

#[must_use]
pub fn dark() -> Theme {
    Scheme::Islands.theme(Mode::Dark)
}

#[must_use]
pub fn for_mode(mode: Mode) -> Theme {
    Scheme::default().theme(mode)
}

#[must_use]
pub fn colors(theme: &Theme) -> &'static Colors {
    let palette = theme.palette();
    let is_adwaita = |colors: &Colors| palette == palette_of(colors);
    if theme.extended_palette().is_dark {
        if is_adwaita(&ADWAITA_DARK) {
            &ADWAITA_DARK
        } else {
            &ISLANDS_DARK
        }
    } else if is_adwaita(&ADWAITA_LIGHT) {
        &ADWAITA_LIGHT
    } else {
        &ISLANDS_LIGHT
    }
}

fn custom(name: &'static str, colors: &Colors) -> Theme {
    Theme::custom(name, palette_of(colors))
}

fn palette_of(colors: &Colors) -> Palette {
    Palette {
        background: colors.page,
        text: colors.ink,
        primary: colors.accent_fill,
        success: colors.success,
        warning: colors.warning,
        danger: colors.danger,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::{DARK, LIGHT};

    #[test]
    fn light_theme_uses_the_page_ink_and_accent_colors() {
        let palette = light().palette();

        assert_eq!(palette.background, LIGHT.page);
        assert_eq!(palette.text, LIGHT.ink);
        assert_eq!(palette.primary, LIGHT.accent_fill);
    }

    #[test]
    fn only_the_dark_theme_is_dark() {
        for scheme in Scheme::ALL {
            assert!(scheme.theme(Mode::Dark).extended_palette().is_dark);
            assert!(!scheme.theme(Mode::Light).extended_palette().is_dark);
            assert!(!scheme.theme(Mode::None).extended_palette().is_dark);
        }
    }

    #[test]
    fn islands_is_the_theme_without_a_choice() {
        assert_eq!(for_mode(Mode::Dark), dark());
        assert_eq!(for_mode(Mode::Light), light());
        assert_eq!(light().to_string(), "Islands Light");
    }

    #[test]
    fn colors_gives_the_tokens_of_the_theme() {
        assert_eq!(colors(&light()), &LIGHT);
        assert_eq!(colors(&dark()), &DARK);
        assert_eq!(colors(&Scheme::Adwaita.theme(Mode::Light)), &ADWAITA_LIGHT);
        assert_eq!(colors(&Scheme::Adwaita.theme(Mode::Dark)), &ADWAITA_DARK);
    }

    #[test]
    fn each_scheme_has_its_own_name() {
        assert_eq!(Scheme::ALL.map(Scheme::name), ["Islands", "Adwaita"]);
    }
}
