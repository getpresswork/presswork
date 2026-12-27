use iced::alignment::Vertical;
use iced::widget::{button, row, tooltip};
use iced::{Background, Border, Color, Element};
use presswork_editor::{Editor, RemoteCursor};
use presswork_ui::color::{Colors, mix};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::widget::text;
use presswork_ui::{font_size, size, space as gap};
use uuid::Uuid;

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::live_session::{LiveSession, Person};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Message {
    Follow(u64),
    Top(usize),
}

#[derive(Debug, Default)]
pub(crate) struct People {
    persons: Vec<Person>,
    cursors: Vec<RemoteCursor>,
    me: Option<u64>,
    following: Option<u64>,
    followed_line: Option<usize>,
    top: usize,
    requests: u64,
    scroll: Option<(u64, usize)>,
}

impl People {
    pub(crate) fn update(&mut self, message: Message) {
        match message {
            Message::Follow(connection) => {
                self.following = (self.following != Some(connection)).then_some(connection);
                self.followed_line = None;
            }
            Message::Top(line) => self.top = line,
        }
    }

    pub(crate) fn stop_following(&mut self) {
        self.following = None;
    }

    #[cfg(test)]
    pub(crate) fn following(&self) -> Option<u64> {
        self.following
    }

    pub(crate) fn cursors(&self) -> &[RemoteCursor] {
        &self.cursors
    }

    pub(crate) fn scroll(&self) -> Option<(u64, usize)> {
        self.scroll
    }

    #[cfg(test)]
    pub(crate) fn followers(&self) -> Vec<&str> {
        self.persons
            .iter()
            .filter(|person| person.following.is_some() && person.following == self.me)
            .map(|person| person.name.as_str())
            .collect()
    }

    pub(crate) fn refresh(
        &mut self,
        live: Option<&mut LiveSession>,
        editor: &Editor,
        colors: &Colors,
    ) {
        let Some(live) = live.filter(|live| live.document().is_some()) else {
            *self = Self {
                requests: self.requests,
                ..Self::default()
            };
            return;
        };
        let document = editor.document();
        let buffer = document.buffer();
        let selections: Vec<_> = document
            .selection()
            .ranges()
            .iter()
            .map(|range| (range.anchor, range.head))
            .collect();
        let top = buffer.line_start(self.top.min(buffer.line_count().saturating_sub(1)));
        live.show_presence(&selections, top, self.following);
        self.me = live.connection_id();
        self.persons = live.people();
        if self
            .following
            .is_some_and(|connection| self.person(connection).is_none())
        {
            self.following = None;
        }
        self.cursors = self
            .persons
            .iter()
            .map(|person| RemoteCursor {
                id: person.connection,
                moves: person.moves,
                name: person.name.clone(),
                color: color_of(person.user, colors),
                selections: person.selections.clone(),
            })
            .collect();
        let followed = self
            .following
            .and_then(|connection| self.person(connection))
            .and_then(|person| person.top)
            .map(|top| buffer.line_of(top));
        if followed.is_some() && followed != self.followed_line {
            self.followed_line = followed;
            self.requests += 1;
            self.scroll = followed.map(|line| (self.requests, line));
        }
    }

    fn person(&self, connection: u64) -> Option<&Person> {
        self.persons
            .iter()
            .find(|person| person.connection == connection)
    }

    pub(crate) fn view<'a>(
        &self,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Option<Element<'a, Message>> {
        if self.persons.is_empty() {
            return None;
        }
        let mut chips = row![].spacing(gap::XXS).align_y(Vertical::Center);
        for person in &self.persons {
            let followed = self.following == Some(person.connection);
            let follows_me = person.following.is_some() && person.following == self.me;
            let mut args = FluentArgs::new();
            args.set("name", person.name.clone());
            let mut words = localizer.format(
                if followed {
                    "people-stop-following"
                } else {
                    "people-follow"
                },
                &args,
            );
            if follows_me {
                words = format!("{} {words}", localizer.format("people-follows-you", &args));
            }
            let mut content = row![].spacing(gap::XXS).align_y(Vertical::Center);
            if followed {
                content = content.push(icon(Icon::Eye).size(size::ICON_SMALL));
            }
            content = content.push(text(person.name.clone()).size(font_size::SMALL));
            if follows_me {
                content = content.push(icon(Icon::ScanEye).size(size::ICON_SMALL));
            }
            let chip = button(content)
                .padding([gap::XXS, gap::S])
                .style(chip_style(color_of(person.user, colors), colors.page))
                .on_press(Message::Follow(person.connection));
            chips = chips.push(chrome::tip(chip, words, tooltip::Position::Top));
        }
        Some(chips.into())
    }
}

pub(crate) fn color_of(user: Uuid, colors: &Colors) -> Color {
    let count = colors.people.len() as u128;
    let index = usize::try_from(user.as_u128() % count).unwrap_or_default();
    colors.people[index]
}

fn chip_style(
    color: Color,
    on_color: Color,
) -> impl Fn(&iced::Theme, button::Status) -> button::Style {
    move |_, status| {
        let background = match status {
            button::Status::Hovered | button::Status::Pressed => mix(color, on_color, 0.15),
            button::Status::Active | button::Status::Disabled => color,
        };
        button::Style {
            background: Some(Background::Color(background)),
            text_color: on_color,
            border: Border {
                radius: 999.0.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

#[cfg(test)]
mod tests {
    use presswork_ui::color::{DARK, LIGHT};

    use super::*;

    #[test]
    fn each_person_keeps_one_color_in_each_theme() {
        let ann = Uuid::from_u128(0x0193_0000_0000_7000_8000_0000_0000_00a1);

        for colors in [&LIGHT, &DARK] {
            assert_eq!(color_of(ann, colors), color_of(ann, colors));
            assert!(colors.people.contains(&color_of(ann, colors)));
        }
        let users: Vec<Color> = (0..6)
            .map(|number| color_of(Uuid::from_u128(number), &LIGHT))
            .collect();
        assert!(
            users
                .iter()
                .enumerate()
                .all(|(index, color)| !users[..index].contains(color))
        );
    }

    #[test]
    fn follow_again_stops_following() {
        let mut people = People::default();

        people.update(Message::Follow(9));
        assert_eq!(people.following(), Some(9));
        people.update(Message::Follow(9));
        assert_eq!(people.following(), None);
    }
}
