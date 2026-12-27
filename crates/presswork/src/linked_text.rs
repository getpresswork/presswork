use std::ops::Range;

use iced::Element;
use iced::widget::{rich_text, span};
use presswork_api::numbers_in;
use presswork_ui::widget::text;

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

pub(crate) fn linked_text<'a, Message: 'a>(
    words: &'a str,
    size: f32,
    on_link: impl Fn(TextLink) -> Message + 'a,
) -> Element<'a, Message> {
    let links = links_in(words);
    if links.is_empty() {
        return text(words).size(size).into();
    }
    let mut spans = Vec::new();
    let mut end = 0;
    for (range, link) in links {
        if end < range.start {
            spans.push(span(&words[end..range.start]));
        }
        end = range.end;
        spans.push(span(&words[range]).underline(true).link(link));
    }
    if end < words.len() {
        spans.push(span(&words[end..]));
    }
    rich_text(spans).size(size).on_link_click(on_link).into()
}

#[cfg(test)]
mod tests {
    use iced::{Point, mouse};
    use iced_test::simulator;

    use super::*;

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
    fn a_click_opens_the_link() {
        let mut ui = simulator(linked_text("#12 is ready", 14.0, |link| link));

        ui.point_at(Point::new(8.0, 8.0));
        let _ = ui.simulate([
            iced::Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)),
            iced::Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)),
        ]);

        let messages: Vec<TextLink> = ui.into_messages().collect();
        assert_eq!(messages, [TextLink::Number(12)]);
    }
}
