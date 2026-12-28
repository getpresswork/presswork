use ruff_python_ast::token::{Token as Part, TokenKind as Kind};

use crate::{is_blank, is_close_bracket, is_open_bracket, range};

/// Blocks, brackets, and strings with more than one line. The first line stays in view.
pub(crate) fn folds(text: &str, parts: &[Part]) -> Vec<(usize, usize)> {
    let starts: Vec<usize> = std::iter::once(0)
        .chain(text.match_indices('\n').map(|(offset, _)| offset + 1))
        .collect();
    let line = |offset: usize| starts.partition_point(|start| *start <= offset) - 1;
    let mut folds = Vec::new();
    let mut blocks = Vec::new();
    let mut brackets = Vec::new();
    // The end of the last part that has letters or signs.
    let mut end = 0;
    for part in parts {
        let range = range(part);
        match part.kind() {
            Kind::Indent => blocks.push(line(end)),
            Kind::Dedent => folds.extend(blocks.pop().map(|first| (first, line(end)))),
            kind if is_open_bracket(kind) => brackets.push(line(range.start)),
            kind if is_close_bracket(kind) => {
                // The line of the closing bracket stays in view.
                let last = line(range.start).saturating_sub(1);
                folds.extend(brackets.pop().map(|first| (first, last)));
            }
            Kind::String => folds.push((line(range.start), line(range.end))),
            _ => {}
        }
        // Text with errors has empty parts at its end.
        if !range.is_empty() && !is_blank(part.kind()) && part.kind() != Kind::Comment {
            end = range.end;
        }
    }
    let end = line(end);
    folds.extend(blocks.into_iter().map(|first| (first, end)));
    folds.retain(|(first, last)| first < last);
    folds.sort_unstable();
    // Two parts that start in one line have one mark at its edge.
    folds.dedup_by(|next, kept| {
        let is_same = next.0 == kept.0;
        if is_same {
            kept.1 = kept.1.max(next.1);
        }
        is_same
    });
    folds
}

#[cfg(test)]
mod tests {
    use crate::Python;

    fn folds(text: &str) -> Vec<(usize, usize)> {
        Python::new(text).folds
    }

    #[test]
    fn a_block_folds_up_to_its_last_line_with_text() {
        let text = "def f():\n    if a:\n        b()\n\n    c()\n\n\nd()\n";

        assert_eq!(folds(text), [(0, 4), (1, 2)]);
    }

    #[test]
    fn the_last_line_of_a_long_head_stays_in_view() {
        assert_eq!(
            folds("def f(\n    a,\n    b,\n):\n    c()\n"),
            [(0, 2), (3, 4)]
        );
    }

    #[test]
    fn a_long_string_folds() {
        assert_eq!(folds("a = \"\"\"\none\n\"\"\"\n"), [(0, 2)]);
        assert_eq!(folds("a = \"one\"\n"), []);
    }

    #[test]
    fn a_block_without_an_end_folds_up_to_the_last_text() {
        let text = "def f():\n    a = (1,\n";
        assert_eq!(folds(text), [(0, 1)]);
    }
}
