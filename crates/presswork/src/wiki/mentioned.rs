//! The places that mention a page, below its text.

use iced::alignment::Vertical;
use iced::widget::{button, column, container, row};
use iced::{Element, Fill};
use presswork_api::{Mention, MentionPlace};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::page::Section;
use presswork_ui::{size, space as gap, style};

use super::Message;
use super::reading::WIDTH;
use crate::i18n::Localizer;

/// Nothing if no place mentions the page.
pub(super) fn view<'a>(
    mentions: &'a [Mention],
    localizer: &Localizer,
) -> Option<Element<'a, Message>> {
    if mentions.is_empty() {
        return None;
    }
    let rows = mentions.iter().map(|mention| {
        let (sign, name, detail) = words(mention);
        let content = row![
            icon(sign).size(size::ICON_SMALL).style(style::muted),
            line(name),
            line(detail).width(Fill).style(style::muted),
        ]
        .spacing(gap::S)
        .align_y(Vertical::Center);
        button(content)
            .width(Fill)
            .padding([gap::XS, gap::S])
            .style(style::list_item(false))
            .on_press(Message::Mentioned(mention.place.clone()))
            .into()
    });
    let places =
        Section::new(localizer.text("wiki-mentioned-in")).push(column(rows).spacing(gap::XXS));
    Some(container(places).width(Fill).max_width(WIDTH).into())
}

fn words(mention: &Mention) -> (Icon, String, String) {
    let author = mention.author_name.clone().unwrap_or_default();
    match &mention.place {
        MentionPlace::Page { title, .. } => {
            (Icon::NotebookText, title.clone(), mention.excerpt.clone())
        }
        MentionPlace::Task {
            number,
            title,
            project_name,
        } => (
            Icon::CircleCheck,
            format!("#{number} {title}"),
            project_name.clone(),
        ),
        MentionPlace::Ticket {
            number,
            quote,
            project_name,
        } => (
            Icon::MessageSquareText,
            format!("#{number} “{quote}”"),
            project_name.clone(),
        ),
        // A direct conversation has no name.
        MentionPlace::Message { channel_name, .. } if channel_name.is_empty() => {
            (Icon::MessagesSquare, author, mention.excerpt.clone())
        }
        MentionPlace::Message { channel_name, .. } => (
            Icon::MessagesSquare,
            channel_name.clone(),
            format!("{author}: {}", mention.excerpt),
        ),
    }
}
