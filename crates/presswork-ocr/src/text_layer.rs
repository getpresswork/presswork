use std::sync::Arc;

use hayro_interpret::font::Glyph;
use hayro_interpret::hayro_cmap::BfString;
use hayro_interpret::hayro_syntax::page::Page;
use hayro_interpret::hayro_syntax::{LoadPdfError, Pdf};
use hayro_interpret::{
    BlendMode, ClipPath, Context, Device, GlyphDrawMode, Image, InterpreterCache,
    InterpreterSettings, Paint, PathDrawMode, SoftMask, TransformExt, interpret_page,
};
use kurbo::{Affine, BezPath, Point, Rect};
use presswork_api::PageRange;

use crate::labels::label_ranges;
use crate::reader::{Area, Letter, PageText};

const GLYPH_UNITS: f64 = 1000.0;
const NEW_LINE: f64 = 0.5;
const WORD_GAP: f64 = 0.2;
const SAME_PLACE: f64 = 0.05;
const ASCENT: f64 = 0.8;
const NO_WIDTH: f64 = 0.5;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ReadError {
    #[error("the file is not a PDF file that Presswork can read")]
    Invalid,
    #[error("the PDF file is encrypted")]
    Encrypted,
}

pub(crate) fn open(pdf: impl AsRef<[u8]> + Send + Sync + 'static) -> Result<Pdf, ReadError> {
    Pdf::new(Arc::new(pdf)).map_err(|error| match error {
        LoadPdfError::Decryption(_) => ReadError::Encrypted,
        LoadPdfError::Invalid => ReadError::Invalid,
    })
}

pub fn page_count(pdf: impl AsRef<[u8]> + Send + Sync + 'static) -> Result<u32, ReadError> {
    let pdf = open(pdf)?;
    Ok(u32::try_from(pdf.pages().len()).unwrap_or(u32::MAX))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PdfPages {
    pub texts: Vec<String>,
    pub labels: Vec<PageRange>,
}

pub fn read_pages(pdf: impl AsRef<[u8]> + Send + Sync + 'static) -> Result<PdfPages, ReadError> {
    let pdf = open(pdf)?;
    Ok(PdfPages {
        labels: label_ranges(&pdf),
        texts: texts(&pdf),
    })
}

pub fn text_layer(pdf: impl AsRef<[u8]> + Send + Sync + 'static) -> Result<Vec<String>, ReadError> {
    Ok(texts(&open(pdf)?))
}

pub(crate) fn texts(pdf: &Pdf) -> Vec<String> {
    let cache = InterpreterCache::new();
    pdf.pages()
        .iter()
        .map(|page| read_with(page, &cache).text.trim_end().to_owned())
        .collect()
}

pub(crate) fn read_page<'a>(page: &Page<'a>, cache: &InterpreterCache<'a>) -> PageText {
    let device = read_with(page, cache);
    let is_recognized = 2 * device.invisible > device.letters.len();
    let text = PageText::new(device.text, device.letters);
    if is_recognized {
        text.recognized()
    } else {
        text
    }
}

fn read_with<'a>(page: &Page<'a>, cache: &InterpreterCache<'a>) -> TextDevice {
    let (width, height) = page.render_dimensions();
    let mut context = Context::new(
        page.initial_transform(true).to_kurbo(),
        Rect::new(0.0, 0.0, f64::from(width), f64::from(height)),
        cache,
        page.xref(),
        InterpreterSettings {
            render_annotations: false,
            ..InterpreterSettings::default()
        },
    );
    let mut device = TextDevice::default();
    interpret_page(page, &mut context, &mut device);
    device
}

#[derive(Clone, Copy)]
struct Placed {
    origin: Point,
    end: Point,
    size: f64,
}

impl Placed {
    /// The free space between two letters of a line. The second one can also be on the left, for
    /// example after a cell at the end of a row.
    fn gap_to(self, last: Self) -> f64 {
        (self.origin.x - last.end.x).max(last.origin.x - self.end.x)
    }

    fn area(self) -> Area {
        let width = (self.end.x - self.origin.x).abs();
        let width = if width > 0.0 {
            width
        } else {
            NO_WIDTH * self.size
        };
        Area {
            x: small(self.origin.x.min(self.end.x)),
            y: small(self.origin.y - ASCENT * self.size),
            width: small(width),
            height: small(self.size),
        }
    }
}

#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on a page needs no more than the precision of f32"
)]
fn small(value: f64) -> f32 {
    value as f32
}

