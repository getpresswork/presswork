use presswork_api::TableContent;
use presswork_ocr::{Area, Word};
use unicode_normalization::UnicodeNormalization;

use crate::marks::plain;

const UNREADABLE: &str = "[?]";
/// The share of the height of a line by which a cell can be above the cell before it.
const TOLERANCE: f32 = 0.5;

/// The differences between a table and the words of its page.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Check {
    /// The cells, as row and column, that a person must compare with the original.
    pub cells: Vec<(usize, usize)>,
    /// Whether the caption and the notes are as on the page.
    pub caption: bool,
    pub notes: bool,
    /// The words of the page that the table does not have, line by line.
    pub missing: Vec<String>,
}

impl Check {
    #[must_use]
    pub fn is_correct(&self) -> bool {
        self.cells.is_empty() && self.caption && self.notes && self.missing.is_empty()
    }

    #[must_use]
    pub fn has(&self, row: usize, column: usize) -> bool {
        self.cells.contains(&(row, column))
    }
}

/// Finds each text of the table in the words of the page, which come line by line.
///
/// A cell is in doubt if the page does not have its words, or if it has them in a different
/// place. The check needs no server and does not trust the table.
#[must_use]
pub fn check(content: &TableContent, lines: &[Vec<Word>]) -> Check {
    let mut page = Page::new(lines);
    let mut places: Vec<Vec<Option<Area>>> = Vec::new();
    let mut cells = Vec::new();
    let caption = page.take(&content.caption);
    page.forget_number(&content.caption);
    for (row, texts) in content.rows.iter().enumerate() {
        let mut found = Vec::new();
        for (column, text) in texts.iter().enumerate() {
            let place = page.take(text);
            if place.is_none() {
                cells.push((row, column));
            }
            found.push(place.filter(|_| !text.trim().is_empty()));
        }
        places.push(found);
    }
    let notes: Vec<bool> = content
        .notes
        .iter()
        .map(|note| page.take(note).is_some())
        .collect();
    cells.extend(moved(&places));
    cells.sort_unstable();
    cells.dedup();
    Check {
        cells,
        caption: caption.is_some(),
        notes: notes.into_iter().all(|note| note),
        missing: page.rest(),
    }
}

/// The cells that are not below the cell above them, or not after the cell before them.
fn moved(places: &[Vec<Option<Area>>]) -> Vec<(usize, usize)> {
    let mut moved = Vec::new();
    for (row, areas) in places.iter().enumerate() {
        let mut before: Option<(usize, Area)> = None;
        for (column, area) in areas.iter().enumerate() {
            let Some(area) = *area else {
                continue;
            };
            if let Some((last, other)) = before
                && middle(area).0 <= middle(other).0
            {
                moved.extend([(row, last), (row, column)]);
            }
            before = Some((column, area));
        }
    }
    let width = places.iter().map(Vec::len).max().unwrap_or(0);
    for column in 0..width {
        let mut above: Option<(usize, Area)> = None;
        for (row, areas) in places.iter().enumerate() {
            let Some(area) = areas.get(column).copied().flatten() else {
                continue;
            };
            if let Some((last, other)) = above
                && middle(area).1 <= middle(other).1 + TOLERANCE * other.height.min(area.height)
            {
                moved.extend([(last, column), (row, column)]);
            }
            above = Some((row, area));
        }
    }
    moved
}

fn middle(area: Area) -> (f32, f32) {
    (area.x + area.width / 2.0, area.y + area.height / 2.0)
}

struct Placed {
    text: String,
    area: Area,
    used: bool,
}

struct Page {
    lines: Vec<Vec<Placed>>,
}

impl Page {
    fn new(lines: &[Vec<Word>]) -> Self {
        let placed = |word: &Word| Placed {
            text: normal(&word.text),
            area: word.area,
            used: false,
        };
        let lines = lines
            .iter()
            .map(|line| line.iter().map(placed).collect())
            .collect();
        Self { lines }
    }

    /// Finds the text in words that no other text uses, and gives its place. An empty text is
    /// always correct.
    fn take(&mut self, text: &str) -> Option<Area> {
        if text.contains(UNREADABLE) {
            return None;
        }
        let text = normal(&plain(text));
        let words: Vec<&str> = text.split_whitespace().collect();
        if words.is_empty() {
            return Some(Area::default());
        }
        if let Some(area) = self.take_run(&words.concat()) {
            return Some(area);
        }
        // A cell with more than one line has its words in more than one place.
        let mut place: Option<Area> = None;
        for word in words {
            let found = self.take_run(word).or_else(|| self.take_divided(word))?;
            place = Some(place.map_or(found, |place| around(place, found)));
        }
        place
    }

