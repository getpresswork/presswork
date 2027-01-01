//! The tree at the left and the page at its right, as in the knowledge base of `YouTrack`.

use iced::alignment::Vertical;
use iced::widget::{button, column, container, mouse_area, responsive, row, rule, sensor, space};
use iced::{Border, Element, Fill, Length, Theme, mouse, padding};
use jiff::Timestamp;
use jiff::tz::TimeZone;
use presswork_api::WikiPage;
use presswork_i18n::dates;
use presswork_ui::color::Colors;
use presswork_ui::context_menu::{Entry, context_menu};
use presswork_ui::dialog::{Dialog, Width};
use presswork_ui::icon::{Icon, icon};
use presswork_ui::line::line;
use presswork_ui::page::{EDGE, Page};
use presswork_ui::skeleton::skeleton;
use presswork_ui::status::trouble;
use presswork_ui::theme::colors as colors_of;
use presswork_ui::widget::{group_title, note, scrollable, small_button, small_field, text};
use presswork_ui::{font, font_size, form, radius, size, space as gap, style};

use super::tree::{self, Row};
use super::{EDITOR, Message, NAME_INPUT, Named, OpenPage, Wiki, mentioned, reading};
use crate::admin_panel::{Choice, choose};
use crate::board::Hold;
use crate::i18n::{FluentArgs, Localizer};
use crate::library_keys::{Key, keys};
use crate::right_click::{self, entry};
use crate::server_dialog::{Account, Problem, problem_text};
use crate::{people, tool_header};

/// A window with less room shows the tree or the page.
const SIDE_BY_SIDE: f32 = 720.0;
const HISTORY_WIDTH: f32 = 340.0;
const INDENT: f32 = 12.0;
const WAITING_ROWS: usize = 12;
const WAITING_LINES: usize = 8;
const TREE: &str = "wiki-tree";
const PAGE: &str = "wiki-page";

