use std::ops::Range;

use crate::reader::Area;

const SMALLEST_INDENT: f32 = 0.5;
const LARGEST_GAP: f32 = 1.45;
const SIZE_CHANGE: f32 = 0.2;
const LONGEST_NUMBER: usize = 6;

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PageParagraphs {
    pub continues: bool,
    /// Each paragraph has the line breaks of the page.
    pub paragraphs: Vec<String>,
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Line {
    pub(crate) range: Range<usize>,
    pub(crate) text: String,
    pub(crate) area: Area,
}

pub(crate) fn paragraphs(mut lines: Vec<Line>) -> PageParagraphs {
    lines.retain(|line| !line.text.trim().is_empty());
    if lines.last().is_some_and(|line| is_page_number(&line.text)) {
        lines.pop();
    }
    if lines.first().is_some_and(|line| is_page_number(&line.text)) {
        lines.remove(0);
    }
    let Some(first) = lines.first() else {
        return PageParagraphs::default();
    };
    let (left, size) = (left(&lines), size(&lines));
    let is_indented = |line: &Line| line.area.x - left > SMALLEST_INDENT * size;
    let has_indents = lines.iter().skip(1).any(is_indented);
    let continues = first.text.trim().starts_with(char::is_lowercase)
        || (has_indents && !is_indented(first) && is_near(first.area.height, size));

    let mut found: Vec<String> = Vec::new();
    for (line, starts) in lines.iter().zip(starts(&lines)) {
        match found.last_mut() {
            Some(paragraph) if !starts => {
                paragraph.push('\n');
                paragraph.push_str(&line.text);
            }
            _ => found.push(line.text.clone()),
        }
    }
    PageParagraphs {
        continues,
        paragraphs: found,
    }
}

/// The lines that start a paragraph, from their places on the page.
pub(crate) fn starts(lines: &[Line]) -> Vec<bool> {
    let (left, size) = (left(lines), size(lines));
    let gap = middle(
        lines
            .windows(2)
            .map(|pair| pair[1].area.y - pair[0].area.y)
            .filter(|gap| *gap > 0.0)
            .collect(),
    );
    let differs = |above: &Line, line: &Line| {
        line.area.x - left > SMALLEST_INDENT * size
            || line.area.y - above.area.y > LARGEST_GAP * gap
            || !is_near(line.area.height, above.area.height)
    };
    (0..lines.len())
        .map(|place| {
            place
                .checked_sub(1)
                .is_none_or(|above| differs(&lines[above], &lines[place]))
        })
        .collect()
}

fn left(lines: &[Line]) -> f32 {
    middle(lines.iter().map(|line| line.area.x).collect())
}

fn size(lines: &[Line]) -> f32 {
    middle(lines.iter().map(|line| line.area.height).collect())
}

fn is_near(one: f32, other: f32) -> bool {
    (one - other).abs() <= SIZE_CHANGE * other
}

fn is_page_number(text: &str) -> bool {
    let text = text.trim().trim_matches(['-', '–', '—', '[', ']', ' ']);
    let is_roman = |character: char| "ivxlc".contains(character.to_ascii_lowercase());
    !text.is_empty()
        && text.len() <= LONGEST_NUMBER
        && (text.chars().all(|character| character.is_ascii_digit()) || text.chars().all(is_roman))
}

fn middle(mut values: Vec<f32>) -> f32 {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(text: &str, x: f32, y: f32) -> Line {
        Line {
            range: 0..text.len(),
            text: text.to_owned(),
            area: Area {
                x,
                y,
                width: 300.0,
                height: 10.0,
            },
        }
    }

    fn page(lines: &[(&str, f32, f32)]) -> PageParagraphs {
        paragraphs(
            lines
                .iter()
                .map(|(text, x, y)| line(text, *x, *y))
                .collect(),
        )
    }

    #[test]
    fn an_indent_starts_a_paragraph() {
        let found = page(&[
            ("goes on from the page before.", 50.0, 50.0),
            ("Good books start with good pa-", 62.0, 64.0),
            ("per, and the ink follows", 50.0, 78.0),
            ("the grain.", 50.0, 92.0),
            ("Black ink is not one color.", 62.0, 106.0),
        ]);

        assert!(found.continues);
        assert_eq!(
            found.paragraphs,
            [
                "goes on from the page before.",
                "Good books start with good pa-\nper, and the ink follows\nthe grain.",
                "Black ink is not one color.",
            ]
        );
    }

    #[test]
    fn a_space_between_lines_starts_a_paragraph() {
        let found = page(&[
            ("One line", 50.0, 50.0),
            ("and its end.", 50.0, 64.0),
            ("A new paragraph", 50.0, 88.0),
            ("with two lines.", 50.0, 102.0),
        ]);

        assert!(!found.continues);
        assert_eq!(
            found.paragraphs,
            ["One line\nand its end.", "A new paragraph\nwith two lines."]
        );
    }

    #[test]
    fn a_heading_with_large_letters_stands_alone() {
        let mut heading = line("On paper", 50.0, 40.0);
        heading.area.height = 16.0;
        let found = paragraphs(vec![
            heading,
            line("Good books start", 50.0, 60.0),
            line("with good paper.", 50.0, 74.0),
        ]);

        assert_eq!(
            found.paragraphs,
            ["On paper", "Good books start\nwith good paper."]
        );
    }

    #[test]
    fn the_number_of_the_page_is_not_text() {
        let found = page(&[
            ("xii", 180.0, 20.0),
            ("Text of the page.", 50.0, 50.0),
            ("– 12 –", 180.0, 600.0),
        ]);
        assert_eq!(found.paragraphs, ["Text of the page."]);
        assert!(!is_page_number("1984 was a year"));
        assert!(!is_page_number("civilization"));

        assert_eq!(page(&[("7", 1.0, 1.0)]), PageParagraphs::default());
        assert_eq!(page(&[]), PageParagraphs::default());
    }

    #[test]
    fn a_page_with_indents_continues_when_its_first_line_has_none() {
        let found = page(&[
            ("Darwin wrote this sentence", 50.0, 50.0),
            ("on two lines.", 50.0, 64.0),
            ("Then he started again.", 62.0, 78.0),
        ]);

        assert!(found.continues);
        assert_eq!(found.paragraphs.len(), 2);
    }
}
