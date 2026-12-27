use presswork_text::Position;

/// The function at the cursor and its parameters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// The hint is above the line of this position.
    pub line: Position,
    /// The left edge of the hint, if this position is in the same line.
    pub start: Position,
    pub parts: Vec<HintPart>,
    /// The values of the current parameter, as code.
    pub values: Option<String>,
    pub docs: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HintPart {
    pub text: String,
    pub current: bool,
}

/// The row and the column of each part. A part does not break.
pub(crate) fn places(parts: &[HintPart], columns: usize) -> Vec<(usize, usize)> {
    let mut row = 0;
    let mut column = 0;
    parts
        .iter()
        .map(|part| {
            let length = part.text.chars().count();
            if column > 0 && column + part.text.trim_end().chars().count() > columns {
                row += 1;
                column = 0;
            }
            let place = (row, column);
            column += length;
            place
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(text: &str) -> HintPart {
        HintPart {
            text: text.to_owned(),
            current: false,
        }
    }

    #[test]
    fn a_part_that_does_not_fit_starts_a_row() {
        let parts = [
            part("text("),
            part("size: 11pt, "),
            part("fill: red"),
            part(")"),
        ];

        assert_eq!(places(&parts, 80), [(0, 0), (0, 5), (0, 17), (0, 26)]);
        assert_eq!(places(&parts, 20), [(0, 0), (0, 5), (1, 0), (1, 9)]);
    }

    #[test]
    fn a_part_that_is_too_long_has_a_row_of_its_own() {
        let parts = [part("a_long_name("), part("b")];

        assert_eq!(places(&parts, 4), [(0, 0), (1, 0)]);
    }
}
