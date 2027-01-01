//! The list below a field after `@` or `#`: the members of a team, and the pages of its wiki.

use iced::alignment::Vertical;
use iced::widget::{button, column, row};
use iced::{Element, Fill};
use presswork_api::Member;
use presswork_editor::{CompletionItem, CompletionList, Labels};
use presswork_i18n::fold;
use presswork_text::Position;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::{font_size, size, space as gap, style};

use crate::page_titles::PageTitles;

const PERSON: char = '@';
const PAGE: char = '#';
const MAX_QUERY: usize = 40;
const MAX_SUGGESTIONS: usize = 5;

/// The names that a field knows.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Names<'a> {
    pub(crate) members: &'a [Member],
    pub(crate) pages: &'a PageTitles,
}

#[derive(Debug)]
struct Suggestion<'a> {
    icon: Icon,
    name: &'a str,
    /// The words that go into the text, such as `@Ann Lee ` or `#12 `.
    words: String,
}

/// The place of the sign and the words after it.
fn query(text: &str, sign: char) -> Option<(usize, &str)> {
    let at = text.rfind(sign)?;
    if text[..at]
        .chars()
        .next_back()
        .is_some_and(|before| before.is_alphanumeric() || before == PAGE)
    {
        return None;
    }
    let fragment = &text[at + 1..];
    (!fragment.contains('\n') && fragment.chars().count() <= MAX_QUERY).then_some((at, fragment))
}

/// Returns `true` if the name or one of its words starts with the words.
fn starts(name: &str, wanted: &str) -> bool {
    let name = fold(name);
    name.starts_with(wanted) || name.split_whitespace().any(|word| word.starts_with(wanted))
}

fn persons<'a>(fragment: &str, members: &'a [Member]) -> Vec<Suggestion<'a>> {
    let wanted = fold(fragment);
    let done = wanted.ends_with(' ')
        && members
            .iter()
            .any(|member| fold(&member.name) == wanted.trim_end());
    if done {
        return Vec::new();
    }
    let found = members
        .iter()
        .filter(|member| starts(&member.name, &wanted));
    found
        .take(MAX_SUGGESTIONS)
        .map(|member| Suggestion {
            icon: Icon::AtSign,
            name: &member.name,
            words: format!("{PERSON}{} ", member.name),
        })
        .collect()
}

/// The titles that start with the words come first, and then the titles with a later word. A digit
/// starts the number of a page, a task, or a ticket, so it gets no list.
fn pages<'a>(fragment: &str, pages: &'a PageTitles) -> Vec<Suggestion<'a>> {
    if fragment.starts_with(|first: char| first.is_ascii_digit() || first.is_whitespace()) {
        return Vec::new();
    }
    let wanted = fold(fragment);
    let found = pages.iter().filter(|page| starts(&page.title, &wanted));
    let (first, later): (Vec<_>, Vec<_>) =
        found.partition(|page| fold(&page.title).starts_with(&wanted));
    first
        .into_iter()
        .chain(later)
        .take(MAX_SUGGESTIONS)
        .map(|page| Suggestion {
            icon: Icon::NotebookText,
            name: &page.title,
            words: format!("{PAGE}{} ", page.number),
        })
        .collect()
}

fn suggestions<'a>(text: &str, names: Names<'a>) -> Vec<Suggestion<'a>> {
    let found =
        query(text, PERSON).map_or_else(Vec::new, |(_, fragment)| persons(fragment, names.members));
    if !found.is_empty() {
        return found;
    }
    query(text, PAGE).map_or_else(Vec::new, |(_, fragment)| pages(fragment, names.pages))
}

/// The end of the text that the words replace.
fn replaced<'a>(text: &'a str, words: &str) -> Option<&'a str> {
    let sign = words.chars().next()?;
    query(text, sign).map(|(at, _)| &text[at..])
}

/// The number of characters before the end that the words replace.
pub(crate) fn replaced_characters(text: &str, words: &str) -> usize {
    replaced(text, words).map_or(0, |end| end.chars().count())
}

pub(crate) fn complete(text: &mut String, words: &str) {
    if let Some(end) = replaced(text, words) {
        text.truncate(text.len() - end.len());
        text.push_str(words);
    }
}

/// Completes the name with the first suggestion. A name that is complete stays as it is.
pub(crate) fn complete_first(text: &mut String, names: Names<'_>) -> bool {
    let found = suggestions(text, names);
    let Some(first) = found.first() else {
        return false;
    };
    let is_whole = found.iter().any(|suggestion| {
        let end = replaced(text, &suggestion.words).unwrap_or_default();
        end.starts_with(PERSON) && fold(&end[PERSON.len_utf8()..]) == fold(suggestion.name)
    });
    if is_whole {
        return false;
    }
    let words = first.words.clone();
    complete(text, &words);
    true
}

