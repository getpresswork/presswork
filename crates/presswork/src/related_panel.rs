use std::ops::Range;

use iced::widget::{button, column, container};
use iced::{Element, Fill};
use presswork_editor::Editor;
use presswork_typst::citation_keys;
use presswork_ui::widget::scrollable;
use presswork_ui::widget::text;
use presswork_ui::{font, font_size, size, skeleton, space as gap, style};
use uuid::Uuid;

use crate::i18n::{FluentArgs, Localizer};
use crate::tool_header;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 8] = [
    "related-toggle",
    "related-title",
    "related-section",
    "related-start",
    "related-tickets",
    "related-references",
    "related-citations",
    "related-empty",
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Message {
    Toggle,
    Ticket(Uuid),
    Number(i64),
    Citation(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Heading {
    pub(crate) start: usize,
    pub(crate) level: usize,
    pub(crate) title: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) label: String,
    /// The second line. It is empty until the server gives it.
    pub(crate) detail: Option<String>,
    pub(crate) action: Message,
}

#[derive(Debug, Default)]
pub(crate) struct Related {
    pub(crate) section: Option<String>,
    pub(crate) tickets: Vec<Item>,
    pub(crate) references: Vec<Item>,
    pub(crate) citations: Vec<Item>,
}

pub(crate) fn headings(text: &str) -> Vec<Heading> {
    let mut found = Vec::new();
    let mut start = 0;
    for line in text.split_inclusive('\n') {
        let trimmed = line.trim_start();
        let level = trimmed
            .chars()
            .take_while(|character| *character == '=')
            .count();
        let rest = &trimmed[level..];
        if level > 0 && (rest.starts_with([' ', '\t']) || rest.trim().is_empty()) {
            found.push(Heading {
                start,
                level,
                title: rest.trim().to_owned(),
            });
        }
        start += line.len();
    }
    found
}

pub(crate) fn section(
    headings: &[Heading],
    length: usize,
    offset: usize,
) -> (Range<usize>, Option<&Heading>) {
    let Some(index) = headings.iter().rposition(|heading| heading.start <= offset) else {
        let end = headings.first().map_or(length, |heading| heading.start);
        return (0..end, None);
    };
    let heading = &headings[index];
    let end = headings[index + 1..]
        .iter()
        .find(|next| next.level <= heading.level)
        .map_or(length, |next| next.start);
    (heading.start..end, Some(heading))
}

#[derive(Debug, Default)]
pub(crate) struct RelatedPanel {
    open: bool,
    version: Option<(u64, u64)>,
    length: usize,
    headings: Vec<Heading>,
    citations: Vec<(Range<usize>, String)>,
}

impl RelatedPanel {
    pub(crate) fn is_open(&self) -> bool {
        self.open
    }

    pub(crate) fn toggle(&mut self) {
        self.open = !self.open;
    }

    pub(crate) fn refresh(&mut self, editor: &Editor) {
        if !self.open {
            return;
        }
        let version = Some((editor.id(), editor.revision()));
        if self.version == version {
            return;
        }
        self.version = version;
        let text = editor.document().buffer().to_string();
        self.length = text.len();
        self.headings = headings(&text);
        self.citations = citation_keys(&text);
    }

    pub(crate) fn section_at(&self, offset: usize) -> (Range<usize>, Option<&Heading>) {
        section(&self.headings, self.length, offset)
    }

    pub(crate) fn citations_in(&self, range: &Range<usize>) -> Vec<&str> {
        let mut keys: Vec<&str> = Vec::new();
        for (at, key) in &self.citations {
            if range.contains(&at.start) && !keys.contains(&key.as_str()) {
                keys.push(key);
            }
        }
        keys
    }

    pub(crate) fn view<'a>(related: Related, localizer: &Localizer) -> Element<'a, Message> {
        let place = match &related.section {
            Some(title) => {
                let mut args = FluentArgs::new();
                args.set("title", title.clone());
                localizer.format("related-section", &args)
            }
            None => localizer.text("related-start"),
        };
        let header = tool_header::view(
            localizer,
            "related",
            localizer.text("related-title"),
            Vec::new(),
            Message::Toggle,
        );
        let mut content = column![tool_header::inset(
            text(place).size(font_size::SMALL).style(style::muted)
        )]
        .spacing(gap::S);
        let groups = [
            ("related-tickets", related.tickets),
            ("related-references", related.references),
            ("related-citations", related.citations),
        ];
        let mut empty = true;
        for (title, items) in groups {
            if items.is_empty() {
                continue;
            }
            empty = false;
            let mut group = column![tool_header::inset(
                text(localizer.text(title))
                    .size(font_size::SMALL)
                    .font(font::UI_SEMIBOLD)
            )]
            .spacing(gap::XXS);
            for item in items {
                group = group.push(
                    button(
                        column![
                            text(item.label)
                                .size(font_size::SMALL)
                                .font(font::UI_MEDIUM),
                            item.detail.map_or_else(skeleton::line, |detail| {
                                text(detail)
                                    .size(font_size::SMALL)
                                    .style(style::muted)
                                    .into()
                            }),
                        ]
                        .spacing(gap::XXS),
                    )
                    .padding([gap::XS, gap::S])
                    .width(Fill)
                    .style(style::list_item(false))
                    .on_press(item.action),
                );
            }
            content = content.push(group);
        }
        if empty {
            content = content.push(tool_header::inset(
                text(localizer.text("related-empty"))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ));
        }
        container(
            column![tool_header::inset(header), scrollable(content).height(Fill)].spacing(gap::S),
        )
        .padding(tool_header::AROUND_LISTS)
        .width(size::PANEL)
        .height(Fill)
        .style(style::page)
        .into()
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;

    const TEXT: &str = "Intro @start.\n= Paper and ink\nGood paper. @gutenberg\n== Weights\nHeavy. @gutenberg @weights\n= Binding\nGlue.\n";

    #[test]
    fn each_text_of_the_panel_is_in_the_english_messages() {
        let localizer = Localizer::english();

        for id in TEXT_IDS {
            assert_ne!(localizer.text(id), id, "{id} has no English text");
        }
    }

    #[test]
    fn headings_are_lines_with_equal_signs() {
        let all = headings(TEXT);
        let found: Vec<(usize, &str)> = all
            .iter()
            .map(|heading| (heading.level, heading.title.as_str()))
            .collect();

        assert_eq!(
            found,
            [(1, "Paper and ink"), (2, "Weights"), (1, "Binding")]
        );
        assert_eq!(headings("==no space\n a == b\n"), []);
    }

    #[test]
    fn a_section_ends_at_the_next_heading_of_the_same_level_or_higher() {
        let found = headings(TEXT);
        let at = |words: &str| TEXT.find(words).unwrap();
        let title = |offset: usize| {
            let (range, heading) = section(&found, TEXT.len(), offset);
            (&TEXT[range], heading.map(|heading| heading.title.as_str()))
        };

        assert_eq!(title(at("Intro")), ("Intro @start.\n", None));
        assert_eq!(
            title(at("Good")),
            (
                "= Paper and ink\nGood paper. @gutenberg\n== Weights\nHeavy. @gutenberg @weights\n",
                Some("Paper and ink")
            )
        );
        assert_eq!(title(at("Heavy")).1, Some("Weights"));
        assert_eq!(title(at("Glue")), ("= Binding\nGlue.\n", Some("Binding")));
        assert_eq!(section(&[], 10, 4).0, 0..10);
    }

    #[test]
    fn the_citations_of_a_section_come_one_time_each() {
        let mut panel = RelatedPanel::default();
        panel.toggle();
        panel.refresh(&Editor::new(TEXT));
        let (range, _) = panel.section_at(TEXT.find("Good").unwrap());

        assert_eq!(panel.citations_in(&range), ["gutenberg", "weights"]);
    }

    #[test]
    fn a_closed_panel_does_not_read_the_text() {
        let mut panel = RelatedPanel::default();
        panel.refresh(&Editor::new(TEXT));

        assert_eq!(panel.citations_in(&(0..TEXT.len())), Vec::<&str>::new());
    }

    #[test]
    fn the_panel_shows_each_group_and_an_empty_panel_says_so() {
        let localizer = Localizer::english();
        let related = Related {
            section: Some("Paper and ink".to_owned()),
            tickets: vec![Item {
                label: "#12 “four”".to_owned(),
                detail: Some("Which number?".to_owned()),
                action: Message::Ticket(Uuid::from_u128(1)),
            }],
            references: Vec::new(),
            citations: vec![Item {
                label: "@gutenberg".to_owned(),
                detail: Some("Not in the library".to_owned()),
                action: Message::Citation("gutenberg".to_owned()),
            }],
        };

        let mut ui = simulator(RelatedPanel::view(related, &localizer));
        for words in [
            "Related",
            "In Paper and ink",
            "Tickets on this text",
            "#12 “four”",
            "Citations",
            "@gutenberg",
        ] {
            assert!(ui.find(words).is_ok(), "{words} is not shown");
        }
        assert!(ui.find("Tasks and tickets in comments").is_err());
        ui.click("@gutenberg").unwrap();
        assert_eq!(
            ui.into_messages().collect::<Vec<_>>(),
            [Message::Citation("gutenberg".to_owned())]
        );

        let empty = simulator(RelatedPanel::view(Related::default(), &localizer))
            .find("Nothing in this part relates to tickets, tasks, or sources yet.")
            .is_ok();
        assert!(empty);
    }

    #[test]
    fn the_hide_button_closes_the_panel() {
        let mut ui = simulator(RelatedPanel::view(
            Related::default(),
            &Localizer::english(),
        ));

        ui.click(iced_test::selector::id(tool_header::hide_id("related")))
            .unwrap();

        assert_eq!(ui.into_messages().collect::<Vec<_>>(), [Message::Toggle]);
    }
}
