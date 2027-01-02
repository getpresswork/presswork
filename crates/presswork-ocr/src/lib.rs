mod about;
mod engine;
mod fixes;
mod labels;
mod languages;
mod links;
mod ocrmypdf;
#[cfg(feature = "ocrs")]
mod ocrs_engine;
mod paragraphs;
mod reader;
mod render;
mod text_layer;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use about::{About, about};
pub use engine::{OcrEngine, OcrError, Recognized};
pub use fixes::{Fix, FixedText, fixed};
pub use languages::{languages_for, tesseract_language};
pub use links::{Destination, Entry, Link, Target};
pub use ocrmypdf::OcrMyPdf;
#[cfg(feature = "ocrs")]
pub use ocrs_engine::{DETECTION_MODEL, ModelFile, Ocrs, RECOGNITION_MODEL};
pub use paragraphs::PageParagraphs;
pub use reader::{Area, PageImage, PageText, PdfReader, Word};
pub use text_layer::{PdfPages, ReadError, page_count, read_pages, text_layer};
