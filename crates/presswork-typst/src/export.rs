use std::num::NonZeroUsize;

use typst::diag::SourceDiagnostic;
use typst::foundations::Datetime;
use typst::layout::PageRanges;
use typst::utils::Scalar;
use typst_layout::PagedDocument;
use typst_pdf::{PdfOptions, PdfStandard, PdfStandards, Timestamp};
use typst_render::RenderOptions;

use crate::icc::PrintProfile;
use crate::ide::Analysis;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Format {
    #[default]
    Pdf,
    Png,
    Svg,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ExportSettings {
    pub format: Format,
    pub standards: Vec<String>,
    pub print_profile: Option<PrintProfile>,
    pub pixel_per_pt: f32,
    pub date: Option<Datetime>,
    /// The indexes of the pages to export to a PDF file. `None` exports all pages.
    pub pages: Option<Vec<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ExportError {
    #[error("the PDF standard {0} is not known")]
    UnknownStandard(String),
    #[error("{0}")]
    Standards(String),
    #[error("the ICC profile {0} is not correct")]
    PrintProfile(String),
    #[error("{}", .0.join("; "))]
    Failed(Vec<String>),
    #[error("a page image did not encode: {0}")]
    Encode(String),
    #[error("the document has errors, so it has no pages")]
    NoPages,
}

impl Analysis {
    pub fn export(&self, settings: &ExportSettings) -> Result<Vec<Vec<u8>>, ExportError> {
        export(self.document().ok_or(ExportError::NoPages)?, settings)
    }
}

pub fn export(
    document: &PagedDocument,
    settings: &ExportSettings,
) -> Result<Vec<Vec<u8>>, ExportError> {
    match settings.format {
        Format::Pdf => {
            let list = settings
                .standards
                .iter()
                .map(|name| {
                    standard(name).ok_or_else(|| ExportError::UnknownStandard(name.clone()))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut standards = PdfStandards::new(&list)
                .map_err(|error| ExportError::Standards(error.message().to_string()))?;
            if let Some(PrintProfile { name, data }) = &settings.print_profile {
                standards = standards
                    .with_print_condition(name, data)
                    .ok_or_else(|| ExportError::PrintProfile(name.clone()))?;
            }
            let options = PdfOptions {
                standards,
                timestamp: settings.date.map(Timestamp::new_utc),
                // A part of the pages cannot have the structure of the document.
                tagged: settings.pages.is_none() && !list.contains(&PdfStandard::X_4),
                page_ranges: settings.pages.as_deref().map(page_ranges),
                ..PdfOptions::default()
            };
            typst_pdf::pdf(document, &options)
                .map(|bytes| vec![bytes])
                .map_err(|problems| ExportError::Failed(problems.iter().map(with_hints).collect()))
        }
        Format::Png => {
            let options = RenderOptions {
                pixel_per_pt: Scalar::new(f64::from(settings.pixel_per_pt)),
                render_bleed: false,
            };
            document
                .pages()
                .iter()
                .map(|page| {
                    typst_render::render(page, &options)
                        .encode_png()
                        .map_err(|error| ExportError::Encode(error.to_string()))
                })
                .collect()
        }
        Format::Svg => Ok(document
            .pages()
            .iter()
            .map(|page| typst_svg::svg(page, &typst_svg::SvgOptions::default()).into_bytes())
            .collect()),
    }
}

fn page_ranges(pages: &[usize]) -> PageRanges {
    let number = |index: usize| NonZeroUsize::MIN.saturating_add(index);
    PageRanges::new(
        pages
            .iter()
            .map(|index| Some(number(*index))..=Some(number(*index)))
            .collect(),
    )
}

/// `true` if the standard needs the structure of the document in the file.
#[must_use]
pub fn needs_structure(standard: &str) -> bool {
    matches!(standard, "a-1a" | "a-2a" | "a-3a" | "ua-1")
}

fn standard(name: &str) -> Option<PdfStandard> {
    Some(match name {
        "1.4" => PdfStandard::V_1_4,
        "1.5" => PdfStandard::V_1_5,
        "1.6" => PdfStandard::V_1_6,
        "1.7" => PdfStandard::V_1_7,
        "2.0" => PdfStandard::V_2_0,
        "a-1b" => PdfStandard::A_1b,
        "a-1a" => PdfStandard::A_1a,
        "a-2b" => PdfStandard::A_2b,
        "a-2u" => PdfStandard::A_2u,
        "a-2a" => PdfStandard::A_2a,
        "a-3b" => PdfStandard::A_3b,
        "a-3u" => PdfStandard::A_3u,
        "a-3a" => PdfStandard::A_3a,
        "a-4" => PdfStandard::A_4,
        "a-4f" => PdfStandard::A_4f,
        "a-4e" => PdfStandard::A_4e,
        "ua-1" => PdfStandard::Ua_1,
        "x-4" => PdfStandard::X_4,
        _ => return None,
    })
}

fn with_hints(problem: &SourceDiagnostic) -> String {
    let hints: Vec<&str> = problem.hints.iter().map(|hint| hint.v.as_str()).collect();
    if hints.is_empty() {
        problem.message.to_string()
    } else {
        format!("{} ({})", problem.message, hints.join("; "))
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use typst::foundations::Datetime;

    use super::*;
    use crate::compile::compile;
    use crate::fonts::Fonts;
    use crate::world::World;

    fn document(text: &str) -> PagedDocument {
        let today = Datetime::from_ymd(2026, 11, 20).unwrap();
        let mut world = World::new(Arc::new(Fonts::embedded()), Some(today));
        world.set_main_text(text);
        compile(&world).document.unwrap()
    }

    fn settings(format: Format, standards: &[&str]) -> ExportSettings {
        ExportSettings {
            format,
            standards: standards.iter().map(|name| (*name).to_owned()).collect(),
            print_profile: None,
            pages: None,
            pixel_per_pt: 1.0,
            date: Datetime::from_ymd_hms(2026, 11, 20, 12, 0, 0),
        }
    }

    const TWO_PAGES: &str = "One.\n#pagebreak()\nTwo.";

    #[test]
    fn a_pdf_export_gives_one_pdf_file() {
        let files = export(&document(TWO_PAGES), &settings(Format::Pdf, &[])).unwrap();

        assert_eq!(files.len(), 1);
        assert!(files[0].starts_with(b"%PDF-"));
    }

    #[test]
    fn a_png_export_gives_one_image_for_each_page() {
        let files = export(&document(TWO_PAGES), &settings(Format::Png, &[])).unwrap();

        assert_eq!(files.len(), 2);
        assert!(files.iter().all(|file| file.starts_with(b"\x89PNG")));
    }

    #[test]
    fn an_svg_export_gives_one_drawing_for_each_page() {
        let files = export(&document(TWO_PAGES), &settings(Format::Svg, &[])).unwrap();

        assert_eq!(files.len(), 2);
        assert!(files.iter().all(|file| file.starts_with(b"<svg")));
    }

    #[test]
    fn a_pdf_a_export_tells_its_standard() {
        let files = export(
            &document("#set document(title: [Book])\nText."),
            &settings(Format::Pdf, &["a-2b"]),
        )
        .unwrap();

        let text = String::from_utf8_lossy(&files[0]);
        assert!(text.contains("pdfaid"), "no PDF/A identification");
    }

    fn print_settings() -> ExportSettings {
        let data = crate::icc::tests::profile(*b"prtr", *b"CMYK", "Test Coated");
        ExportSettings {
            print_profile: Some(PrintProfile {
                name: "Test Coated".to_owned(),
                data,
            }),
            ..settings(Format::Pdf, &["x-4"])
        }
    }

    fn print_file(text: &str) -> String {
        let text = format!("#set document(title: [Book])\n{text}");
        let files = export(&document(&text), &print_settings()).unwrap();
        String::from_utf8_lossy(&files[0]).into_owned()
    }

    #[test]
    fn a_file_for_a_printer_tells_its_standard_and_its_process() {
        let pdf = print_file("Text.");

        assert!(pdf.starts_with("%PDF-1.6"));
        for part in [
            "<pdfxid:GTS_PDFXVersion>PDF/X-4</pdfxid:GTS_PDFXVersion>",
            "/GTS_PDFX",
            "(Test Coated)",
            "/Trapped/False",
        ] {
            assert!(pdf.contains(part), "{part} is missing");
        }
    }

    #[test]
    fn each_page_for_a_printer_has_a_trim_box() {
        let pdf = print_file("One.\n#pagebreak()\n#set page(bleed: 3mm)\nTwo.");

        assert_eq!(pdf.matches("/TrimBox").count(), 2);
    }

    #[test]
    fn a_file_for_a_printer_has_no_links() {
        let text = "= Start <start>\n#link(\"https://example.com\")[Page] and @start.\n#set heading(numbering: \"1.\")";
        let screen = export(
            &document(&format!("#set heading(numbering: \"1.\")\n{text}")),
            &settings(Format::Pdf, &[]),
        )
        .unwrap();
        let print = print_file(&format!("#set heading(numbering: \"1.\")\n{text}"));

        assert!(String::from_utf8_lossy(&screen[0]).contains("/Annots"));
        assert!(!print.contains("/Annots"));
    }

    #[test]
    fn a_file_for_a_printer_needs_a_print_profile() {
        let result = export(
            &document("#set document(title: [Book])\nText."),
            &settings(Format::Pdf, &["x-4"]),
        );

        let problem = "PDF/X-4 error: missing ICC profile of the printer".to_owned();
        assert_eq!(result, Err(ExportError::Failed(vec![problem])));
    }

    #[test]
    fn an_error_of_an_export_tells_how_to_correct_the_document() {
        let result = export(&document("Text."), &print_settings());

        let problem = "PDF/X-4 error: missing document title \
            (set the title with `set document(title: [...])`)";
        assert_eq!(result, Err(ExportError::Failed(vec![problem.to_owned()])));
    }

    #[test]
    fn a_print_profile_that_is_not_correct_gives_an_error() {
        let wrong = ExportSettings {
            print_profile: Some(PrintProfile {
                name: "Wrong".to_owned(),
                data: b"text".to_vec(),
            }),
            ..print_settings()
        };

        let result = export(&document("Text."), &wrong);

        assert_eq!(result, Err(ExportError::PrintProfile("Wrong".to_owned())));
    }

    #[test]
    fn a_file_for_a_printer_is_not_an_archive_file() {
        let result = export(&document("Text."), &settings(Format::Pdf, &["x-4", "a-2b"]));

        assert!(
            matches!(result, Err(ExportError::Standards(_))),
            "{result:?}"
        );
    }

    #[test]
    fn standards_that_do_not_agree_give_an_error() {
        let result = export(
            &document("Text."),
            &settings(Format::Pdf, &["a-2b", "a-3b"]),
        );

        assert!(
            matches!(result, Err(ExportError::Standards(_))),
            "{result:?}"
        );
    }

    #[test]
    fn an_unknown_standard_gives_an_error() {
        let result = export(&document("Text."), &settings(Format::Pdf, &["x-9"]));

        assert_eq!(result, Err(ExportError::UnknownStandard("x-9".to_owned())));
    }

    fn analysis(text: &str) -> crate::Analysis {
        let today = Datetime::from_ymd(2026, 11, 20);
        let world = std::sync::Mutex::new(World::new(Arc::new(Fonts::embedded()), today));
        crate::job::analyze(&world, text).analysis.unwrap()
    }

    #[test]
    fn a_compilation_exports_its_pages() {
        let files = analysis(TWO_PAGES)
            .export(&settings(Format::Svg, &[]))
            .unwrap();

        assert_eq!(files.len(), 2);
    }

    #[test]
    fn a_compilation_with_errors_has_no_pages_to_export() {
        let result = analysis("#let").export(&settings(Format::Pdf, &[]));

        assert_eq!(result, Err(ExportError::NoPages));
    }

    #[test]
    fn a_document_that_breaks_its_standard_gives_the_problems() {
        let result = export(&document("Text."), &settings(Format::Pdf, &["ua-1"]));

        assert!(
            matches!(&result, Err(ExportError::Failed(problems)) if !problems.is_empty()),
            "{result:?}"
        );
    }
}
