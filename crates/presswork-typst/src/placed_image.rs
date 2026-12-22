use std::path::{Path, PathBuf};

use crate::cover::is_content;
use crate::paths::{quoted, written};
use crate::table::is_code;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PlacedImage {
    pub file: PathBuf,
    pub alt: String,
    pub caption: String,
    pub width: String,
}

impl PlacedImage {
    #[must_use]
    pub fn is_caption(text: &str) -> bool {
        is_content(text)
    }

    #[must_use]
    pub fn source(&self, text: &str, file: &Path, cursor: usize) -> String {
        let code = self.code(file.parent().unwrap_or(Path::new("")));
        if is_code(text, cursor) {
            return code;
        }
        let (before, after) = (&text[..cursor], &text[cursor..]);
        let above = if before.trim().is_empty() || before.ends_with("\n\n") {
            ""
        } else if before.ends_with('\n') {
            "\n"
        } else {
            "\n\n"
        };
        let breaks = after.len() - after.trim_start_matches('\n').len();
        let wanted = if after.trim().is_empty() { 1 } else { 2 };
        let below = "\n".repeat(wanted - breaks.min(wanted));
        format!("{above}#{code}{below}")
    }

    fn code(&self, folder: &Path) -> String {
        let mut image = format!("image({}", quoted(&written("", folder, &self.file)));
        let alt = self.alt.trim();
        if !alt.is_empty() {
            image.push_str(", alt: ");
            image.push_str(&quoted(alt));
        }
        let width = self.width.trim();
        if !width.is_empty() {
            image.push_str(", width: ");
            image.push_str(width);
        }
        image.push(')');
        let caption = self.caption.trim();
        if caption.is_empty() {
            return image;
        }
        format!("figure(\n  {image},\n  caption: [{caption}],\n)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn placed(marked: &str, file: &str, image: &PlacedImage) -> String {
        let cursor = marked.find('|').unwrap();
        let text = marked.replacen('|', "", 1);
        let source = image.source(&text, Path::new(file), cursor);
        format!("{}{source}{}", &text[..cursor], &text[cursor..])
    }

    fn cat() -> PlacedImage {
        PlacedImage {
            file: ["images", "cat.png"].iter().collect(),
            ..PlacedImage::default()
        }
    }

    #[test]
    fn an_image_stands_between_blank_lines() {
        for (text, expected) in [
            ("|", "#image(\"images/cat.png\")\n"),
            ("One.|", "One.\n\n#image(\"images/cat.png\")\n"),
            ("One.\n|", "One.\n\n#image(\"images/cat.png\")\n"),
            ("One.\n\n|\n", "One.\n\n#image(\"images/cat.png\")\n"),
            ("One.|\nTwo.", "One.\n\n#image(\"images/cat.png\")\n\nTwo."),
            (
                "One.\n\n|\n\nTwo.",
                "One.\n\n#image(\"images/cat.png\")\n\nTwo.",
            ),
            ("One. |Two.", "One. \n\n#image(\"images/cat.png\")\n\nTwo."),
        ] {
            assert_eq!(placed(text, "main.typ", &cat()), expected, "{text:?}");
        }
    }

    #[test]
    fn the_path_starts_at_the_folder_of_the_open_file() {
        assert_eq!(
            placed("|", "chapters/one.typ", &cat()),
            "#image(\"../images/cat.png\")\n"
        );
    }

    #[test]
    fn a_caption_makes_a_figure_with_the_other_values() {
        let image = PlacedImage {
            alt: " A \"grey\" cat ".to_owned(),
            caption: " The _cat_ ".to_owned(),
            width: "50%".to_owned(),
            ..cat()
        };

        assert_eq!(
            placed("|", "main.typ", &image),
            "#figure(\n  image(\"images/cat.png\", alt: \"A \\\"grey\\\" cat\", width: 50%),\n  \
             caption: [The _cat_],\n)\n"
        );
    }

    #[test]
    fn an_image_in_code_has_no_hash() {
        assert_eq!(
            placed("#figure(|)", "main.typ", &cat()),
            "#figure(image(\"images/cat.png\"))"
        );
        assert!(PlacedImage::is_caption("The *cat*"));
        assert!(!PlacedImage::is_caption("The *cat"));
        assert!(!PlacedImage::is_caption("a ] b"));
    }
}
