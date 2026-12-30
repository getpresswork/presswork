//! Compares the table that Claude read with the correct one.

use presswork_api::TableContent;
use presswork_lift::{Check, check, plain};
use presswork_ocr::Word;

#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Score {
    pub(crate) cells: usize,
    pub(crate) right: usize,
    /// The wrong cells that Presswork shows to the person: it marks the cell, or it lists the
    /// words that the table does not have.
    pub(crate) marked: usize,
    /// The wrong cells without a mark. In a scan without recognized text, these are all of them.
    pub(crate) missed: usize,
    pub(crate) wrong: Vec<(String, String)>,
    pub(crate) faults: Vec<&'static str>,
}

impl Score {
    pub(crate) fn correct(content: &TableContent) -> Self {
        let cells = content.rows.iter().map(Vec::len).sum();
        Self {
            cells,
            right: cells,
            ..Self::default()
        }
    }

    pub(crate) fn add(&mut self, other: &Self) {
        self.cells += other.cells;
        self.right += other.right;
        self.marked += other.marked;
        self.missed += other.missed;
    }
}

pub(crate) fn score(correct: &TableContent, read: &TableContent, lines: &[Vec<Word>]) -> Score {
    let mut score = Score::default();
    let doubts = (!lines.is_empty()).then(|| check(read, lines));
    let mut has_other_marks = false;
    for (row, cells) in correct.rows.iter().enumerate() {
        for (column, expected) in cells.iter().enumerate() {
            score.cells += 1;
            let cell = read.rows.get(row).and_then(|row| row.get(column));
            let cell = cell.map_or("", String::as_str);
            let is_listed = |check: &Check| {
                check.has(row, column) || (cell.is_empty() && !check.missing.is_empty())
            };
            if letters(cell) == letters(expected) {
                score.right += 1;
                has_other_marks |= cell.trim() != expected;
                continue;
            }
            score.wrong.push((expected.clone(), cell.to_owned()));
            if doubts.as_ref().is_some_and(is_listed) {
                score.marked += 1;
            } else {
                score.missed += 1;
            }
        }
    }
    let notes = |content: &TableContent| -> Vec<String> {
        content.notes.iter().map(|note| letters(note)).collect()
    };
    let mut merged = read.merged.clone();
    merged.sort_unstable_by_key(|cell| (cell.row, cell.column));
    for (is_wrong, fault) in [
        (has_other_marks, "italic, bold, or raised"),
        (letters(&correct.caption) != letters(&read.caption), "title"),
        (notes(correct) != notes(read), "notes"),
        (correct.rows.len() != read.rows.len(), "number of rows"),
        (
            correct.columns.len() != read.columns.len(),
            "number of columns",
        ),
        (correct.columns != read.columns, "sides"),
        (correct.header_rows != read.header_rows, "header"),
        (correct.merged != merged, "merged cells"),
        (correct.lines != read.lines, "lines"),
        (
            doubts.is_some_and(|check| score.wrong.is_empty() && !check.cells.is_empty()),
            "a mark on a correct cell",
        ),
    ] {
        if is_wrong {
            score.faults.push(fault);
        }
    }
    score
}

fn letters(text: &str) -> String {
    let text = plain(text);
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}
