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
use crate::paragraphs::{Line, PageParagraphs, paragraphs, starts};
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

    fn middle(self) -> (f32, f32) {
        (self.x + self.width / 2.0, self.y + self.height / 2.0)
    }

    pub(crate) fn joined(self, other: Self) -> Self {
        let (x, y) = (self.x.min(other.x), self.y.min(other.y));
        Self {
            x,
            y,
            width: self.right().max(other.right()) - x,
            height: self.bottom().max(other.bottom()) - y,
        }
    }

    pub(crate) fn shares_line_with(self, other: Self) -> bool {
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

/// Words with more space than this between them, in parts of their height, are in two columns.
const COLUMN_GAP: f32 = 0.9;

/// A word and its place on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub area: Area,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct PageText {
    text: String,
    letters: Vec<Letter>,
    recognized: bool,
}

impl PageText {
    pub(crate) fn new(text: String, letters: Vec<Letter>) -> Self {
        Self {
            text,
            letters,
            recognized: false,
        }
    }

    /// The text comes from the recognition of a picture, so it can have errors.
    pub(crate) fn recognized(self) -> Self {
        Self {
            recognized: true,
            ..self
        }
    }

    /// The same page with different words.
    pub(crate) fn with_text(&self, text: String, letters: Vec<Letter>) -> Self {
        Self {
            text,
            letters,
            recognized: self.recognized,
        }
    }

    pub(crate) fn letters(&self) -> &[Letter] {
        &self.letters
    }

    #[must_use]
    pub fn is_recognized(&self) -> bool {
        self.recognized
    }

    /// The words with their middle in the area, line by line.
    #[must_use]
    pub fn lines_in(&self, area: Area) -> Vec<Vec<Word>> {
        let mut words: Vec<(usize, Word)> = Vec::new();
        for letter in &self.letters {
            let (x, y) = letter.area.middle();
            if area.distance_to(x, y) != (0.0, 0.0) {
                continue;
            }
            let text = &self.text[letter.range.clone()];
            match words.last_mut() {
                Some((end, word)) if *end == letter.range.start => {
                    word.text.push_str(text);
                    word.area = word.area.joined(letter.area);
                    *end = letter.range.end;
                }
                _ => words.push((
                    letter.range.end,
                    Word {
                        text: text.to_owned(),
                        area: letter.area,
                    },
                )),
            }
        }
        let mut words: Vec<Word> = words.into_iter().map(|(_, word)| word).collect();
        words.sort_by(|first, second| first.area.middle().1.total_cmp(&second.area.middle().1));
        let mut lines: Vec<Vec<Word>> = Vec::new();
        for word in words {
            match lines.last_mut() {
                Some(line) if line[0].area.shares_line_with(word.area) => line.push(word),
                _ => lines.push(vec![word]),
            }
        }
        for line in &mut lines {
            line.sort_by(|first, second| first.area.x.total_cmp(&second.area.x));
        }
        lines
    }

