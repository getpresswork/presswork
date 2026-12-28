use ruff_python_ast::token::{Token as Part, TokenKind as Kind};

use crate::{is_blank, is_close_bracket, is_open_bracket, range};

const STEP: &str = "    ";

pub(crate) fn indent_after(text: &str, parts: &[Part], offset: usize) -> Option<String> {
    let start = text.get(..offset)?.rfind('\n').map_or(0, |end| end + 1);
    let is_before = |part: &&Part| range(part).end <= offset;
    let is_text = |part: &&Part| !is_blank(part.kind()) && part.kind() != Kind::Comment;
    let rest = text[offset..].lines().next().unwrap_or_default();
    // In a string or a comment, the next line has the spaces of this line.
    if !rest.trim().is_empty() || parts.iter().any(|part| is_inside(part, offset)) {
        return None;
    }
    let before = || parts.iter().take_while(is_before).filter(is_text);
    let open = before().fold(0_usize, |open, part| match part.kind() {
        kind if is_open_bracket(kind) => open + 1,
        kind if is_close_bracket(kind) => open.saturating_sub(1),
        _ => open,
    });
    if open > 0 {
        return None;
    }
    let last = before().last().filter(|part| range(part).start >= start)?;
    let line = &text[start..offset];
    let spaces = &line[..line.len() - line.trim_start().len()];
    if last.kind() == Kind::Colon {
        let step = step(text, parts);
        // The head of a block can have more than one line.
        return Some(format!("{}{step}", head(text, parts, offset, spaces)));
    }
    let first = before().find(|part| range(part).start >= start)?;
    let leaves = matches!(
        first.kind(),
        Kind::Return | Kind::Pass | Kind::Break | Kind::Continue | Kind::Raise
    );
    let step = spaces.len().min(STEP.len());
    (leaves && step > 0).then(|| spaces[step..].to_owned())
}

/// The step of the first block is the step of the file.
pub(crate) fn step<'a>(text: &'a str, parts: &[Part]) -> &'a str {
    parts
        .iter()
        .find(|part| part.kind() == Kind::Indent)
        .and_then(|part| text.get(range(part)))
        .filter(|step| !step.is_empty())
        .unwrap_or(STEP)
}

fn is_inside(part: &Part, offset: usize) -> bool {
    let range = range(part);
    let ends = part.kind() == Kind::Comment;
    range.start < offset && (offset < range.end || (ends && offset == range.end))
}

/// The spaces before the statement that ends at the offset.
fn head<'a>(text: &'a str, parts: &[Part], offset: usize, spaces: &'a str) -> &'a str {
    let first = parts
        .iter()
        .take_while(|part| range(part).end <= offset)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .take_while(|part| part.kind() != Kind::Newline)
        .filter(|part| !is_blank(part.kind()) && part.kind() != Kind::Comment)
        .last();
    let Some(start) = first.map(|part| range(part).start) else {
        return spaces;
    };
    let line = text[..start].rfind('\n').map_or(0, |end| end + 1);
    let line = &text[line..start];
    if line.trim().is_empty() { line } else { spaces }
}

#[cfg(test)]
mod tests {
    use crate::indent_after;

    fn indent(text: &str) -> Option<String> {
        let offset = text.find('|').unwrap();
        indent_after(&text.replace('|', ""), offset)
    }

    #[test]
    fn a_line_with_a_colon_at_its_end_starts_a_block() {
        assert_eq!(indent("def f():|").as_deref(), Some("    "));
        assert_eq!(indent("def f():\n    if a:|").as_deref(), Some("        "));
        assert_eq!(indent("def f(\n    a,\n):|").as_deref(), Some("    "));
        assert_eq!(
            indent("if a:\n  b()\n  while c:|\n").as_deref(),
            Some("    ")
        );
    }

    #[test]
    fn a_colon_in_other_places_does_not_start_a_block() {
        assert_eq!(indent("a = {\"b\":|"), None);
        assert_eq!(indent("a = \"b:|"), None);
        assert_eq!(indent("# Note:|"), None);
        assert_eq!(indent("def f():| pass"), None);
    }

    #[test]
    fn a_statement_that_leaves_the_block_ends_it() {
        assert_eq!(indent("def f():\n    return 1|").as_deref(), Some(""));
        assert_eq!(
            indent("for a in b:\n    if a:\n        break|").as_deref(),
            Some("    ")
        );
        assert_eq!(indent("def f():\n    return (1,|"), None);
        assert_eq!(indent("def f():\n    a = 1|"), None);
    }
}