    /// Uses the first run of whole words in one line that has these characters.
    fn take_run(&mut self, characters: &str) -> Option<Area> {
        for line in &mut self.lines {
            for start in 0..line.len() {
                let mut rest = characters;
                let mut end = start;
                while let Some(word) = line.get(end).filter(|word| !word.used)
                    && let Some(after) = rest.strip_prefix(word.text.as_str())
                {
                    end += 1;
                    rest = after;
                    if rest.is_empty() {
                        break;
                    }
                }
                if rest.is_empty() {
                    return Some(take_all(&mut line[start..end]));
                }
            }
        }
        None
    }

    /// Uses a word that a hyphen divides at the end of a line.
    fn take_divided(&mut self, word: &str) -> Option<Area> {
        for line in 0..self.lines.len() {
            for start in 0..self.lines[line].len() {
                let first = &self.lines[line][start];
                let Some(part) = first.text.strip_suffix('-').filter(|_| !first.used) else {
                    continue;
                };
                let Some(rest) = word.strip_prefix(part).filter(|_| !part.is_empty()) else {
                    continue;
                };
                let rest = rest.strip_prefix('-').unwrap_or(rest);
                let next = (line + 1..self.lines.len()).find_map(|next| {
                    let is_rest = |word: &Placed| !word.used && word.text == rest;
                    let at = self.lines[next].iter().position(is_rest)?;
                    Some((next, at))
                });
                let Some((next, at)) = next else {
                    continue;
                };
                let first = take_all(&mut self.lines[line][start..=start]);
                let second = take_all(&mut self.lines[next][at..=at]);
                return Some(around(first, second));
            }
        }
        None
    }

    /// The caption comes without its number, such as "Table 3." before it.
    fn forget_number(&mut self, caption: &str) {
        if caption.trim().is_empty() {
            return;
        }
        let line = self.lines.iter_mut().find(|line| {
            let first_used = line.iter().position(|word| word.used);
            first_used.is_some_and(|at| at <= 3)
        });
        for word in line.into_iter().flatten().take_while(|word| !word.used) {
            word.used = true;
        }
    }

    /// The words that no text uses, without rows of dots and lines.
    fn rest(&self) -> Vec<String> {
        let is_word = |word: &&Placed| !word.used && word.text.contains(char::is_alphanumeric);
        self.lines
            .iter()
            .map(|line| {
                let words = line.iter().filter(is_word);
                let words: Vec<&str> = words.map(|word| word.text.as_str()).collect();
                words.join(" ")
            })
            .filter(|line| !line.is_empty())
            .collect()
    }
}

fn take_all(words: &mut [Placed]) -> Area {
    let mut area: Option<Area> = None;
    for word in words {
        word.used = true;
        area = Some(area.map_or(word.area, |area| around(area, word.area)));
    }
    area.unwrap_or_default()
}

fn around(one: Area, two: Area) -> Area {
    let (x, y) = (one.x.min(two.x), one.y.min(two.y));
    let right = (one.x + one.width).max(two.x + two.width);
    let bottom = (one.y + one.height).max(two.y + two.height);
    Area {
        x,
        y,
        width: right - x,
        height: bottom - y,
    }
}

