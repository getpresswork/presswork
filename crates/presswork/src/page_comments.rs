use std::ops::Range;

use presswork_api::Ticket;

pub(crate) fn words_at(text: &str, offset: usize) -> Range<usize> {
    let in_word =
        |character: &char| character.is_alphanumeric() || matches!(character, '\'' | '\u{2019}');
    let before: usize = text[..offset]
        .chars()
        .rev()
        .take_while(in_word)
        .map(char::len_utf8)
        .sum();
    let after: usize = text[offset..]
        .chars()
        .take_while(in_word)
        .map(char::len_utf8)
        .sum();
    if before + after > 0 {
        return offset - before..offset + after;
    }
    let start = text[..offset].rfind('\n').map_or(0, |at| at + 1);
    let end = text[offset..]
        .find('\n')
        .map_or(text.len(), |at| offset + at);
    let line = &text[start..end];
    let start = start + line.len() - line.trim_start().len();
    start..start + line.trim().len()
}

pub(crate) fn summary(ticket: &Ticket) -> String {
    ticket.comments.first().map_or_else(
        || ticket.anchor.quote.clone(),
        |comment| format!("{}: {}", comment.author_name, comment.text),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_place_in_a_word_gives_the_word() {
        let text = "Die GrÃ¶ÃŸe isn't clear.";
        for (inside, word) in [("Ã¶ÃŸ", "GrÃ¶ÃŸe"), ("sn", "isn't"), ("Die", "Die")] {
            let offset = text.find(inside).unwrap();

            assert_eq!(&text[words_at(text, offset)], word);
        }
        assert_eq!(&text[words_at(text, text.len() - 1)], "clear");
    }

    #[test]
    fn a_place_without_a_word_gives_the_line() {
        let text = "One\n  $ + $  \nTwo";

        assert_eq!(&text[words_at(text, text.find('+').unwrap())], "$ + $");
        assert_eq!(words_at("", 0), 0..0);
    }
}