impl Wiki {
    pub(crate) fn view<'a>(
        &'a self,
        localizer: &Localizer,
        colors: &'static Colors,
        account: Account,
    ) -> Element<'a, Message> {
        if self.pages.is_none()
            && let Some(problem) = &self.problem
        {
            return Page::new(localizer.text("wiki-tab"))
                .above(trouble(load_problem(problem, localizer)))
                .view();
        }
        let localizer = localizer.clone();
        responsive(move |room| {
            let narrow = room.width < SIDE_BY_SIDE;
            if narrow && self.shows_page {
                return self.page_area(narrow, &localizer, colors);
            }
            let tree = self.tree_area(room.height, &localizer, account);
            let tree = container(tree).width(Fill).height(Fill).style(style::panel);
            if narrow {
                return tree.into();
            }
            row![
                tree.width(size::PANEL),
                rule::vertical(1).style(style::hairline),
                self.page_area(narrow, &localizer, colors),
            ]
            .into()
        })
        .into()
    }

    /// The history of the open page, in the panel at its right.
    pub(crate) fn history<'a>(
        &'a self,
        localizer: &Localizer,
        colors: &Colors,
    ) -> Option<Element<'a, Message>> {
        let history = self.page.as_ref()?.history.as_ref()?;
        let history = history.view(localizer, colors).map(Message::History);
        Some(container(history).width(HISTORY_WIDTH).height(Fill).into())
    }

    fn tree_area<'a>(
        &'a self,
        height: f32,
        localizer: &Localizer,
        account: Account,
    ) -> Element<'a, Message> {
        // The name field is below the buttons, so a tooltip would cover it.
        let header = row![
            group_title(localizer.text("wiki-pages")),
            space::horizontal(),
            tool_header::action(
                Icon::Archive,
                localizer.text("archive-open"),
                Message::Archive,
                "wiki-archive",
            ),
            tool_header::action(
                Icon::Plus,
                localizer.text("wiki-new"),
                Message::New(None),
                "wiki-new",
            ),
        ]
        .spacing(gap::XS)
        .align_y(Vertical::Center);
        let header = container(header)
            .padding([0.0, gap::M])
            .center_y(size::HEADER);
        let list = if self.pages.is_some() {
            self.list(height - size::HEADER, localizer, account)
        } else {
            skeleton(WAITING_ROWS)
                .padding([gap::XS, gap::S + size::ICON_SMALL + gap::XS])
                .gap(gap::XXS)
                .view()
        };
        let list = container(list).padding([0.0, gap::XS]).height(Fill);
        let names = self.naming.is_some();
        keys(column![header, list], move |key| {
            let is_used = !names && !matches!(key, Key::Escape | Key::Words(_));
            is_used.then_some(Message::Key(key))
        })
        .into()
    }

    fn list<'a>(
        &'a self,
        height: f32,
        localizer: &Localizer,
        account: Account,
    ) -> Element<'a, Message> {
        let named = self.naming.as_ref().map(|naming| naming.of);
        let mut list = column![].spacing(gap::XXS);
        if named == Some(Named::New(None)) {
            list = list.push(self.name_field(0, localizer));
        }
        let rows = self.rows();
        let count = f32::from(u16::try_from(rows.len()).unwrap_or(u16::MAX));
        for row in rows {
            let (id, depth) = (row.page.id, row.depth);
            list = list.push(if named == Some(Named::Old(id)) {
                self.name_field(depth, localizer)
            } else {
                self.row(row, localizer, account)
            });
            if named == Some(Named::New(Some(id))) {
                list = list.push(self.name_field(depth + 1, localizer));
            }
        }
        let count = count + f32::from(u8::from(matches!(named, Some(Named::New(_)))));
        // A page that a person drops below the list goes to the top of the tree.
        let rest = (height - count * (size::ROW + gap::XXS)).max(size::ROW);
        let rest = self.drag.target(
            None,
            space().width(Fill).into(),
            Length::Fixed(rest),
            plain,
            Message::Hold,
        );
        let list = scrollable(list.push(rest)).id(TREE).height(Fill);
        let words = localizer.clone();
        let list = context_menu(list, TREE, move || {
            vec![entry(&words, Icon::Plus, "wiki-new", Message::New(None))]
        })
        .without_mark();
        let name = |id| self.find(id).map(|page| page.title.as_str());
        self.drag.with_copy(list.into(), name, Message::Hold)
    }

    fn row<'a>(
        &'a self,
        row: Row<'a>,
        localizer: &Localizer,
        account: Account,
    ) -> Element<'a, Message> {
        let Row { page, depth, .. } = row;
        let id = page.id;
        let fold: Element<'a, Message> = if row.has_below {
            let chevron = if row.is_open {
                Icon::ChevronDown
            } else {
                Icon::ChevronRight
            };
            button(icon(chevron).size(size::ICON_SMALL).style(style::muted))
                .padding(0)
                .style(style::ghost)
                .on_press(Message::Fold(id))
                .into()
        } else {
            space().width(size::ICON_SMALL).into()
        };
        let content = row![fold, line(page.title.as_str()).width(Fill)]
            .spacing(gap::XS)
            .align_y(Vertical::Center);
        let content = container(content)
            .padding(padding::left(indent(depth)).right(gap::S))
            .center_y(Fill);
        let hand = if self.drag.dragged().is_some() {
            mouse::Interaction::Grabbing
        } else {
            mouse::Interaction::Pointer
        };
        let content = mouse_area(content)
            .on_press(Message::Hold(Hold::Grab(id)))
            .interaction(hand);
        let look = if self.page.as_ref().is_some_and(|open| open.id == id) {
            selected
        } else if self.drag.is_over(Some(id)) {
            hovered
        } else {
            plain
        };
        let content = self.drag.target(
            Some(id),
            content.into(),
            Length::Fixed(size::ROW),
            look,
            Message::Hold,
        );
        let may_delete =
            account.administers || (page.created_by.is_some() && page.created_by == account.id);
        right_click::row_menu(content, id, localizer, move |localizer| {
            entries(page, may_delete, localizer)
        })
    }

    fn name_field<'a>(&'a self, depth: u16, localizer: &Localizer) -> Element<'a, Message> {
        let title = self
            .naming
            .as_ref()
            .map_or("", |naming| naming.title.as_str());
        let field = small_field(&localizer.text("wiki-name"), title)
            .id(NAME_INPUT)
            .on_input(Message::Name)
            .on_submit(Message::SaveName);
        container(field)
            .padding(padding::left(indent(depth) + size::ICON_SMALL).right(gap::XXS))
            .into()
    }

    fn page_area<'a>(
        &'a self,
        narrow: bool,
        localizer: &Localizer,
        colors: &'static Colors,
    ) -> Element<'a, Message> {
        let wrong = self.refusal.as_ref().or(self.problem.as_ref());
        let wrong = wrong.map(|problem| trouble(problem_text(problem, localizer)));
        let page = self.page.as_ref();
        let Some((open, page)) = page.and_then(|open| Some((open, self.find(open.id)?))) else {
            return self.no_page(wrong, localizer);
        };
        let history = tool_header::action(
            Icon::History,
            localizer.text("wiki-history"),
            Message::ShowHistory,
            "wiki-history",
        );
        let (words, message) = if open.writes {
            ("wiki-done", Message::Done)
        } else {
            ("wiki-edit", Message::Edit(page.id))
        };
        let area = Page::new(page.title.clone())
            .above(note(format!(
                "#{} · {}",
                page.number,
                changed(page, localizer)
            )))
            .above_maybe(wrong);
        let change = small_button(localizer.text(words), style::secondary).on_press(message);
        let controls = row![change, history]
            .spacing(gap::S)
            .align_y(Vertical::Center);
        let area = area.control(controls);
        let area = if open.writes {
            area.push(editor(open, localizer, colors)).still()
        } else {
            area.push(reader(open, self.width, localizer))
                .push_maybe(mentioned::view(&open.mentions, localizer))
                .named(PAGE)
        };
        if !narrow {
            return area.view();
        }
        let back = container(back_button(localizer))
            .padding([0.0, gap::S])
            .center_y(size::HEADER);
        column![back, area.view()].into()
    }

    fn no_page<'a>(
        &'a self,
        wrong: Option<Element<'a, Message>>,
        localizer: &Localizer,
    ) -> Element<'a, Message> {
        let content: Element<'a, Message> = if self.pages.is_none() {
            skeleton(WAITING_LINES).gap(gap::M).view()
        } else {
            column![
                text(localizer.text("wiki-empty")).style(style::muted),
                small_button(localizer.text("wiki-new"), style::secondary)
                    .on_press(Message::New(None)),
            ]
            .spacing(gap::M)
            .into()
        };
        container(column![].push(wrong).push(content).spacing(gap::M))
            .padding(EDGE)
            .width(Fill)
            .height(Fill)
            .into()
    }

    /// The question where a page goes. The keyboard can do here what a drag does.
    pub(crate) fn place_view<'a>(&'a self, localizer: &Localizer) -> Option<Element<'a, Message>> {
        let moving = self.moving?;
        let mut args = FluentArgs::new();
        args.set("name", self.find(moving.page)?.title.clone());
        let mut places = vec![Choice {
            value: None,
            name: localizer.text("wiki-move-top"),
        }];
        places.extend(
            tree::places(self.known(), moving.page)
                .into_iter()
                .map(|(page, name)| Choice {
                    value: Some(page),
                    name,
                }),
        );
        let selected = places.iter().find(|place| place.value == moving.below);
        let selected = selected.cloned();
        let choice = choose(places, selected, Message::MoveBelow);
        let dialog = Dialog::new(localizer.format("wiki-move-title", &args), Width::Question)
            .push(form::line(localizer.text("wiki-move-below"), choice))
            .leave(localizer.text("wiki-move-cancel"), Message::CancelMove)
            .main(localizer.text("wiki-move-confirm"), Message::Move);
        Some(dialog.view())
    }
}

