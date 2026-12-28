/// Writes the numbers of sorted pages, for example `12, 14–16`. The first page
/// of a document has the index 0.
#[must_use]
pub fn page_numbers(pages: &[usize]) -> String {
    let mut parts: Vec<(usize, usize)> = Vec::new();
    for page in pages {
        match parts.last_mut() {
            Some((_, last)) if *last + 1 == *page => *last = *page,
            _ => parts.push((*page, *page)),
        }
    }
    let parts: Vec<String> = parts
        .into_iter()
        .map(|(first, last)| match last - first {
            0 => (first + 1).to_string(),
            1 => format!("{}, {}", first + 1, last + 1),
            _ => format!("{}–{}", first + 1, last + 1),
        })
        .collect();
    parts.join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn three_pages_in_sequence_become_a_range() {
        assert_eq!(page_numbers(&[0, 1, 4, 6, 7, 8]), "1, 2, 5, 7–9");
    }

    #[test]
    fn no_pages_give_no_text() {
        assert_eq!(page_numbers(&[]), "");
    }
}
