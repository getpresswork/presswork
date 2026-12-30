//! Finds the texts in a test that name something in the book.

const LINES: [&str; 2] = ["book.line(", "book.lines_with("];
const LABELS: &str = "book.labels[";

/// A text in quotation marks that finds a part of the book.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Search {
    pub kind: SearchKind,
    /// The place after the first quotation mark.
    pub from: usize,
    pub quote: char,
    /// Whether the call ends after the text, so that it can get one more argument.
    pub ends_call: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SearchKind {
    /// Words of a line.
    Words,
    Label,
}

/// Gives the text at the offset, for example after `book.line("`.
#[must_use]
pub fn search_at(text: &str, offset: usize) -> Option<Search> {
    let before = text.get(..offset)?;
    let line = before.rfind('\n').map_or(0, |end| end + 1);
    let (inside, quote) = open_text(&before[line..])?;
    let from = line + inside;
    let owner = before[..from - quote.len_utf8()].trim_end();
    let is_after = |call: &str| {
        let start = owner.strip_suffix(call);
        start.is_some_and(|start| {
            !start.ends_with(|sign: char| sign.is_alphanumeric() || sign == '_')
        })
    };
    let kind = if is_after(LABELS) {
        SearchKind::Label
    } else if LINES.into_iter().any(is_after) {
        SearchKind::Words
    } else {
        return None;
    };
    let after = text[offset..].strip_prefix(quote);
    Some(Search {
        kind,
        from,
        quote,
        ends_call: is_after(LINES[0]) && after.is_some_and(|after| after.starts_with(')')),
    })
}

/// The place after the quotation mark of a text that does not end in this part of a line.
fn open_text(line: &str) -> Option<(usize, char)> {
    let mut open = None;
    let mut signs = line.char_indices();
    while let Some((index, sign)) = signs.next() {
        match open {
            Some(_) if sign == '\\' => {
                signs.next();
            }
            Some((_, quote)) if sign == quote => open = None,
            None if matches!(sign, '"' | '\'') => open = Some((index + 1, sign)),
            None if sign == '#' => return None,
            _ => {}
        }
    }
    open
}
