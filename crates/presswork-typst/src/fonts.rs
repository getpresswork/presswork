use typst::foundations::Bytes;
use typst::text::{Font, FontBook};
use typst::utils::LazyHash;

pub const MATH_FAMILY: &str = "New Computer Modern Math";

#[derive(Debug)]
pub struct Fonts {
    pub(crate) book: LazyHash<FontBook>,
    pub(crate) fonts: Vec<Font>,
}

impl Fonts {
    #[must_use]
    pub fn embedded() -> Self {
        let fonts: Vec<Font> = typst_assets::fonts()
            .flat_map(|data| Font::iter(Bytes::new(data)))
            .collect();
        Self {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    }

    /// Adds font files, such as the fonts of the interface.
    #[must_use]
    pub fn and(self, files: &[&'static [u8]]) -> Self {
        let mut fonts = self.fonts;
        let added = files.iter().copied();
        fonts.extend(added.flat_map(|data| Font::iter(Bytes::new(data))));
        Self {
            book: LazyHash::new(FontBook::from_fonts(&fonts)),
            fonts,
        }
    }

    #[must_use]
    pub fn families(&self) -> Vec<String> {
        self.book
            .families()
            .map(|(family, _)| family.to_owned())
            .collect()
    }
}

#[must_use]
pub fn math_font() -> Option<&'static [u8]> {
    typst_assets::fonts()
        .find(|data| Font::iter(Bytes::new(*data)).any(|font| font.info().family == MATH_FAMILY))
}

/// The file of an embedded font, for a program that draws with it outside of Typst.
#[must_use]
pub fn embedded_file(family: &str, is_bold: bool, is_italic: bool) -> Option<&'static [u8]> {
    use typst::text::{FontStyle, FontWeight};
    let weight = if is_bold {
        FontWeight::BOLD
    } else {
        FontWeight::REGULAR
    };
    typst_assets::fonts().find(|data| {
        Font::iter(Bytes::new(*data)).any(|font| {
            let info = font.info();
            info.family == family
                && info.variant.weight == weight
                && (info.variant.style != FontStyle::Normal) == is_italic
        })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_style_of_the_text_font_has_its_own_file() {
        let regular = embedded_file("Libertinus Serif", false, false).unwrap();
        let bold = embedded_file("Libertinus Serif", true, false).unwrap();
        let italic = embedded_file("Libertinus Serif", false, true).unwrap();

        assert_ne!(regular.len(), bold.len());
        assert_ne!(regular.len(), italic.len());
        assert!(embedded_file("DejaVu Sans Mono", false, false).is_some());
        assert!(embedded_file("Inter", false, false).is_none());
    }

    #[test]
    fn the_math_font_is_there() {
        assert!(math_font().is_some());
    }

    #[test]
    fn the_embedded_fonts_include_the_typst_defaults() {
        let families = Fonts::embedded().families();

        for family in [
            "Libertinus Serif",
            "New Computer Modern",
            "DejaVu Sans Mono",
        ] {
            assert!(
                families.iter().any(|name| name == family),
                "{family} is missing from {families:?}"
            );
        }
    }
}