fn indent(depth: u16) -> f32 {
    gap::S + f32::from(depth) * INDENT
}

fn entries(page: &WikiPage, may_delete: bool, localizer: &Localizer) -> Vec<Entry<Message>> {
    let id = page.id;
    let mut entries = vec![
        right_click::open(localizer, Message::Open(id)),
        entry(localizer, Icon::Pencil, "wiki-edit", Message::Edit(id)).keys("F4"),
        entry(
            localizer,
            Icon::Plus,
            "wiki-new-below",
            Message::New(Some(id)),
        )
        .group(),
        entry(
            localizer,
            Icon::TextCursorInput,
            "wiki-rename",
            Message::Rename(id),
        )
        .keys("F2"),
        entry(
            localizer,
            Icon::FolderInput,
            "wiki-move",
            Message::AskMove(id),
        ),
        entry(
            localizer,
            Icon::Copy,
            "wiki-copy-name",
            Message::Copy(page.title.clone()),
        ),
    ];
    if may_delete {
        let delete = entry(
            localizer,
            Icon::Trash2,
            "archive-delete",
            Message::Delete(id),
        );
        entries.push(delete.group());
    }
    entries
}

fn editor<'a>(
    open: &'a OpenPage,
    localizer: &Localizer,
    colors: &'static Colors,
) -> Element<'a, Message> {
    let Some(editor) = &open.editor else {
        return skeleton(WAITING_LINES).gap(gap::M).view();
    };
    // The start of a link is wrong until the person selects the page.
    let problem = open.reading.problem().filter(|_| open.suggested.is_none());
    let marks = problem.map(|_| open.reading.marks(editor));
    let text = presswork_editor::view(editor, colors, Message::Editor)
        .id(EDITOR)
        .autofocus(true)
        .marks(marks.unwrap_or_default())
        .remote_cursors(open.people.cursors())
        .on_view(|line| Message::People(people::Message::Top(line)))
        .scroll_to(open.people.scroll())
        .completions(open.suggested.as_ref())
        .on_complete(Message::Complete);
    // The problem is below the text, so the text does not move while a person writes.
    let wrong = problem.map(|problem| trouble(wrong_text(&problem.message, localizer)));
    column![container(text).height(Fill)]
        .push(wrong)
        .spacing(gap::S)
        .into()
}

