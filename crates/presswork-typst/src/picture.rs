use std::path::Path;
use std::sync::Arc;

use crate::compile::compile_beside;
use crate::fonts::Fonts;
use crate::render::{PageImage, page_sizes, render_page};
use crate::world::World;

const MAIN: &str = "presswork-picture.typ";
const MOST_PIXELS_PER_POINT: f32 = 4.0;

/// Draws an image file as Typst shows it. The longer side has at most
/// `side` pixels.
#[must_use]
pub fn draw_picture(fonts: Arc<Fonts>, file: &Path, side: f32) -> Option<PageImage> {
    let folder = file.parent()?;
    let name = file.file_name()?.to_str()?;
    let mut world = World::open(fonts, None, folder.to_path_buf(), Path::new(MAIN));
    let name = name.replace('\\', "\\\\").replace('"', "\\\"");
    world.set_main_text(&format!(
        "#set page(width: auto, height: auto, margin: 0pt, fill: none)\n#image(\"{name}\")"
    ));
    let document = compile_beside(&world).document?;
    let whole = *page_sizes(&document, false).first()?;
    let scale = side / whole.width.max(whole.height).max(1.0);
    render_page(&document, 0, scale.min(MOST_PIXELS_PER_POINT), false)
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;

    const SVG: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40\" height=\"20\">\
                       <rect width=\"40\" height=\"20\" fill=\"#ff0000\"/></svg>";

    fn drawn(name: &str, text: &str, side: f32) -> Option<PageImage> {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        fs::write(&file, text).unwrap();
        draw_picture(Arc::new(Fonts::embedded()), &file, side)
    }

    #[test]
    fn a_picture_has_the_size_that_was_asked_for() {
        let image = drawn("a red square.svg", SVG, 60.0).unwrap();

        assert_eq!((image.width, image.height), (60, 30));
        assert_eq!(image.rgba[..4], [255, 0, 0, 255]);
    }

    /// Windows does not permit such a name.
    #[cfg(unix)]
    #[test]
    fn quotation_marks_in_the_name_do_not_stop_the_picture() {
        assert!(drawn("a \"red\" square.svg", SVG, 60.0).is_some());
    }

    #[test]
    fn a_small_picture_does_not_grow_without_a_limit() {
        let image = drawn("square.svg", SVG, 2_000.0).unwrap();

        assert!(image.width <= 160, "{}", image.width);
    }

    #[test]
    fn a_file_that_is_not_a_picture_gives_nothing() {
        assert!(drawn("notes.png", "Notes", 60.0).is_none());
    }
}