#[derive(Default)]
struct TextDevice {
    text: String,
    letters: Vec<Letter>,
    /// The letters that a text recognition put below the picture of a page.
    invisible: usize,
    last: Option<Placed>,
}

impl TextDevice {
    fn add(&mut self, text: &str, placed: Placed) {
        if let Some(last) = self.last {
            let size = placed.size.max(last.size);
            if placed.origin.distance(last.origin) < SAME_PLACE * size && self.text.ends_with(text)
            {
                return;
            }
            if (placed.origin.y - last.origin.y).abs() > NEW_LINE * size {
                self.new_line();
            } else if placed.gap_to(last) > WORD_GAP * size {
                self.space();
            }
        }
        let start = self.text.len();
        self.text.push_str(text);
        if !text.trim().is_empty() {
            self.letters.push(Letter {
                range: start..self.text.len(),
                area: placed.area(),
            });
        }
        self.last = Some(placed);
    }

    fn new_line(&mut self) {
        let kept = self.text.trim_end_matches(' ').len();
        self.text.truncate(kept);
        if !self.text.is_empty() && !self.text.ends_with('\n') {
            self.text.push('\n');
        }
    }

    fn space(&mut self) {
        if !self.text.is_empty() && !self.text.ends_with(char::is_whitespace) {
            self.text.push(' ');
        }
    }
}

