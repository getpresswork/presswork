use unicode_normalization::UnicodeNormalization as _;
use unicode_normalization::char::is_combining_mark;

/// The text in small letters and without accents, for a search and for the order of a list.
#[must_use]
pub fn fold(text: &str) -> String {
    text.nfd()
        .filter(|character| !is_combining_mark(*character))
        .flat_map(char::to_lowercase)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn capitals_and_accents_do_not_count() {
        assert_eq!(fold("Página"), "pagina");
        assert_eq!(fold("ÁLVAREZ, Íñigo"), "alvarez, inigo");
        assert_eq!(fold("e\u{301}dition"), "edition");
    }
}
