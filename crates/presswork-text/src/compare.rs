use std::ops::Range;

const MAX_DIFFERENCES: usize = 1500;
/// The most pairs of lines in one block that are compared word by word.
const MAX_PAIRS: usize = 400;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineChange {
    Same,
    Removed,
    Added,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComparedLine {
    pub change: LineChange,
    pub text: String,
    pub old: Option<usize>,
    pub new: Option<usize>,
    /// The bytes of the words that differ from the line that this line
    /// replaces, or that replaces it. Empty if the two lines are not alike.
    pub words: Vec<Range<usize>>,
}

#[must_use]
pub fn compare_lines(old: &str, new: &str) -> Vec<ComparedLine> {
    let old: Vec<&str> = split(old);
    let new: Vec<&str> = split(new);
    let prefix = old
        .iter()
        .zip(&new)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let middle_old = &old[prefix..old.len() - suffix];
    let middle_new = &new[prefix..new.len() - suffix];
    let mut lines = Vec::with_capacity(old.len().max(new.len()));
    for (index, line) in old.iter().take(prefix).enumerate() {
        lines.push(same(line, index, index));
    }
    for step in steps(middle_old, middle_new) {
        lines.push(match step {
            Step::Same(x, y) => same(middle_old[x], prefix + x, prefix + y),
            Step::Removed(x) => ComparedLine {
                change: LineChange::Removed,
                text: middle_old[x].to_owned(),
                old: Some(prefix + x),
                new: None,
                words: Vec::new(),
            },
            Step::Added(y) => ComparedLine {
                change: LineChange::Added,
                text: middle_new[y].to_owned(),
                old: None,
                new: Some(prefix + y),
                words: Vec::new(),
            },
        });
    }
    for offset in 0..suffix {
        let x = old.len() - suffix + offset;
        let y = new.len() - suffix + offset;
        lines.push(same(old[x], x, y));
    }
    mark_words(&mut lines);
    lines
}

fn mark_words(lines: &mut [ComparedLine]) {
    let run = |lines: &[ComparedLine], change| {
        lines
            .iter()
            .take_while(|line: &&ComparedLine| line.change == change)
            .count()
    };
    let mut start = 0;
    while start < lines.len() {
        let removed = run(&lines[start..], LineChange::Removed);
        let added = run(&lines[start + removed..], LineChange::Added);
        for old in start..start + removed.min(added) {
            let new = old + removed;
            if let Some((in_old, in_new)) = changed_words(&lines[old].text, &lines[new].text) {
                lines[old].words = in_old;
                lines[new].words = in_new;
            }
        }
        start += (removed + added).max(1);
    }
}

type Ranges = Vec<Range<usize>>;

fn changed_words(old: &str, new: &str) -> Option<(Ranges, Ranges)> {
    let (old_words, new_words) = (words(old), words(new));
    let steps = steps(&texts(old, &old_words), &texts(new, &new_words));
    let (mut in_old, mut in_new) = (Vec::new(), Vec::new());
    let mut same = 0;
    for step in steps {
        match step {
            Step::Same(..) => same += 1,
            Step::Removed(word) => add_word(&mut in_old, &old_words[word], old),
            Step::Added(word) => add_word(&mut in_new, &new_words[word], new),
        }
    }
    (2 * same >= old_words.len().min(new_words.len()) && same > 0).then_some((in_old, in_new))
}

fn texts<'a>(line: &'a str, words: &[Range<usize>]) -> Vec<&'a str> {
    words.iter().map(|word| &line[word.clone()]).collect()
}

fn words(line: &str) -> Ranges {
    let mut next = 0;
    line.split_inclusive(char::is_whitespace)
        .filter_map(|piece| {
            let start = next;
            next += piece.len();
            let word = piece.trim_end();
            (!word.is_empty()).then(|| start..start + word.len())
        })
        .collect()
}

fn add_word(ranges: &mut Ranges, word: &Range<usize>, line: &str) {
    match ranges.last_mut() {
        Some(last) if line[last.end..word.start].trim().is_empty() => last.end = word.end,
        _ => ranges.push(word.clone()),
    }
}