    /// The text of the area, with a tab where a column can start.
    #[must_use]
    pub fn columns_in(&self, area: Area) -> String {
        let mut text = String::new();
        for line in self.lines_in(area) {
            let mut last: Option<Area> = None;
            for word in line {
                if let Some(last) = last {
                    let gap = word.area.x - last.right();
                    let is_wide = gap > COLUMN_GAP * last.height.max(word.area.height);
                    text.push(if is_wide { '\t' } else { ' ' });
                }
                text.push_str(&word.text);
                last = Some(word.area);
            }
            text.push('\n');
        }
        text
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
    pub fn selected(&self, from: usize, to: usize) -> &str {
        self.range(from, to)
            .and_then(|range| self.text.get(range))
            .unwrap_or_default()
    }

    /// All text of the page, with its line breaks.
    #[must_use]
    pub fn text(&self) -> &str {
        &self.text
    }

    /// The paragraphs between two letters. Each one has the line breaks of the page.
    #[must_use]
    pub fn selected_paragraphs(&self, from: usize, to: usize) -> Vec<String> {
        let Some(range) = self.range(from, to) else {
            return Vec::new();
        };
        let lines = self.lines();
        let starts = starts(&lines);
        let mut found: Vec<String> = Vec::new();
        for (line, starts) in lines.iter().zip(starts) {
            let inside = line.range.start.max(range.start)..line.range.end.min(range.end);
            let words = self.text.get(inside).unwrap_or_default();
            if words.trim().is_empty() {
                continue;
            }
            match found.last_mut() {
                Some(paragraph) if !starts => {
                    paragraph.push('\n');
                    paragraph.push_str(words);
                }
                _ => found.push(words.to_owned()),
            }
        }
        found
    }

    /// The place of the letters in the text.
    #[must_use]
    pub fn range(&self, from: usize, to: usize) -> Option<Range<usize>> {
        let first = self.letters.get(from.min(to))?;
        let last = self.letters.get(from.max(to))?;
        Some(first.range.start..last.range.end)
    }

    #[must_use]
    pub fn paragraphs(&self) -> PageParagraphs {
        paragraphs(self.lines())
    }

    fn lines(&self) -> Vec<Line> {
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
        lines
            .into_iter()
            .map(|(range, area)| Line {
                text: self.text.get(range.clone()).unwrap_or_default().to_owned(),
                range,
                area,
            })
            .collect()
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

    /// The first and the last letter at a place of the text.
    #[must_use]
    pub fn letters_in(&self, range: Range<usize>) -> Option<(usize, usize)> {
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
            "Good books start with good pa-\nper. Test each sheet."
        );
        assert_eq!(text.selected(last, 0), text.selected(0, last));
        assert_eq!(text.areas(0, last).len(), 2);
        assert_eq!(text.selected(0, 9999), "");
    }

    #[test]
    fn a_selection_has_the_paragraphs_of_the_page() {
        let page = "BT /F1 12 Tf 72 770 Td (A well-) Tj 0 -14 Td (known book has) Tj \
            0 -14 Td (two parts.) Tj 12 -14 Td (The first part is) Tj -12 -14 Td (short.) Tj ET";
        let reader = PdfReader::open(pdf(&[page.to_owned()])).unwrap();
        let text = text_of(&reader, 0);
        let from = text.find("known")[0].0;
        let to = text.find("first")[0].1;

        assert_eq!(
            text.selected_paragraphs(from, to),
            ["known book has\ntwo parts.", "The first"]
        );
        assert_eq!(text.selected_paragraphs(to, from).len(), 2);
        assert_eq!(text.selected_paragraphs(0, 9999), Vec::<String>::new());
    }

    fn table() -> PageText {
        let reader = PdfReader::open(pdf(&["BT /F1 12 Tf 72 770 Td (Title) Tj ET \
             BT /F1 12 Tf 200 700 Td (90) Tj ET BT /F1 12 Tf 200 680 Td (250) Tj ET \
             BT /F1 12 Tf 72 700 Td (Book paper) Tj ET BT /F1 12 Tf 72 680 Td (Cover) Tj ET"
            .to_owned()]))
        .unwrap();
        text_of(&reader, 0)
    }

    #[test]
    fn an_area_gives_its_lines_in_the_order_of_the_page() {
        let area = Area {
            x: 60.0,
            y: 120.0,
            width: 300.0,
            height: 60.0,
        };

        let lines = table().lines_in(area);

        let words: Vec<Vec<&str>> = lines
            .iter()
            .map(|line| line.iter().map(|word| word.text.as_str()).collect())
            .collect();
        assert_eq!(words, [vec!["Book", "paper", "90"], vec!["Cover", "250"]]);
        assert_eq!(table().columns_in(area), "Book paper\t90\nCover\t250\n");
        assert_eq!(table().columns_in(Area::default()), "");
    }

    #[test]
    fn a_file_knows_its_printed_text_from_recognized_text() {
        let page = |mode: u8| format!("BT /F1 12 Tf {mode} Tr 72 770 Td (Scanned page) Tj ET");
        let reader = PdfReader::open(pdf(&[page(0), page(3), String::new()])).unwrap();

        assert!(!text_of(&reader, 0).is_recognized());
        assert!(text_of(&reader, 1).is_recognized());
        assert!(!text_of(&reader, 2).is_recognized());
    }

    #[test]
    fn a_page_gives_its_paragraphs() {
        let found = text_of(&book(), 0).paragraphs();

        assert!(!found.continues);
        assert_eq!(
            found.paragraphs,
            ["Good books start with good pa-\nper. Test each sheet."]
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
        assert_eq!(text.selected(found[0].0, found[0].1), "with\ngood paper");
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
