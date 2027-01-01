use std::borrow::Cow;
use std::ops::Range;

use iced::Element;
use iced::widget::{rich_text, span};
use presswork_api::numbers_in;
use presswork_ui::widget::text;

use crate::page_titles::PageTitles;

const SCHEMES: [&str; 2] = ["https://", "http://"];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TextLink {
    Number(i64),
    Web(String),
}

fn web_links(words: &str) -> Vec<(Range<usize>, TextLink)> {
    let mut found: Vec<(Range<usize>, TextLink)> = Vec::new();
    for scheme in SCHEMES {
        for (start, _) in words.match_indices(scheme) {
            let before = words[..start].chars().next_back();
            if before.is_some_and(char::is_alphanumeric) {
                continue;
            }
            let rest = &words[start..];
            let end = rest
                .find(|character: char| {
                    character.is_whitespace() || matches!(character, '<' | '>' | '"' | '”')
                })
                .unwrap_or(rest.len());
            let mut url = &rest[..end];
            while let Some(last) = url.chars().next_back() {
                let closes = last == ')' && !url.contains('(');
                if !closes && !matches!(last, '.' | ',' | ';' | ':' | '!' | '?' | '\'') {
                    break;
                }
                url = &url[..url.len() - last.len_utf8()];
            }
            if url.len() > scheme.len() {
                found.push((start..start + url.len(), TextLink::Web(url.to_owned())));
            }
        }
    }
    found
}

fn links_in(words: &str) -> Vec<(Range<usize>, TextLink)> {
    let mut found = web_links(words);
    for (range, number) in numbers_in(words) {
        if !found.iter().any(|(web, _)| web.contains(&range.start)) {
            found.push((range, TextLink::Number(number)));
        }
    }
    found.sort_by_key(|(range, _)| range.start);
    found
}

/// The parts of a text. A link to a page has the title of the page.
fn parts<'a>(words: &'a str, pages: &PageTitles) -> Vec<(Cow<'a, str>, Option<TextLink>)> {
    let mut parts = Vec::new();
    let mut end = 0;
    for (range, link) in links_in(words) {
        if end < range.start {
            parts.push((Cow::Borrowed(&words[end..range.start]), None));
        }
        end = range.end;
        let shown = match &link {
            TextLink::Number(number) => Cow::Owned(pages.link_text(*number)),
            TextLink::Web(_) => Cow::Borrowed(&words[range]),
        };
        parts.push((shown, Some(link)));
    }
    if end < words.len() {
        parts.push((Cow::Borrowed(&words[end..]), None));
    }
    parts
}

pub(crate) fn linked_text<'a, Message: 'a>(
    words: &'a str,
    size: f32,
    pages: &PageTitles,
    on_link: impl Fn(TextLink) -> Message + 'a,
) -> Element<'a, Message> {
    let parts = parts(words, pages);
    if parts.iter().all(|(_, link)| link.is_none()) {
        return text(words).size(size).into();
    }
    let spans: Vec<_> = parts
        .into_iter()
        .map(|(words, link)| match link {
            Some(link) => span(words).underline(true).link(link),
            None => span(words),
        })
        .collect();
    rich_text(spans).size(size).on_link_click(on_link).into()
}

#[cfg(test)]
mod tests {
    use iced::{Point, mouse};
    use iced_test::simulator;

    use super::*;
    use crate::page_titles::titles;

    fn found(words: &str) -> Vec<(&str, TextLink)> {
        links_in(words)
            .into_iter()
            .map(|(range, link)| (&words[range], link))
            .collect()
    }

    fn web(url: &str) -> TextLink {
        TextLink::Web(url.to_owned())
    }

    #[test]
    fn numbers_and_web_links_are_links() {
        assert_eq!(
            found("See #12, https://typst.app/docs. Then #7"),
            [
                ("#12", TextLink::Number(12)),
                ("https://typst.app/docs", web("https://typst.app/docs")),
                ("#7", TextLink::Number(7)),
            ]
        );
        assert_eq!(found("Nothing here #x"), []);
    }

    #[test]
    fn a_web_link_stops_before_the_punctuation() {
        assert_eq!(
            found("(http://a.org/b)?"),
            [("http://a.org/b", web("http://a.org/b"))]
        );
        assert_eq!(
            found("https://a.org/b_(c)!"),
            [("https://a.org/b_(c)", web("https://a.org/b_(c)"))]
        );
        assert_eq!(found("https:// xhttps://a.org"), []);
    }

    #[test]
    fn a_number_in_a_web_link_is_a_part_of_it() {
        assert_eq!(
            found("https://a.org/#12"),
            [("https://a.org/#12", web("https://a.org/#12"))]
        );
    }

    #[test]
    fn a_link_to_a_page_shows_its_title() {
        let pages = titles(&[(12, "House rules")]);

        let shown: Vec<_> = parts("See #12 and #7.", &pages)
            .into_iter()
            .map(|(words, link)| (words.into_owned(), link.is_some()))
            .collect();

        let expected = [
            ("See ", false),
            ("#12 House rules", true),
            (" and ", false),
            ("#7", true),
            (".", false),
        ];
        assert_eq!(
            shown,
            expected.map(|(words, is_link)| (words.to_owned(), is_link))
        );
    }

    #[test]
    fn a_click_opens_the_link() {
        let mut ui = simulator(linked_text(
            "#12 is ready",
            14.0,
            &PageTitles::default(),
            |link| link,
        ));

        ui.point_at(Point::new(8.0, 8.0));
        let _ = ui.simulate([
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);

        let messages: Vec<TextLink> = ui.into_messages().collect();
        assert_eq!(messages, [TextLink::Number(12)]);
    }
}