#[must_use]
pub fn line_replacements(old: &str, new: &str) -> Vec<(Range<usize>, String)> {
    let old: Vec<&str> = old.split_inclusive('\n').collect();
    let new: Vec<&str> = new.split_inclusive('\n').collect();
    let prefix = old
        .iter()
        .zip(&new)
        .take_while(|(left, right)| left == right)
        .count();
    let suffix = old[prefix..]
        .iter()
        .rev()
        .zip(new[prefix..].iter().rev())
        .take_while(|(left, right)| left == right)
        .count();
    let middle_old = &old[prefix..old.len() - suffix];
    let middle_new = &new[prefix..new.len() - suffix];
    let mut offset: usize = old[..prefix].iter().map(|line| line.len()).sum();
    let mut replacements = Vec::new();
    let mut open: Option<(Range<usize>, String)> = None;
    for step in steps(middle_old, middle_new) {
        match step {
            Step::Same(x, _) => {
                replacements.extend(open.take());
                offset += middle_old[x].len();
            }
            Step::Removed(x) => {
                let replacement = open.get_or_insert_with(|| (offset..offset, String::new()));
                offset += middle_old[x].len();
                replacement.0.end = offset;
            }
            Step::Added(y) => {
                open.get_or_insert_with(|| (offset..offset, String::new()))
                    .1
                    .push_str(middle_new[y]);
            }
        }
    }
    replacements.extend(open);
    replacements
}

/// The same as [`line_replacements`], but in a line that is like its new line, only the words
/// that differ change.
#[must_use]
pub fn word_replacements(old: &str, new: &str) -> Vec<(Range<usize>, String)> {
    let mut found = Vec::new();
    for (range, text) in line_replacements(old, new) {
        let before: Vec<&str> = old[range.clone()].split_inclusive('\n').collect();
        let after: Vec<&str> = text.split_inclusive('\n').collect();
        if before.len() * after.len() > MAX_PAIRS {
            add_replacement(&mut found, range, &text);
            continue;
        }
        let (mut offset, mut next) = (range.start, 0);
        for line in before {
            let end = offset + line.len();
            let alike = (next..after.len()).find(|at| changed_words(line, after[*at]).is_some());
            if let Some(at) = alike {
                add_replacement(&mut found, offset..offset, &after[next..at].concat());
                for (words, text) in changed_pieces(line, after[at]) {
                    let words = offset + words.start..offset + words.end;
                    add_replacement(&mut found, words, text);
                }
                next = at + 1;
            } else {
                add_replacement(&mut found, offset..end, "");
            }
            offset = end;
        }
        add_replacement(&mut found, offset..offset, &after[next..].concat());
    }
    found
}

/// Two replacements without a letter between them are one.
fn add_replacement(found: &mut Vec<(Range<usize>, String)>, range: Range<usize>, text: &str) {
    if range.is_empty() && text.is_empty() {
        return;
    }
    match found.last_mut() {
        Some((last, words)) if last.end == range.start => {
            last.end = range.end;
            words.push_str(text);
        }
        _ => found.push((range, text.to_owned())),
    }
}

/// The parts of a line that differ from its new line, with the words of the new line.
fn changed_pieces<'a>(old: &str, new: &'a str) -> Vec<(Range<usize>, &'a str)> {
    let old_words: Vec<&str> = old.split_inclusive(char::is_whitespace).collect();
    let new_words: Vec<&str> = new.split_inclusive(char::is_whitespace).collect();
    let mut pieces = Vec::new();
    let (mut in_old, mut in_new) = (0..0, 0..0);
    for step in steps(&old_words, &new_words) {
        match step {
            Step::Same(x, _) => {
                pieces.extend(piece(old, new, in_old.clone(), in_new.clone()));
                let word = old_words[x].len();
                in_old = in_old.end + word..in_old.end + word;
                in_new = in_new.end + word..in_new.end + word;
            }
            Step::Removed(x) => in_old.end += old_words[x].len(),
            Step::Added(y) => in_new.end += new_words[y].len(),
        }
    }
    pieces.extend(piece(old, new, in_old, in_new));
    pieces
}

