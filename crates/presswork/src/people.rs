use iced::alignment::Vertical;
use iced::widget::{button, column, container, row, scrollable, space, tooltip};
use iced::{Background, Border, Color, Element, Fill};
use presswork_editor::{Editor, RemoteCursor};
use presswork_ui::avatar::{self, avatar};
use presswork_ui::color::{Colors, mix};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::widget::text;
use presswork_ui::{font_size, size, space as gap, style};
use uuid::Uuid;

use crate::chrome;
use crate::i18n::{FluentArgs, Localizer};
use crate::live_session::{LiveSession, Person};

/// With more persons, the status bar has one button that opens the list of all of them.
const NAMED: usize = 3;
const LONGEST_NAME: f32 = 120.0;
const LIST_HEIGHT: f32 = 320.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Message {
    Follow(u64),
    Top(usize),
    ToggleList,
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
            Message::ToggleList => {}
        }
    }

    pub(crate) fn stop_following(&mut self) {
        self.following = None;
    }

    #[cfg(test)]
    pub(crate) fn following(&self) -> Option<u64> {
        self.following
    }

    /// The number of the other persons.
    pub(crate) fn count(&self) -> usize {
        self.persons.len()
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

    /// Shows this person to the others in the document, and the others to this person.
    pub(crate) fn refresh(
        &mut self,
        live: Option<(&mut LiveSession, Uuid)>,
        editor: &Editor,
        colors: &Colors,
    ) {
        let Some((live, document)) = live else {
            self.clear();
            return;
        };
        let text = editor.document();
        let buffer = text.buffer();
        let selections: Vec<_> = text
            .selection()
            .ranges()
            .iter()
            .map(|range| (range.anchor, range.head))
            .collect();
        let top = buffer.line_start(self.top.min(buffer.line_count().saturating_sub(1)));
        live.show_presence(document, &selections, top, self.following);
        self.look(live, document, editor, colors);
    }

    pub(crate) fn clear(&mut self) {
        *self = Self {
            requests: self.requests,
            ..Self::default()
        };
    }

    /// Reads who is in the document. The others do not see this person.
    pub(crate) fn look(
        &mut self,
        live: &LiveSession,
        document: Uuid,
        editor: &Editor,
        colors: &Colors,
    ) {
        self.me = live.connection_id();
        self.persons = live.people(document);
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
        let buffer = editor.document().buffer();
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
        let chips = row![].spacing(gap::XXS).align_y(Vertical::Center);
        if self.persons.len() <= NAMED {
            return Some(
                chips
                    .extend(
                        self.persons
                            .iter()
                            .map(|person| self.chip(person, localizer, colors)),
                    )
                    .into(),
            );
        }
        let followed = self
            .following
            .and_then(|connection| self.person(connection))
            .map(|person| self.chip(person, localizer, colors));
        Some(chips.push(followed).push(self.group(localizer)).into())
    }

    fn chip<'a>(
        &self,
        person: &Person,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("name", person.name.clone());
        let mut words = localizer.format(
            if self.follows(person) {
                "people-stop-following"
            } else {
                "people-follow"
            },
            &args,
        );
        if self.is_followed_by(person) {
            words = format!("{} {words}", localizer.format("people-follows-you", &args));
        }
        let name =
            container(line(person.name.clone()).size(font_size::SMALL)).max_width(LONGEST_NAME);
        let content = row![]
            .push(
                self.follows(person)
                    .then(|| icon(Icon::Eye).size(size::ICON_SMALL)),
            )
            .push(name)
            .push(
                self.is_followed_by(person)
                    .then(|| icon(Icon::ScanEye).size(size::ICON_SMALL)),
            )
            .spacing(gap::XXS)
            .align_y(Vertical::Center);
        let chip = button(content)
            .padding([gap::XXS, gap::S])
            .style(chip_style(color_of(person.user, colors), colors.page))
            .on_press(Message::Follow(person.connection));
        chrome::tip(chip, words, tooltip::Position::Top)
    }

    fn group<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let mut args = FluentArgs::new();
        args.set("count", self.persons.len());
        let faces = row(self.persons[..NAMED]
            .iter()
            .map(|person| avatar(&person.name, Some(person.user.as_u128()))))
        .spacing(gap::XXS);
        args.set("more", self.persons.len() - NAMED);
        let content = row![
            faces,
            text(localizer.format("people-more", &args)).size(font_size::SMALL)
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        chrome::tip(
            button(content)
                .padding([gap::XXS, gap::XS])
                .style(style::ghost)
                .on_press(Message::ToggleList),
            localizer.format("people-all", &args),
            tooltip::Position::Top,
        )
    }

    /// The list of all persons. A click on a person starts or stops the follow mode.
    pub(crate) fn list<'a>(&self, localizer: &Localizer) -> Element<'a, Message> {
        let title = container(
            text(localizer.text("people-title"))
                .size(font_size::SMALL)
                .style(style::muted),
        )
        .padding([gap::XS, gap::S]);
        let mut persons: Vec<&Person> = self.persons.iter().collect();
        persons.sort_by_key(|person| (person.name.to_lowercase(), person.connection));
        let rows = persons.into_iter().map(|person| {
            let content = row![
                avatar(&person.name, Some(person.user.as_u128())),
                line(person.name.clone()),
            ]
            .push(
                self.is_followed_by(person)
                    .then(|| icon(Icon::ScanEye).size(size::ICON_SMALL)),
            )
            .push(space::horizontal())
            .push(
                self.follows(person)
                    .then(|| icon(Icon::Eye).size(size::ICON_SMALL)),
            )
            .spacing(gap::S)
            .align_y(Vertical::Center);
            button(content)
                .width(Fill)
                .padding([gap::XS, gap::S])
                .style(style::menu_item)
                .on_press(Message::Follow(person.connection))
                .into()
        });
        column![
            title,
            container(scrollable(column(rows)).width(Fill).style(style::scroll))
                .max_height(LIST_HEIGHT)
        ]
        .into()
    }

    fn follows(&self, person: &Person) -> bool {
        self.following == Some(person.connection)
    }

    fn is_followed_by(&self, person: &Person) -> bool {
        person.following.is_some() && person.following == self.me
    }
}

pub(crate) fn color_of(user: Uuid, colors: &Colors) -> Color {
    avatar::color_of(user.as_u128(), colors)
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
