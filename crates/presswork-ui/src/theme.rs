use std::sync::LazyLock;

pub use iced::Theme;
pub use iced::theme::Mode;
use iced::theme::Palette;

use crate::color::{
    ADWAITA_DARK, ADWAITA_LIGHT, CONTRAST_DARK, CONTRAST_LIGHT, Colors, ISLANDS_DARK, ISLANDS_LIGHT,
};

const ALL_COLORS: [&Colors; 6] = [
    &ISLANDS_LIGHT,
    &ISLANDS_DARK,
    &ADWAITA_LIGHT,
    &ADWAITA_DARK,
    &CONTRAST_LIGHT,
    &CONTRAST_DARK,
];

static ISLANDS_LIGHT_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Islands Light", &ISLANDS_LIGHT));
static ISLANDS_DARK_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Islands Dark", &ISLANDS_DARK));
static ADWAITA_LIGHT_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Adwaita Light", &ADWAITA_LIGHT));
static ADWAITA_DARK_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("Adwaita Dark", &ADWAITA_DARK));
static CONTRAST_LIGHT_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("High Contrast Light", &CONTRAST_LIGHT));
static CONTRAST_DARK_THEME: LazyLock<Theme> =
    LazyLock::new(|| custom("High Contrast Dark", &CONTRAST_DARK));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Scheme {
    #[default]
    Islands,
    Adwaita,
    HighContrast,
}

impl Scheme {
    pub const ALL: [Self; 3] = [Self::Islands, Self::Adwaita, Self::HighContrast];

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Islands => "Islands",
            Self::Adwaita => "Adwaita",
            Self::HighContrast => "High contrast",
        }
    }

    #[must_use]
    pub fn theme(self, mode: Mode) -> Theme {
        match (self, mode) {
            (Self::Islands, Mode::Light | Mode::None) => ISLANDS_LIGHT_THEME.clone(),
            (Self::Islands, Mode::Dark) => ISLANDS_DARK_THEME.clone(),
            (Self::Adwaita, Mode::Light | Mode::None) => ADWAITA_LIGHT_THEME.clone(),
            (Self::Adwaita, Mode::Dark) => ADWAITA_DARK_THEME.clone(),
            (Self::HighContrast, Mode::Light | Mode::None) => CONTRAST_LIGHT_THEME.clone(),
            (Self::HighContrast, Mode::Dark) => CONTRAST_DARK_THEME.clone(),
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
pub fn colors(theme: &Theme) -> &'static Colors {
    let palette = theme.palette();
    let other = if theme.extended_palette().is_dark {
        &ISLANDS_DARK
    } else {
        &ISLANDS_LIGHT
    };
    ALL_COLORS
        .into_iter()
        .find(|colors| palette == palette_of(colors))
        .unwrap_or(other)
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
        assert_eq!(Scheme::default().theme(Mode::Dark), dark());
        assert_eq!(Scheme::default().theme(Mode::None), light());
        assert_eq!(light().to_string(), "Islands Light");
    }

    #[test]
    fn colors_gives_the_tokens_of_the_theme() {
        assert_eq!(colors(&light()), &LIGHT);
        assert_eq!(colors(&dark()), &DARK);
        assert_eq!(colors(&Scheme::Adwaita.theme(Mode::Light)), &ADWAITA_LIGHT);
        assert_eq!(colors(&Scheme::Adwaita.theme(Mode::Dark)), &ADWAITA_DARK);
        let contrast = |mode| colors(&Scheme::HighContrast.theme(mode));
        assert_eq!(contrast(Mode::Light), &CONTRAST_LIGHT);
        assert_eq!(contrast(Mode::Dark), &CONTRAST_DARK);
        assert_eq!(colors(&Theme::Light), &LIGHT);
        assert_eq!(colors(&Theme::Dark), &DARK);
    }

    #[test]
    fn each_scheme_has_its_own_name() {
        assert_eq!(
            Scheme::ALL.map(Scheme::name),
            ["Islands", "Adwaita", "High contrast"]
        );
    }
}