/// The space after the words stays if it is the same in both lines.
fn piece<'a>(
    old: &str,
    new: &'a str,
    mut in_old: Range<usize>,
    mut in_new: Range<usize>,
) -> Option<(Range<usize>, &'a str)> {
    while let (Some(last), Some(other)) = (
        old[in_old.clone()].chars().next_back(),
        new[in_new.clone()].chars().next_back(),
    ) && last == other
        && last.is_whitespace()
    {
        in_old.end -= last.len_utf8();
        in_new.end -= last.len_utf8();
    }
    (!in_old.is_empty() || !in_new.is_empty()).then(|| (in_old, &new[in_new]))
}

fn split(text: &str) -> Vec<&str> {
    text.split('\n')
        .map(|line| line.strip_suffix('\r').unwrap_or(line))
        .collect()
}

fn same(text: &str, old: usize, new: usize) -> ComparedLine {
    ComparedLine {
        change: LineChange::Same,
        text: text.to_owned(),
        old: Some(old),
        new: Some(new),
        words: Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Step {
    Same(usize, usize),
    Removed(usize),
    Added(usize),
}

fn steps(old: &[&str], new: &[&str]) -> Vec<Step> {
    let (old_len, new_len) = (old.len(), new.len());
    let limit = (old_len + new_len).min(MAX_DIFFERENCES);
    let center = limit + 1;
    let mut furthest = vec![0usize; 2 * limit + 3];
    let mut trace: Vec<Vec<usize>> = Vec::new();
    for depth in 0..=limit {
        trace.push(furthest[center - depth - 1..=center + depth + 1].to_vec());
        for diagonal in (center - depth..=center + depth).step_by(2) {
            let down = diagonal == center - depth
                || (diagonal != center + depth && furthest[diagonal - 1] < furthest[diagonal + 1]);
            let mut at_old = if down {
                furthest[diagonal + 1]
            } else {
                furthest[diagonal - 1] + 1
            };
            let mut at_new = (at_old + center).wrapping_sub(diagonal);
            while at_old < old_len && at_new < new_len && old[at_old] == new[at_new] {
                at_old += 1;
                at_new += 1;
            }
            furthest[diagonal] = at_old;
            if at_old >= old_len && at_new >= new_len {
                return backtrack(&trace, center, old_len, new_len);
            }
        }
    }
    if old_len == new_len {
        return (0..old_len)
            .flat_map(|index| {
                if old[index] == new[index] {
                    vec![Step::Same(index, index)]
                } else {
                    vec![Step::Removed(index), Step::Added(index)]
                }
            })
            .collect();
    }
    (0..old_len)
        .map(Step::Removed)
        .chain((0..new_len).map(Step::Added))
        .collect()
}

fn backtrack(trace: &[Vec<usize>], center: usize, old_len: usize, new_len: usize) -> Vec<Step> {
    let mut steps = Vec::new();
    let (mut at_old, mut at_new) = (old_len, new_len);
    for (depth, window) in trace.iter().enumerate().skip(1).rev() {
        let furthest = |diagonal: usize| window[diagonal + depth + 1 - center];
        let diagonal = at_old + center - at_new;
        let down = diagonal == center - depth
            || (diagonal != center + depth && furthest(diagonal - 1) < furthest(diagonal + 1));
        let previous = if down { diagonal + 1 } else { diagonal - 1 };
        let previous_old = furthest(previous);
        let previous_new = (previous_old + center).wrapping_sub(previous);
        while at_old > previous_old && at_new > previous_new {
            steps.push(Step::Same(at_old - 1, at_new - 1));
            at_old -= 1;
            at_new -= 1;
        }
        steps.push(if at_old == previous_old {
            Step::Added(at_new - 1)
        } else {
            Step::Removed(at_old - 1)
        });
        at_old = previous_old;
        at_new = previous_new;
    }
    // The equal items at the start need no difference.
    steps.extend((0..at_old).rev().map(|index| Step::Same(index, index)));
    steps.reverse();
    steps
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn marks(old: &str, new: &str) -> Vec<String> {
        compare_lines(old, new)
            .into_iter()
            .map(|line| {
                let sign = match line.change {
                    LineChange::Same => ' ',
                    LineChange::Removed => '-',
                    LineChange::Added => '+',
                };
                format!("{sign}{}", line.text)
            })
            .collect()
    }

    #[test]
    fn equal_texts_have_only_same_lines() {
        assert_eq!(marks("a\nb", "a\nb"), [" a", " b"]);
    }

    #[test]
    fn a_changed_line_is_removed_and_added() {
        assert_eq!(
            marks(
                "= Paper\nfour sheets\nthe end",
                "= Paper\ntwelve sheets\nthe end"
            ),
            [" = Paper", "-four sheets", "+twelve sheets", " the end"]
        );
    }

    #[test]
    fn lines_can_go_in_and_out_in_the_middle() {
        assert_eq!(
            marks("a\nb\nc\nd\ne", "a\nc\nx\nd\ne\nf"),
            [" a", "-b", " c", "+x", " d", " e", "+f"]
        );
    }

    fn marked(old: &str, new: &str) -> Vec<String> {
        compare_lines(old, new)
            .iter()
            .flat_map(|line| {
                line.words
                    .iter()
                    .map(|word| line.text[word.clone()].to_owned())
            })
            .collect()
    }

    #[test]
    fn only_the_different_words_of_a_changed_line_have_a_mark() {
        assert_eq!(
            marked(
                "The press has four wide rollers and a table.",
                "The press has five new rollers and a table, too."
            ),
            ["four wide", "table.", "five new", "table, too."]
        );
        assert_eq!(marked("One\nTwo words", "One\nTwo more words"), ["more"]);
    }

    #[test]
    fn lines_that_are_not_alike_have_no_marked_words() {
        assert_eq!(marked("Paper comes in sheets", "The ink is black"), [""; 0]);
        assert_eq!(marked("a", "a\nb"), [""; 0]);
    }

    #[test]
    fn line_numbers_belong_to_each_text() {
        let lines = compare_lines("a\nb\nc", "a\nx\nc");

        let numbers: Vec<(Option<usize>, Option<usize>)> =
            lines.iter().map(|line| (line.old, line.new)).collect();
        assert_eq!(
            numbers,
            [
                (Some(0), Some(0)),
                (Some(1), None),
                (None, Some(1)),
                (Some(2), Some(2))
            ]
        );
    }

    #[test]
    fn line_numbers_count_the_lines_before_the_changes() {
        let lines = compare_lines("a\nb\nc\nd\ne", "a\nc\nx\nd\ne\nf");

        let numbers: Vec<(Option<usize>, Option<usize>)> =
            lines.iter().map(|line| (line.old, line.new)).collect();
        assert_eq!(
            numbers,
            [
                (Some(0), Some(0)),
                (Some(1), None),
                (Some(2), Some(1)),
                (None, Some(2)),
                (Some(3), Some(3)),
                (Some(4), Some(4)),
                (None, Some(5))
            ]
        );
    }

    #[test]
    fn the_comparison_keeps_a_line_between_two_changes() {
        assert_eq!(marks("a\nb", "x\na\nc"), ["+x", " a", "-b", "+c"]);
    }

    #[test]
    fn an_empty_text_and_windows_line_ends_work() {
        assert_eq!(marks("", "a"), ["-", "+a"]);
        assert_eq!(marks("a\r\nb", "a\nb"), [" a", " b"]);
    }

    #[test]
    fn a_long_text_with_many_changes_gives_a_result() {
        let old: Vec<String> = (0..6000).map(|line| format!("line {line}")).collect();
        let new: Vec<String> = (0..6000)
            .map(|line| {
                if line % 3 == 0 {
                    format!("changed {line}")
                } else {
                    format!("line {line}")
                }
            })
            .collect();

        let lines = compare_lines(&old.join("\n"), &new.join("\n"));

        let added = lines
            .iter()
            .filter(|line| line.change == LineChange::Added)
            .count();
        assert_eq!(added, 2000);
    }

    fn replaced(old: &str, replacements: &[(Range<usize>, String)]) -> String {
        let mut text = old.to_owned();
        for (range, words) in replacements.iter().rev() {
            text.replace_range(range.clone(), words);
        }
        text
    }

    #[test]
    fn replacements_cover_only_the_changed_lines() {
        let old = "= Paper\nfour sheets\nthe end\n";
        let new = "= Paper\ntwelve sheets\nthe end\n";

        let replacements = line_replacements(old, new);

        assert_eq!(replacements, [(8..20, "twelve sheets\n".to_owned())]);
    }

    #[test]
    fn replacements_can_only_insert_or_only_remove() {
        assert_eq!(
            line_replacements("a\nc\n", "a\nb\nc\n"),
            [(2..2, "b\n".to_owned())]
        );
        assert_eq!(
            line_replacements("a\nb\nc\n", "a\nc\n"),
            [(2..4, String::new())]
        );
        assert_eq!(line_replacements("", "ä\n"), [(0..0, "ä\n".to_owned())]);
    }

    fn words_replaced(old: &str, new: &str) -> Vec<(String, String)> {
        word_replacements(old, new)
            .into_iter()
            .map(|(range, words)| (old[range].to_owned(), words))
            .collect()
    }

    #[test]
    fn only_the_different_words_of_a_line_are_replaced() {
        assert_eq!(
            words_replaced(
                "= Ink\nGood ink dries very slowly, and it smells.\n",
                "= Ink\nGood ink dries slowly, and it shines.\n"
            ),
            [
                ("very ".to_owned(), String::new()),
                ("smells.".to_owned(), "shines.".to_owned())
            ]
        );
    }

    #[test]
    fn a_new_line_before_a_changed_line_does_not_replace_it() {
        assert_eq!(
            words_replaced(
                "Good ink dries slowly.\n",
                "A first line.\nGood ink dries fast.\n"
            ),
            [
                (String::new(), "A first line.\n".to_owned()),
                ("slowly.".to_owned(), "fast.".to_owned())
            ]
        );
    }

    #[test]
    fn a_line_without_common_words_is_replaced_as_a_whole() {
        assert_eq!(
            words_replaced("Good paper.\n", "Bad ink.\n"),
            [("Good paper.\n".to_owned(), "Bad ink.\n".to_owned())]
        );
    }

    proptest! {
        #[test]
        fn the_replacements_make_the_new_text(
            old in proptest::collection::vec("[aä]{0,2}(\n|\r\n)?", 0..20),
            new in proptest::collection::vec("[aä]{0,2}(\n|\r\n)?", 0..20),
        ) {
            let old = old.concat();
            let new = new.concat();

            let replacements = line_replacements(&old, &new);

            prop_assert_eq!(replaced(&old, &replacements), new);
            prop_assert!(replacements.windows(2).all(|pair| pair[0].0.end < pair[1].0.start));
        }

        #[test]
        fn the_replacements_of_words_make_the_new_text(
            old in proptest::collection::vec("[aäb]{0,2}( |\n|\r\n)?", 0..30),
            new in proptest::collection::vec("[aäb]{0,2}( |\n|\r\n)?", 0..30),
        ) {
            let old = old.concat();
            let new = new.concat();

            let replacements = word_replacements(&old, &new);

            prop_assert_eq!(replaced(&old, &replacements), new);
            prop_assert!(replacements.windows(2).all(|pair| pair[0].0.end < pair[1].0.start));
        }

        #[test]
        fn the_comparison_gives_back_both_texts(
            old in proptest::collection::vec("[abc]", 0..30),
            new in proptest::collection::vec("[abc]", 0..30),
        ) {
            let old = old.join("\n");
            let new = new.join("\n");
            let lines = compare_lines(&old, &new);
            let before: Vec<&str> = lines
                .iter()
                .filter(|line| line.change != LineChange::Added)
                .map(|line| line.text.as_str())
                .collect();
            let after: Vec<&str> = lines
                .iter()
                .filter(|line| line.change != LineChange::Removed)
                .map(|line| line.text.as_str())
                .collect();
            prop_assert_eq!(before.join("\n"), old);
            prop_assert_eq!(after.join("\n"), new);
        }
    }
}
