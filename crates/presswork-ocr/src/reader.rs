use std::cell::LazyCell;
use std::ops::Range;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::{Arc, mpsc};

use hayro::RenderCache;
use hayro::hayro_syntax::Pdf;
use hayro::hayro_syntax::page::Page;
use hayro_interpret::InterpreterCache;
use presswork_api::PageRange;

use crate::labels::label_ranges;
use crate::links::{Destinations, Entry, Link};
use crate::paragraphs::{Line, PageParagraphs, paragraphs};
use crate::render::draw_page;
use crate::text_layer::{ReadError, open, read_page};

const MAX_SIDE: f32 = 4000.0;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Area {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Area {
    fn right(self) -> f32 {
        self.x + self.width
    }

    fn bottom(self) -> f32 {
        self.y + self.height
    }

    fn joined(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }

    fn shares_line_with(self, other: Self) -> bool {
        let shared = self.bottom().min(other.bottom()) - self.y.max(other.y);
        shared > 0.5 * self.height.min(other.height)
    }

    fn distance_to(self, x: f32, y: f32) -> (f32, f32) {
        let outside = |value: f32, start: f32, end: f32| (start - value).max(value - end).max(0.0);
        (
            outside(y, self.y, self.bottom()),
            outside(x, self.x, self.right()),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Letter {
    pub(crate) range: Range<usize>,
    pub(crate) area: Area,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageText {
    text: String,
    letters: Vec<Letter>,
}

impl PageText {
    pub(crate) fn new(text: String, letters: Vec<Letter>) -> Self {
        Self { text, letters }
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.letters.is_empty()
    }

    #[must_use]
    pub fn nearest(&self, x: f32, y: f32) -> Option<usize> {
        let distance = |letter: &Letter| letter.area.distance_to(x, y);
        self.letters
            .iter()
            .enumerate()
            .min_by(|(_, first), (_, second)| {
                let (first, second) = (distance(first), distance(second));
                first
                    .0
                    .total_cmp(&second.0)
                    .then(first.1.total_cmp(&second.1))
            })
            .map(|(index, _)| index)
    }

    #[must_use]
    pub fn word_at(&self, letter: usize) -> Option<(usize, usize)> {
        let at = self.letters.get(letter)?.range.start;
        let start = self.text[..at]
            .rfind(char::is_whitespace)
            .map_or(0, |space| space + 1);
        let end = self.text[at..]
            .find(char::is_whitespace)
            .map_or(self.text.len(), |space| at + space);
        self.letters_in(start..end)
    }

    #[must_use]
    pub fn selected(&self, from: usize, to: usize) -> String {
        let (first, last) = (from.min(to), from.max(to));
        let (Some(first), Some(last)) = (self.letters.get(first), self.letters.get(last)) else {
            return String::new();
        };
        flowing(&self.text[first.range.start..last.range.end])
    }

    #[must_use]
    pub fn paragraphs(&self) -> PageParagraphs {
        let mut lines: Vec<(Range<usize>, Area)> = Vec::new();
        for letter in &self.letters {
            match lines.last_mut() {
                Some((range, area)) if area.shares_line_with(letter.area) => {
                    range.end = letter.range.end;
                    *area = area.joined(letter.area);
                }
                _ => lines.push((letter.range.clone(), letter.area)),
            }
        }
        paragraphs(
            lines
                .into_iter()
                .map(|(range, area)| Line {
                    text: self.text.get(range).unwrap_or_default().to_owned(),
                    area,
                })
                .collect(),
        )
    }

    #[must_use]
    pub fn areas(&self, from: usize, to: usize) -> Vec<Area> {
        let mut lines: Vec<Area> = Vec::new();
        let chosen = self
            .letters
            .get(from.min(to)..=from.max(to))
            .unwrap_or_default();
        for letter in chosen {
            match lines.last_mut() {
                Some(line) if line.shares_line_with(letter.area) => {
                    *line = line.joined(letter.area);
                }
                _ => lines.push(letter.area),
            }
        }
        lines
    }

    #[must_use]
    pub fn find(&self, words: &str) -> Vec<(usize, usize)> {
        let wanted: Vec<char> = folded(words)
            .into_iter()
            .map(|(_, letter)| letter)
            .collect();
        let page = folded(&self.text);
        if wanted.is_empty() {
            return Vec::new();
        }
        let mut found = Vec::new();
        let mut at = 0;
        while let Some(part) = page.get(at..at + wanted.len()) {
            if part.iter().map(|(_, letter)| letter).eq(&wanted) {
                let start = part[0].0;
                let end = part[part.len() - 1].0 + 1;
                found.extend(self.letters_in(start..end));
                at += wanted.len();
            } else {
                at += 1;
            }
        }
        found
    }

    fn letters_in(&self, range: Range<usize>) -> Option<(usize, usize)> {
        let first = self
            .letters
            .partition_point(|letter| letter.range.end <= range.start);
        let after = self
            .letters
            .partition_point(|letter| letter.range.start < range.end);
        (first < after).then(|| (first, after - 1))
    }
}

fn folded(text: &str) -> Vec<(usize, char)> {
    let mut letters: Vec<(usize, char)> = Vec::new();
    for (at, letter) in text.trim().char_indices() {
        let at = at + (text.len() - text.trim_start().len());
        if letter.is_whitespace() {
            if letters.last().is_none_or(|(_, last)| *last != ' ') {
                letters.push((at, ' '));
            }
        } else {
            letters.extend(letter.to_lowercase().map(|small| (at, small)));
        }
    }
    letters
}

pub(crate) fn flowing(text: &str) -> String {
    let mut joined = String::with_capacity(text.len());
    for line in text.lines().map(str::trim).filter(|line| !line.is_empty()) {
        let goes_on = line.starts_with(char::is_lowercase);
        if goes_on && joined.ends_with('-') {
            joined.pop();
        } else if !joined.is_empty() {
            joined.push(' ');
        }
        joined.push_str(line);
    }
    joined
}

#[derive(Clone, PartialEq, Eq)]
pub struct PageImage {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

impl std::fmt::Debug for PageImage {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("PageImage")
            .field("width", &self.width)
            .field("height", &self.height)
            .finish_non_exhaustive()
    }
}

type Answer<T> = Box<dyn FnOnce(T) + Send>;

enum Request {
    Image(usize, f32, Answer<PageImage>),
    Text(usize, Answer<PageText>),
    Links(usize, Answer<Vec<Link>>),
}

#[derive(Debug, Clone)]
pub struct PdfReader {
    requests: mpsc::Sender<Request>,
    sizes: Vec<(f32, f32)>,
    labels: Vec<PageRange>,
    contents: Arc<[Entry]>,
}

impl PdfReader {
    pub fn open(file: Vec<u8>) -> Result<Self, ReadError> {
        let (requests, received) = mpsc::channel();
        let (opened, about) = mpsc::channel();
        std::thread::Builder::new()
            .name("pdf-reader".to_owned())
            .spawn(move || match open(file) {
                Ok(pdf) => {
                    let sizes: Vec<(f32, f32)> =
                        pdf.pages().iter().map(Page::render_dimensions).collect();
                    let contents =
                        catch_unwind(AssertUnwindSafe(|| Destinations::new(&pdf).contents()))
                            .unwrap_or_default();
                    if opened
                        .send(Ok((sizes, label_ranges(&pdf), contents)))
                        .is_ok()
                    {
                        while catch_unwind(AssertUnwindSafe(|| answer(&pdf, &received))).is_err() {}
                    }
                }
                Err(error) => {
                    let _ = opened.send(Err(error));
                }
            })
            .map_err(|_| ReadError::Invalid)?;
        let (sizes, labels, contents) = about.recv().map_err(|_| ReadError::Invalid)??;
        Ok(Self {
            requests,
            sizes,
            labels,
            contents: contents.into(),
        })
    }

    #[must_use]
    pub fn sizes(&self) -> &[(f32, f32)] {
        &self.sizes
    }

    #[must_use]
    pub fn labels(&self) -> &[PageRange] {
        &self.labels
    }

    /// The table of contents of the file.
    #[must_use]
    pub fn contents(&self) -> &[Entry] {
        &self.contents
    }

    pub fn links(&self, page: usize, answer: impl FnOnce(Vec<Link>) + Send + 'static) {
        let _ = self.requests.send(Request::Links(page, Box::new(answer)));
    }

    pub fn image(&self, page: usize, scale: f32, answer: impl FnOnce(PageImage) + Send + 'static) {
        let _ = self
            .requests
            .send(Request::Image(page, scale, Box::new(answer)));
    }

    pub fn text(&self, page: usize, answer: impl FnOnce(PageText) + Send + 'static) {
        let _ = self.requests.send(Request::Text(page, Box::new(answer)));
    }
}

fn answer(pdf: &Pdf, requests: &mpsc::Receiver<Request>) {
    let drawings = RenderCache::new();
    let texts = InterpreterCache::new();
    let destinations = LazyCell::new(|| Destinations::new(pdf));
    while let Ok(request) = requests.recv() {
        match request {
            Request::Image(index, scale, answer) => {
                if let Some(page) = pdf.pages().get(index) {
                    let (width, height) = page.render_dimensions();
                    let scale = scale.min(MAX_SIDE / width.max(height).max(1.0));
                    let pixels = draw_page(page, &drawings, scale);
                    answer(PageImage {
                        width: u32::from(pixels.width()),
                        height: u32::from(pixels.height()),
                        rgba: pixels
                            .data()
                            .iter()
                            .flat_map(|pixel| [pixel.r, pixel.g, pixel.b, pixel.a])
                            .collect(),
                    });
                }
            }
            Request::Text(index, answer) => {
                if let Some(page) = pdf.pages().get(index) {
                    answer(read_page(page, &texts));
                }
            }
            Request::Links(index, answer) => {
                if let Some(page) = pdf.pages().get(index) {
                    answer(destinations.links(page));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{lines, pdf};

    fn text_of(reader: &PdfReader, page: usize) -> PageText {
        let (sender, receiver) = mpsc::channel();
        reader.text(page, move |text| {
            let _ = sender.send(text);
        });
        receiver.recv().unwrap()
    }

    fn image_of(reader: &PdfReader, page: usize, scale: f32) -> Option<PageImage> {
        let (sender, receiver) = mpsc::channel();
        reader.image(page, scale, move |image| {
            let _ = sender.send(image);
        });
        receiver.recv().ok()
    }

    fn book() -> PdfReader {
        PdfReader::open(pdf(&[
            lines(&["Good books start with good pa-", "per. Test each sheet."]),
            lines(&["The ink must dry."]),
        ]))
        .unwrap()
    }

    #[test]
    fn a_file_gives_the_size_of_each_page_and_its_image() {
        let reader = book();

        assert_eq!(reader.sizes(), [(595.0, 842.0), (595.0, 842.0)]);
        let image = image_of(&reader, 0, 0.5).unwrap();
        assert_eq!((image.width, image.height), (297, 421));
        assert_eq!(image.rgba.len(), 297 * 421 * 4);
        assert!(image.rgba.chunks(4).any(|pixel| pixel[0] < 128));
        assert_eq!(image_of(&reader, 9, 1.0), None);
        assert_eq!(text_of(&reader, 1).selected(0, 2), "The");
    }

    #[test]
    fn a_very_large_scale_stays_in_the_limit() {
        let image = image_of(&book(), 0, 100.0).unwrap();

        assert!(image.width.max(image.height) <= 4000);
    }

    #[test]
    fn the_letters_of_a_page_have_their_places() {
        let text = text_of(&book(), 1);

        let first = text.areas(0, 0)[0];
        assert!((first.x - 72.0).abs() < 1.0, "{first:?}");
        assert!(first.y > 55.0 && first.bottom() < 80.0, "{first:?}");
        assert_eq!(text.nearest(first.x + 1.0, first.y + 1.0), Some(0));
        assert_eq!(text.nearest(0.0, 0.0), Some(0));
        let line = text.areas(0, 9);
        assert_eq!(line.len(), 1);
        assert!(line[0].width > first.width);
    }

    #[test]
    fn a_selection_joins_its_lines() {
        let text = text_of(&book(), 0);
        let last = text.nearest(595.0, 842.0).unwrap();

        assert_eq!(
            text.selected(0, last),
            "Good books start with good paper. Test each sheet."
        );
        assert_eq!(text.selected(last, 0), text.selected(0, last));
        assert_eq!(text.areas(0, last).len(), 2);
        assert_eq!(text.selected(0, 9999), "");
    }

    #[test]
    fn a_page_gives_its_paragraphs() {
        let found = text_of(&book(), 0).paragraphs();

        assert!(!found.continues);
        assert_eq!(
            found.paragraphs,
            ["Good books start with good paper. Test each sheet."]
        );
    }

    #[test]
    fn a_search_ignores_the_case_and_the_line_breaks() {
        let reader = PdfReader::open(pdf(&[lines(&[
            "Good books start with",
            "good paper. GOOD PAPER lasts.",
        ])]))
        .unwrap();
        let text = text_of(&reader, 0);

        let found = text.find("with good  Paper");
        assert_eq!(found.len(), 1);
        assert_eq!(text.selected(found[0].0, found[0].1), "with good paper");
        assert_eq!(text.find("good paper").len(), 2);
        assert_eq!(text.find("ink").len(), 0);
        assert_eq!(text.find("  ").len(), 0);
    }

    #[test]
    fn a_letter_gives_its_word() {
        let text = text_of(&book(), 1);
        let ink = text.find("ink")[0];

        let word = text.word_at(ink.0 + 1).unwrap();

        assert_eq!(text.selected(word.0, word.1), "ink");
        assert_eq!(text.word_at(9999), None);
    }

    #[test]
    fn a_page_that_fails_does_not_stop_the_reader() {
        let reader = book();

        reader.text(0, |_| panic!("a bad page"));

        assert_eq!(text_of(&reader, 1).selected(0, 2), "The");
    }

    #[test]
    fn a_file_that_is_not_a_pdf_file_does_not_open() {
        assert_eq!(
            PdfReader::open(b"text".to_vec()).unwrap_err(),
            ReadError::Invalid
        );
    }
}
