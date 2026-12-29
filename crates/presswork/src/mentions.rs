use iced::alignment::Vertical;
use iced::widget::{button, column, row};
use iced::{Element, Fill};
use presswork_api::Member;
use presswork_ui::icon::{Icon, icon};
use presswork_ui::widget::text;
use presswork_ui::{font_size, size, space as gap, style};
use uuid::Uuid;

const MAX_QUERY: usize = 40;
const MAX_SUGGESTIONS: usize = 5;

fn query(text: &str) -> Option<(usize, &str)> {
    let at = text.rfind('@')?;
    if text[..at]
        .chars()
        .next_back()
        .is_some_and(char::is_alphanumeric)
    {
        return None;
    }
    let fragment = &text[at + 1..];
    (!fragment.contains('\n') && fragment.chars().count() <= MAX_QUERY).then_some((at, fragment))
}

fn suggestions<'a>(fragment: &str, members: &'a [Member]) -> Vec<&'a Member> {
    let wanted = fragment.to_lowercase();
    let done = wanted.ends_with(' ')
        && members
            .iter()
            .any(|member| member.name.to_lowercase() == wanted.trim_end());
    if done {
        return Vec::new();
    }
    members
        .iter()
        .filter(|member| {
            let name = member.name.to_lowercase();
            name.starts_with(&wanted)
                || name
                    .split_whitespace()
                    .any(|word| word.starts_with(&wanted))
        })
        .take(MAX_SUGGESTIONS)
        .collect()
}

pub(crate) fn complete(text: &mut String, member: &Member) {
    if let Some((at, _)) = query(text) {
        text.truncate(at);
        text.push('@');
        text.push_str(&member.name);
        text.push(' ');
    }
}

/// Completes the name with the first suggestion. A name that is complete stays as it is.
pub(crate) fn complete_first(text: &mut String, members: &[Member]) -> bool {
    let Some((_, fragment)) = query(text) else {
        return false;
    };
    let found = suggestions(fragment, members);
    let whole = found
        .iter()
        .any(|member| member.name.to_lowercase() == fragment.to_lowercase());
    match found.first() {
        Some(member) if !whole => {
            complete(text, member);
            true
        }
        _ => false,
    }
}

pub(crate) fn list<'a, Message: Clone + 'a>(
    typed: &str,
    members: &'a [Member],
    pick: impl Fn(Uuid) -> Message,
) -> Element<'a, Message> {
    let found: Vec<&Member> = query(typed)
        .into_iter()
        .flat_map(|(_, fragment)| suggestions(fragment, members))
        .collect();
    column(found.into_iter().map(|member| {
        button(
            row![
                icon(Icon::AtSign).size(size::ICON_SMALL),
                text(member.name.as_str()).size(font_size::SMALL)
            ]
            .spacing(gap::XS)
            .align_y(Vertical::Center),
        )
        .padding([gap::XXS, gap::S])
        .width(Fill)
        .style(style::ghost)
        .on_press(pick(member.id))
        .into()
    }))
    .into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_mention_query_is_the_text_after_the_last_free_at_sign() {
        assert_eq!(query("Ask @Bo"), Some((4, "Bo")));
        assert_eq!(query("@"), Some((0, "")));
        assert_eq!(query("(@Zo"), Some((1, "Zo")));
        assert_eq!(query("ann@bob"), None);
        assert_eq!(query("No sign"), None);
        assert_eq!(query("@Bob\nnext"), None);
        assert_eq!(query(&format!("@{}", "x".repeat(41))), None);
    }

    #[test]
    fn enter_completes_a_name_that_is_not_complete() {
        let members: Vec<Member> = ["Bob", "Bob Lee", "Ann Lee"]
            .into_iter()
            .zip(2..)
            .map(|(name, id)| Member {
                id: Uuid::from_u128(id),
                name: name.to_owned(),
            })
            .collect();
        for (typed, completed) in [
            ("Ask @an", Some("Ask @Ann Lee ")),
            ("@", Some("@Bob ")),
            ("Ask @bob", None),
            ("Ask @Ann Lee", None),
            ("Ask @Ann Lee now", None),
            ("Ask @nobody", None),
            ("No name", None),
        ] {
            let mut text = typed.to_owned();

            assert_eq!(complete_first(&mut text, &members), completed.is_some());
            assert_eq!(text, completed.unwrap_or(typed));
        }
    }

    #[test]
    fn suggestions_match_the_start_of_a_name_or_of_one_of_its_words() {
        let members: Vec<Member> = ["Bob", "Bob Lee", "Ann Lee", "Zoë"]
            .into_iter()
            .zip(2..)
            .map(|(name, id)| Member {
                id: Uuid::from_u128(id),
                name: name.to_owned(),
            })
            .collect();
        let names = |fragment: &str| -> Vec<String> {
            suggestions(fragment, &members)
                .into_iter()
                .map(|member| member.name.clone())
                .collect()
        };

        assert_eq!(names("bo"), ["Bob", "Bob Lee"]);
        assert_eq!(names("LEE"), ["Bob Lee", "Ann Lee"]);
        assert_eq!(names("zo"), ["Zoë"]);
        assert_eq!(names("Bob L"), ["Bob Lee"]);
        assert_eq!(names("Bob "), Vec::<String>::new());
        assert_eq!(names("x"), Vec::<String>::new());
        assert_eq!(names("").len(), 4);
    }
}