/// The list of the pages in an editor. `before` has the words of the line before the cursor.
pub(crate) fn page_list(
    before: &str,
    cursor: Position,
    titles: &PageTitles,
) -> Option<CompletionList> {
    let (at, fragment) = query(before, PAGE)?;
    let items: Vec<CompletionItem> = pages(fragment, titles)
        .into_iter()
        .map(|page| CompletionItem {
            label: page.name.to_owned(),
            detail: None,
            select: page.words.len()..page.words.len(),
            text: page.words,
        })
        .collect();
    let from = Position::new(cursor.offset() - (before.len() - at));
    (!items.is_empty()).then_some(CompletionList {
        from,
        to: None,
        items,
        labels: Labels::Words,
        selected: 0,
    })
}

pub(crate) fn list<'a, Message: Clone + 'a>(
    typed: &str,
    names: Names<'a>,
    pick: impl Fn(String) -> Message,
) -> Element<'a, Message> {
    let found = suggestions(typed, names);
    column(found.into_iter().map(|suggestion| {
        button(
            row![
                icon(suggestion.icon).size(size::ICON_SMALL),
                line(suggestion.name).size(font_size::SMALL).width(Fill),
            ]
            .spacing(gap::XS)
            .align_y(Vertical::Center),
        )
        .padding([gap::XXS, gap::S])
        .width(Fill)
        .style(style::ghost)
        .on_press(pick(suggestion.words))
        .into()
    }))
    .into()
}

#[cfg(test)]
mod tests {
    use uuid::Uuid;

    use super::*;
    use crate::page_titles::titles;

    fn members(names: &[&str]) -> Vec<Member> {
        names
            .iter()
            .zip(2..)
            .map(|(name, id)| Member {
                id: Uuid::from_u128(id),
                name: (*name).to_owned(),
            })
            .collect()
    }

    #[test]
    fn a_mention_query_is_the_text_after_the_last_free_sign() {
        assert_eq!(query("Ask @Bo", PERSON), Some((4, "Bo")));
        assert_eq!(query("@", PERSON), Some((0, "")));
        assert_eq!(query("(@Zo", PERSON), Some((1, "Zo")));
        assert_eq!(query("ann@bob", PERSON), None);
        assert_eq!(query("No sign", PERSON), None);
        assert_eq!(query("@Bob\nnext", PERSON), None);
        assert_eq!(query(&format!("@{}", "x".repeat(41)), PERSON), None);
        assert_eq!(query("See #Hou", PAGE), Some((4, "Hou")));
        assert_eq!(query("##", PAGE), None);
    }

    #[test]
    fn enter_completes_a_name_that_is_not_complete() {
        let members = members(&["Bob", "Bob Lee", "Ann Lee"]);
        let pages = titles(&[(12, "House rules"), (14, "Paper")]);
        let names = Names {
            members: &members,
            pages: &pages,
        };
        for (typed, completed) in [
            ("Ask @an", Some("Ask @Ann Lee ")),
            ("@", Some("@Bob ")),
            ("Ask @bob", None),
            ("Ask @Ann Lee", None),
            ("Ask @Ann Lee now", None),
            ("Ask @nobody", None),
            ("No name", None),
            ("As in #hou", Some("As in #12 ")),
            ("As in #paper", Some("As in #14 ")),
            ("Ask @Ann Lee about #rul", Some("Ask @Ann Lee about #12 ")),
            ("As in #12", None),
            ("As in #12 ", None),
            ("As in #other", None),
        ] {
            let mut text = typed.to_owned();

            assert_eq!(
                complete_first(&mut text, names),
                completed.is_some(),
                "{typed}"
            );
            assert_eq!(text, completed.unwrap_or(typed));
        }
    }

    #[test]
    fn suggestions_match_the_start_of_a_name_or_of_one_of_its_words() {
        let members = members(&["Bob", "Bob Lee", "Ann Lee", "Zoë"]);
        let pages = titles(&[(12, "House rules"), (14, "Páginas")]);
        let names = |typed: &str| -> Vec<String> {
            let names = Names {
                members: &members,
                pages: &pages,
            };
            let found = suggestions(typed, names).into_iter();
            found.map(|found| found.name.to_owned()).collect()
        };

        assert_eq!(names("@bo"), ["Bob", "Bob Lee"]);
        assert_eq!(names("@LEE"), ["Bob Lee", "Ann Lee"]);
        assert_eq!(names("@zo"), ["Zoë"]);
        assert_eq!(names("@Bob L"), ["Bob Lee"]);
        assert_eq!(names("@Bob "), Vec::<String>::new());
        assert_eq!(names("@x"), Vec::<String>::new());
        assert_eq!(names("@").len(), 4);
        assert_eq!(names("#"), ["House rules", "Páginas"]);
        assert_eq!(names("#house r"), ["House rules"]);
        assert_eq!(names("#pag"), ["Páginas"]);
        assert_eq!(names("#1"), Vec::<String>::new());
    }

    #[test]
    fn a_title_that_starts_with_the_words_comes_first() {
        let pages = titles(&[(23, "20 November"), (18, "Numbers"), (19, "Series names")]);
        let names = |typed: &str| -> Vec<String> {
            let names = Names {
                members: &[],
                pages: &pages,
            };
            let found = suggestions(typed, names).into_iter();
            found.map(|found| found.name.to_owned()).collect()
        };

        assert_eq!(names("#n"), ["Numbers", "20 November", "Series names"]);
    }
}
