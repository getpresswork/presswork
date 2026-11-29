const MAX_DIFFERENCES: usize = 1500;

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
            },
            Step::Added(y) => ComparedLine {
                change: LineChange::Added,
                text: middle_new[y].to_owned(),
                old: None,
                new: Some(prefix + y),
            },
        });
    }
    for offset in 0..suffix {
        let x = old.len() - suffix + offset;
        let y = new.len() - suffix + offset;
        lines.push(same(old[x], x, y));
    }
    lines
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
    for (depth, window) in trace.iter().enumerate().rev() {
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
        if depth > 0 {
            if at_old == previous_old {
                steps.push(Step::Added(at_new - 1));
            } else {
                steps.push(Step::Removed(at_old - 1));
            }
        }
        at_old = previous_old;
        at_new = previous_new;
    }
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

    proptest! {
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