fn reader<'a>(
    open: &'a OpenPage,
    width: Option<f32>,
    localizer: &Localizer,
) -> Element<'a, Message> {
    let drawn = open.reading.view(width.unwrap_or(reading::WIDTH));
    let content: Element<'a, Message> = match (&open.editor, open.reading.problem(), drawn) {
        // A person who writes makes short errors. The others do not see them.
        (Some(_), None, Some(drawn)) => drawn,
        (Some(_), Some(_), Some(drawn)) if open.people.count() > 0 => drawn,
        (Some(editor), Some(problem), _) => {
            let source = editor.document().buffer().text().to_string();
            column![
                trouble(wrong_text(&problem.message, localizer)),
                text(source).font(font::MONO),
            ]
            .spacing(gap::M)
            .into()
        }
        _ => skeleton(WAITING_LINES).gap(gap::M).view(),
    };
    // The first line is where the editor has it.
    let content = container(content)
        .padding(padding::top(gap::L))
        .width(Fill)
        .max_width(reading::WIDTH);
    let content = sensor(content).on_resize(Message::Resized);
    let Some(editor) = &open.editor else {
        return content.into();
    };
    let (id, words) = (open.id, localizer.clone());
    context_menu(content, PAGE, move || {
        let source = editor.document().buffer().text().to_string();
        vec![
            entry(&words, Icon::Pencil, "wiki-edit", Message::Edit(id)).keys("F4"),
            entry(&words, Icon::Copy, "wiki-copy-text", Message::Copy(source)),
        ]
    })
    .without_mark()
    .into()
}

fn wrong_text(message: &str, localizer: &Localizer) -> String {
    let mut args = FluentArgs::new();
    args.set("message", message.to_owned());
    localizer.format("wiki-problem", &args)
}

fn changed(page: &WikiPage, localizer: &Localizer) -> String {
    let (now, zone) = (Timestamp::now(), TimeZone::system());
    let mut args = FluentArgs::new();
    args.set(
        "date",
        dates::day_and_time(localizer, page.changed_at, now, &zone),
    );
    let person = page.changed_by_name.clone();
    args.set("person", person.unwrap_or_else(|| "none".to_owned()));
    localizer.format("wiki-changed", &args)
}

fn load_problem(problem: &Problem, localizer: &Localizer) -> String {
    match problem {
        Problem::Status(404 | 405) => localizer.text("wiki-old-server"),
        other => problem_text(other, localizer),
    }
}

fn back_button<'a>(localizer: &Localizer) -> Element<'a, Message> {
    let label = row![
        icon(Icon::ArrowLeft).size(size::ICON_SMALL),
        text(localizer.text("wiki-back")).size(font_size::SMALL)
    ]
    .spacing(gap::XS)
    .align_y(Vertical::Center);
    button(label)
        .padding([gap::XS, gap::S])
        .style(style::ghost)
        .on_press(Message::Back)
        .into()
}

fn plain(_: &Theme) -> container::Style {
    container::Style {
        border: Border {
            radius: radius::SMALL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

fn hovered(theme: &Theme) -> container::Style {
    plain(theme).background(colors_of(theme).hover)
}

fn selected(theme: &Theme) -> container::Style {
    plain(theme).background(colors_of(theme).accent_soft)
}