/// The same characters in the same form: ligatures, raised figures, dashes, and quotation marks
/// have more than one.
fn normal(text: &str) -> String {
    text.nfkc()
        .filter_map(|character| match character {
            '\u{ad}' | '\u{200b}' | '\u{feff}' => None,
            '‐' | '‑' | '‒' | '–' | '—' | '―' | '−' => Some('-'),
            '‘' | '’' | '‚' | '‛' | '′' | '`' => Some('\''),
            '“' | '”' | '„' | '‟' | '″' | '«' | '»' => Some('"'),
            character => Some(character),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words of a page, each with the place of its first letter.
    fn page(lines: &[&[(&str, f32)]]) -> Vec<Vec<Word>> {
        let mut top = 0.0;
        lines
            .iter()
            .map(|line| {
                top += 12.0;
                line.iter()
                    .map(|&(text, x)| Word {
                        text: text.to_owned(),
                        area: Area {
                            x,
                            y: top,
                            width: 5.0,
                            height: 10.0,
                        },
                    })
                    .collect()
            })
            .collect()
    }

    fn table(rows: &[&[&str]]) -> TableContent {
        TableContent {
            rows: rows
                .iter()
                .map(|row| row.iter().map(|&text| text.to_owned()).collect())
                .collect(),
            ..TableContent::default()
        }
    }

    fn weights() -> Vec<Vec<Word>> {
        page(&[
            &[
                ("Table", 0.0),
                ("3.", 20.0),
                ("Paper", 40.0),
                ("weights", 60.0),
            ],
            &[("Use", 0.0), ("g/m2", 50.0), ("Feel", 80.0)],
            &[("Text", 0.0), ("....", 20.0), ("90", 50.0), ("soft", 80.0)],
            &[
                ("Cover", 0.0),
                ("....", 20.0),
                ("250", 50.0),
                ("firm", 80.0),
            ],
            &[("a)", 0.0), ("At", 10.0), ("20", 20.0), ("°C", 30.0)],
        ])
    }

    fn read() -> TableContent {
        TableContent {
            caption: "Paper weights".to_owned(),
            notes: vec!["<sup>a)</sup> At 20 °C".to_owned()],
            ..table(&[
                &["Use", "g/m<sup>2</sup>", "Feel"],
                &["Text", "90", "soft"],
                &["<i>Cover</i>", "250", "firm"],
            ])
        }
    }

    #[test]
    fn a_table_with_the_words_of_its_page_is_correct() {
        let check = check(&read(), &weights());

        assert!(check.is_correct(), "{check:?}");
    }

    #[test]
    fn a_wrong_word_and_a_word_that_is_not_readable_are_in_doubt() {
        let mut content = read();
        content.rows[1][1] = "9".to_owned();
        content.rows[2][2] = "f[?]rm".to_owned();
        content.caption = "Paper weight".to_owned();
        content.notes = Vec::new();

        let check = check(&content, &weights());

        assert_eq!(check.cells, [(1, 1), (2, 2)]);
        assert!(check.has(1, 1) && !check.has(1, 0));
        assert!(!check.caption && check.notes);
        assert_eq!(check.missing, ["weights", "90", "firm", "a) At 20 °C"]);
    }

    #[test]
    fn a_row_that_is_not_in_the_table_is_missing() {
        let mut content = read();
        content.rows.remove(1);

        let check = check(&content, &weights());

        assert_eq!(check.cells, []);
        assert_eq!(check.missing, ["Text 90 soft"]);
    }

    #[test]
    fn cells_in_the_wrong_row_or_column_are_in_doubt() {
        let mut content = read();
        content.rows[1][1] = "250".to_owned();
        content.rows[2][1] = "90".to_owned();
        assert_eq!(check(&content, &weights()).cells, [(1, 1), (2, 1)]);

        let mut content = read();
        content.rows[1].swap(1, 2);
        let cells = check(&content, &weights()).cells;
        assert!(
            cells.contains(&(1, 1)) && cells.contains(&(1, 2)),
            "{cells:?}"
        );
    }

    #[test]
    fn equal_values_in_more_cells_need_as_many_words() {
        let page = page(&[
            &[("A", 0.0), ("5", 50.0), ("5", 80.0)],
            &[("B", 0.0), ("5", 80.0)],
        ]);

        let right = check(&table(&[&["A", "5", "5"], &["B", "", "5"]]), &page);
        let wrong = check(&table(&[&["A", "5", "5"], &["B", "5", "5"]]), &page);

        assert!(right.is_correct(), "{right:?}");
        assert_eq!(wrong.cells, [(1, 2)]);
    }

    #[test]
    fn a_cell_can_have_more_lines_and_a_divided_word() {
        let page = page(&[
            &[("Good", 0.0), ("pa-", 10.0), ("12", 50.0)],
            &[("per", 0.0), ("only", 10.0)],
            &[("Hand-", 0.0), ("7", 50.0)],
            &[("made", 0.0)],
        ]);

        let check = check(
            &table(&[&["Good paper only", "12"], &["Hand-made", "7"]]),
            &page,
        );

        assert!(check.is_correct(), "{check:?}");
    }

    #[test]
    fn the_form_of_a_character_makes_no_difference() {
        let page = page(&[&[("o\u{fb03}ce", 0.0), ("1914–18", 30.0), ("m²", 60.0)]]);

        let same = check(&table(&[&["office", "1914-18", "m<sup>2</sup>"]]), &page);
        let other = check(&table(&[&["Office", "1914-18", "m"]]), &page);

        assert!(same.is_correct(), "{same:?}");
        assert_eq!(other.cells, [(0, 0), (0, 2)]);
    }

    #[test]
    fn a_page_without_words_puts_all_cells_in_doubt() {
        let check = check(&table(&[&["A", ""]]), &[]);

        assert_eq!(check.cells, [(0, 0)]);
        assert_eq!(check.missing, Vec::<String>::new());
    }
}