impl<'a> Device<'a> for TextDevice {
    fn set_soft_mask(&mut self, _: Option<SoftMask<'a>>) {}

    fn set_blend_mode(&mut self, _: BlendMode) {}

    fn draw_path(&mut self, _: &BezPath, _: Affine, _: &Paint<'a>, _: &PathDrawMode) {}

    fn push_clip_path(&mut self, _: &ClipPath) {}

    fn push_transparency_group(&mut self, _: f32, _: Option<SoftMask<'a>>, _: BlendMode) {}

    fn draw_glyph(
        &mut self,
        glyph: &Glyph<'a>,
        transform: Affine,
        glyph_transform: Affine,
        _: &Paint<'a>,
        mode: &GlyphDrawMode,
    ) {
        let text = match glyph.as_unicode() {
            Some(BfString::Char(character)) => character.to_string(),
            Some(BfString::String(text)) => text,
            None => return,
        };
        if matches!(mode, GlyphDrawMode::Invisible) && !text.trim().is_empty() {
            self.invisible += 1;
        }
        let full = transform * glyph_transform;
        let [_, _, c, d, _, _] = full.as_coeffs();
        let advance = match glyph {
            Glyph::Outline(outline) => outline.advance_width().map_or(0.0, f64::from),
            Glyph::Type3(_) => 0.0,
        };
        self.add(
            &text,
            Placed {
                origin: full * Point::ORIGIN,
                end: full * Point::new(advance, 0.0),
                size: GLYPH_UNITS * c.hypot(d),
            },
        );
    }

    fn draw_image(&mut self, _: Image<'a, '_>, _: Affine) {}

    fn pop_clip_path(&mut self) {}

    fn pop_transparency_group(&mut self) {}
}

#[cfg(test)]
mod tests {
    use presswork_api::LabelStyle;

    use super::*;
    use crate::testing::{lines, pdf, pdf_with_catalog};

    #[test]
    fn each_page_gives_its_text() {
        let file = pdf(&[
            lines(&["Good books start with good paper."]),
            lines(&["The ink must dry."]),
        ]);

        assert_eq!(
            text_layer(file).unwrap(),
            ["Good books start with good paper.", "The ink must dry."]
        );
    }

    #[test]
    fn the_lines_of_a_page_stay_apart() {
        let file = pdf(&[lines(&["Paper and ink", "Weights"])]);

        assert_eq!(text_layer(file).unwrap(), ["Paper and ink\nWeights"]);
    }

    #[test]
    fn a_gap_between_two_words_gives_a_space() {
        let file = pdf(&["BT /F1 12 Tf 72 770 Td [(Good) -300 (paper)] TJ ET".to_owned()]);

        assert_eq!(text_layer(file).unwrap(), ["Good paper"]);
    }

    #[test]
    fn a_text_on_the_left_of_the_text_before_it_starts_a_new_word() {
        let file = pdf(&["BT /F1 12 Tf 200 770 Td (Sheets) Tj -128 0 Td (Paper) Tj ET".to_owned()]);

        assert_eq!(text_layer(file).unwrap(), ["Sheets Paper"]);
    }

    #[test]
    fn letters_from_right_to_left_stay_one_word() {
        let file =
            pdf(&["BT /F1 12 Tf 96 770 Td (a) Tj -6.7 0 Td (b) Tj -6.7 0 Td (c) Tj ET".to_owned()]);

        assert_eq!(text_layer(file).unwrap(), ["abc"]);
    }

    #[test]
    fn a_page_without_text_gives_an_empty_text() {
        let file = pdf(&[String::new(), lines(&["Text."])]);

        assert_eq!(text_layer(file).unwrap(), ["", "Text."]);
    }

    #[test]
    fn filled_and_stroked_text_counts_one_time() {
        let file = pdf(&["BT /F1 12 Tf 2 Tr 72 770 Td (Bold) Tj ET".to_owned()]);

        assert_eq!(text_layer(file).unwrap(), ["Bold"]);
    }

    #[test]
    fn invisible_text_counts() {
        let file = pdf(&["BT /F1 12 Tf 3 Tr 72 770 Td (Scanned page) Tj ET".to_owned()]);

        assert_eq!(text_layer(file).unwrap(), ["Scanned page"]);
    }

    #[test]
    fn a_pdf_file_from_typst_gives_its_words() {
        let words = |text: &str| text.split_whitespace().collect::<Vec<_>>().join(" ");

        let pages = text_layer(include_bytes!("../fixtures/typst.pdf").as_slice()).unwrap();

        assert_eq!(
            pages.iter().map(|page| words(page)).collect::<Vec<_>>(),
            [
                "Paper and ink Good books start with good paper. \
                 The fine grain of the paper gives the page its Größe.",
                "The ink must dry before you fold the sheets.",
            ]
        );
        assert!(pages[0].starts_with("Paper and ink\n"), "{:?}", pages[0]);
    }

    fn range(first_page: u32, style: LabelStyle, prefix: &str, start: u32) -> PageRange {
        PageRange {
            first_page,
            style,
            prefix: prefix.to_owned(),
            start,
        }
    }

    #[test]
    fn the_page_labels_of_the_pdf_file_give_ranges() {
        let file = pdf_with_catalog(
            &vec![String::new(); 5],
            "/PageLabels << /Nums [0 << /S /r >> 2 << /S /D >> 4 << /P (A-) /S /D /St 8 >>] >>",
        );

        let pages = read_pages(file).unwrap();

        assert_eq!(pages.texts.len(), 5);
        assert_eq!(
            pages.labels,
            [
                range(1, LabelStyle::LowerRoman, "", 1),
                range(3, LabelStyle::Arabic, "", 1),
                range(5, LabelStyle::Arabic, "A-", 8),
            ]
        );
    }

    #[test]
    fn a_label_tree_with_kids_gives_all_ranges() {
        let file = pdf_with_catalog(
            &vec![String::new(); 4],
            "/PageLabels << /Kids [<< /Nums [0 << /S /R >>] >> \
             << /Nums [3 << /S /a /St 2 /P <FEFF0041002D> >>] >>] >>",
        );

        assert_eq!(
            read_pages(file).unwrap().labels,
            [
                range(1, LabelStyle::UpperRoman, "", 1),
                range(4, LabelStyle::LowerLetters, "A-", 2),
            ]
        );
    }

    #[test]
    fn a_pdf_file_without_labels_has_no_ranges() {
        let file = pdf(&[lines(&["Text."])]);

        let pages = read_pages(file).unwrap();

        assert_eq!(pages.texts, ["Text."]);
        assert_eq!(pages.labels, []);
    }

    #[test]
    fn the_page_count_includes_pages_without_text() {
        let file = pdf(&[lines(&["One"]), String::new(), lines(&["Three"])]);

        assert_eq!(page_count(file).unwrap(), 3);
        assert_eq!(
            page_count(include_bytes!("../fixtures/typst.pdf").as_slice()).unwrap(),
            2
        );
    }

    #[test]
    fn a_file_that_is_not_a_pdf_file_has_no_page_count() {
        assert!(matches!(
            page_count(b"Good paper".to_vec()),
            Err(ReadError::Invalid)
        ));
    }

    #[test]
    fn a_file_that_is_not_a_pdf_file_is_an_error() {
        assert!(matches!(
            text_layer(b"Good paper".to_vec()),
            Err(ReadError::Invalid)
        ));
    }
}
