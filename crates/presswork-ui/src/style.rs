use iced::overlay::menu;
use iced::widget::slider as bar;
use iced::widget::{
    button, checkbox, container, pick_list, rule, scrollable, text, text_editor, text_input,
};
use iced::{Background, Border, Color, Shadow, Theme};

use crate::color::{Colors, mix};
use crate::theme::colors;
use crate::{radius, size};

const BADGE_TINT: f32 = 0.14;
const SKELETON_TINT: f32 = 0.1;
const NOTICE_HOVER_TINT: f32 = 0.2;
const NOTICE_PRESSED_TINT: f32 = 0.28;
const PRESSED_TINT: f32 = 0.1;
const PRESSED_FILL: f32 = 0.2;
const PRESSED_CLOSE: f32 = 0.9;
const POPUP_SHADOW: f32 = 0.16;
const SCRIM: f32 = 0.32;
const FIELD_SELECTION: f32 = 0.28;
const SCROLL_HANDLE: f32 = 0.22;
const SCROLL_HANDLE_USED: f32 = 0.42;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Neutral,
    Accent,
    Danger,
    Warning,
    Success,
    Info,
}

impl Tone {
    fn color(self, colors: &Colors) -> Color {
        match self {
            Self::Neutral => colors.ink_muted,
            Self::Accent => colors.accent,
            Self::Danger => colors.danger,
            Self::Warning => colors.warning,
            Self::Success => colors.success,
            Self::Info => colors.info,
        }
    }
}

#[must_use]
pub fn page(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    surface(colors.page, colors)
}

/// The surface of a panel beside the text.
#[must_use]
pub fn panel(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    surface(colors.panel, colors)
}

#[must_use]
pub fn chrome(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    surface(colors.chrome, colors)
}

#[must_use]
pub fn paper(theme: &Theme) -> container::Style {
    container::Style {
        border: Border {
            color: colors(theme).rule,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

#[must_use]
pub fn mark(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(colors(theme).accent_fill.into()),
        border: Border {
            radius: radius::SMALL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// A bar in the place of a line of text that is not there yet.
#[must_use]
pub fn skeleton(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    container::Style {
        background: Some(mix(colors.page, colors.ink, SKELETON_TINT).into()),
        border: Border {
            radius: radius::SMALL.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// A part of a bar that shows progress.
pub fn track(reached: bool) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let colors = colors(theme);
        let color = if reached {
            colors.ink_muted
        } else {
            colors.rule_strong
        };
        container::Style {
            background: Some(color.into()),
            border: Border {
                radius: radius::SMALL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}

pub fn badge(tone: Tone) -> impl Fn(&Theme) -> container::Style {
    move |theme| {
        let colors = colors(theme);
        let color = tone.color(colors);
        container::Style {
            text_color: Some(color),
            background: Some(mix(colors.page, color, BADGE_TINT).into()),
            border: Border {
                radius: radius::SMALL.into(),
                ..Border::default()
            },
            ..container::Style::default()
        }
    }
}

pub fn notice(tone: Tone) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = colors(theme);
        let color = tone.color(colors);
        let (tint, text_color) = match status {
            button::Status::Hovered => (NOTICE_HOVER_TINT, color),
            button::Status::Pressed => (NOTICE_PRESSED_TINT, colors.ink),
            button::Status::Active | button::Status::Disabled => (BADGE_TINT, color),
        };
        button::Style {
            background: Some(mix(colors.page, color, tint).into()),
            text_color,
            border: Border {
                radius: radius::SMALL.into(),
                ..Border::default()
            },
            ..button::Style::default()
        }
    }
}

#[must_use]
pub fn hairline(theme: &Theme) -> rule::Style {
    rule::Style {
        color: colors(theme).rule,
        radius: 0.0.into(),
        fill_mode: rule::FillMode::Full,
        snap: true,
    }
}

#[must_use]
pub fn muted(theme: &Theme) -> text::Style {
    text::Style {
        color: Some(colors(theme).ink_muted),
    }
}

pub fn tone(tone: Tone) -> impl Fn(&Theme) -> text::Style {
    move |theme| text::Style {
        color: Some(tone.color(colors(theme))),
    }
}

pub fn tab(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = colors(theme);
        let (background, text_color) = match (selected, status) {
            (true, _) => (Some(colors.accent_soft), colors.ink),
            (false, button::Status::Hovered) => (Some(colors.hover), colors.ink),
            (false, button::Status::Pressed) => (Some(pressed(colors)), colors.ink),
            (false, button::Status::Disabled) => (None, colors.ink_faint),
            (false, button::Status::Active) => (None, colors.ink_muted),
        };
        button::Style {
            background: background.map(Background::Color),
            text_color,
            border: Border {
                color: colors.accent_line,
                width: if selected { 1.0 } else { 0.0 },
                radius: radius::MEDIUM.into(),
            },
            shadow: Shadow::default(),
            snap: true,
        }
    }
}

#[must_use]
pub fn ghost(theme: &Theme, status: button::Status) -> button::Style {
    tab(false)(theme, status)
}

pub fn strip(open: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = colors(theme);
        if !open {
            return tab(false)(theme, status);
        }
        button::Style {
            background: Some(colors.accent_soft.into()),
            text_color: accent_text(theme),
            ..tab(false)(theme, status)
        }
    }
}

fn accent_text(theme: &Theme) -> Color {
    tone(Tone::Accent)(theme).color.unwrap_or(colors(theme).ink)
}

#[must_use]
pub fn danger(theme: &Theme, status: button::Status) -> button::Style {
    let danger = colors(theme).danger;
    let secondary = secondary(theme, status);
    let text_color = match status {
        button::Status::Pressed => secondary.text_color,
        _ => danger,
    };
    button::Style {
        text_color,
        border: Border {
            color: danger,
            ..secondary.border
        },
        ..secondary
    }
}

#[must_use]
pub fn link(theme: &Theme, status: button::Status) -> button::Style {
    let ghost = ghost(theme, status);
    let text_color = match status {
        // The accent is hard to read on the pressed color.
        button::Status::Disabled | button::Status::Pressed => ghost.text_color,
        _ => accent_text(theme),
    };
    button::Style {
        text_color,
        ..ghost
    }
}

pub fn list_item(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, status| {
        let colors = colors(theme);
        let (background, text_color) = match (selected, status) {
            (true, _) => (Some(colors.accent_soft), colors.ink),
            (false, button::Status::Hovered) => (Some(colors.hover), colors.ink),
            (false, button::Status::Pressed) => (Some(pressed(colors)), colors.ink),
            (false, button::Status::Disabled) => (None, colors.ink_faint),
            (false, button::Status::Active) => (None, colors.ink),
        };
        button::Style {
            border: Border {
                radius: radius::SMALL.into(),
                ..Border::default()
            },
            ..flat(background, text_color)
        }
    }
}

/// A row that a click does not open or select. Its text and its buttons stay clear.
pub fn still_item(selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |theme, _| list_item(selected)(theme, button::Status::Active)
}

#[must_use]
pub fn window_button(theme: &Theme, status: button::Status) -> button::Style {
    let colors = colors(theme);
    let background = match status {
        button::Status::Hovered => Some(colors.hover),
        button::Status::Pressed => Some(pressed(colors)),
        button::Status::Active | button::Status::Disabled => None,
    };
    flat(background, colors.ink)
}

#[must_use]
pub fn close_button(theme: &Theme, status: button::Status) -> button::Style {
    let colors = colors(theme);
    match status {
        button::Status::Hovered => flat(Some(colors.close), colors.on_close),
        button::Status::Pressed => flat(
            Some(Color {
                a: PRESSED_CLOSE,
                ..colors.close
            }),
            colors.on_close,
        ),
        button::Status::Active | button::Status::Disabled => window_button(theme, status),
    }
}

#[must_use]
pub fn menu_item(theme: &Theme, status: button::Status) -> button::Style {
    let colors = colors(theme);
    let (background, text_color) = match status {
        button::Status::Hovered => (Some(colors.hover), colors.ink),
        button::Status::Pressed => (Some(pressed(colors)), colors.ink),
        button::Status::Disabled => (None, colors.ink_faint),
        button::Status::Active => (None, colors.ink),
    };
    button::Style {
        border: Border {
            radius: radius::SMALL.into(),
            ..Border::default()
        },
        ..flat(background, text_color)
    }
}

#[must_use]
pub fn primary(theme: &Theme, status: button::Status) -> button::Style {
    let colors = colors(theme);
    let (background, text_color) = match status {
        button::Status::Hovered => (colors.accent_strong, colors.on_accent),
        button::Status::Pressed => (
            mix(colors.accent_strong, Color::BLACK, PRESSED_FILL),
            colors.on_accent,
        ),
        button::Status::Active => (colors.accent_fill, colors.on_accent),
        button::Status::Disabled => (colors.hover, colors.ink_faint),
    };
    button::Style {
        border: Border {
            radius: radius::MEDIUM.into(),
            ..Border::default()
        },
        ..flat(Some(background), text_color)
    }
}

#[must_use]
pub fn secondary(theme: &Theme, status: button::Status) -> button::Style {
    let colors = colors(theme);
    let background = match status {
        button::Status::Hovered => colors.hover,
        button::Status::Pressed => pressed(colors),
        button::Status::Active | button::Status::Disabled => colors.raised,
    };
    let (rule, ink) = match status {
        button::Status::Disabled => (colors.rule, colors.ink_faint),
        _ => (colors.rule_strong, colors.ink),
    };
    button::Style {
        border: Border {
            color: rule,
            width: 1.0,
            radius: radius::MEDIUM.into(),
        },
        ..flat(Some(background), ink)
    }
}

/// One step from the hover color to the ink, so a press shows in light and dark themes.
fn pressed(colors: &Colors) -> Color {
    mix(colors.hover, colors.ink, PRESSED_TINT)
}

fn flat(background: Option<Color>, text_color: Color) -> button::Style {
    button::Style {
        background: background.map(Background::Color),
        text_color,
        border: Border::default(),
        shadow: Shadow::default(),
        snap: true,
    }
}

#[must_use]
pub fn card(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    container::Style {
        text_color: Some(colors.ink),
        background: Some(colors.raised.into()),
        border: Border {
            color: colors.rule,
            width: 1.0,
            radius: radius::MEDIUM.into(),
        },
        ..container::Style::default()
    }
}

/// A part of a page on the ground of the panels, such as a column of a board.
#[must_use]
pub fn area(theme: &Theme) -> container::Style {
    container::Style {
        background: Some(colors(theme).panel.into()),
        border: Border {
            radius: radius::MEDIUM.into(),
            ..Border::default()
        },
        ..container::Style::default()
    }
}

/// A card that is one button.
#[must_use]
pub fn card_button(theme: &Theme, status: button::Status) -> button::Style {
    let colors = colors(theme);
    let line = match status {
        button::Status::Hovered | button::Status::Pressed => colors.ink_faint,
        button::Status::Active | button::Status::Disabled => colors.rule,
    };
    button::Style {
        border: Border {
            color: line,
            width: 1.0,
            radius: radius::MEDIUM.into(),
        },
        ..flat(Some(colors.raised), colors.ink)
    }
}

#[must_use]
pub fn popup(theme: &Theme) -> container::Style {
    container::Style {
        shadow: Shadow {
            color: Color {
                a: POPUP_SHADOW,
                ..Color::BLACK
            },
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 16.0,
        },
        ..card(theme)
    }
}

#[must_use]
pub fn scrim(_theme: &Theme) -> container::Style {
    container::Style {
        background: Some(
            Color {
                a: SCRIM,
                ..Color::BLACK
            }
            .into(),
        ),
        ..container::Style::default()
    }
}

#[must_use]
pub fn outline(theme: &Theme) -> container::Style {
    container::Style {
        border: Border {
            color: colors(theme).rule,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..container::Style::default()
    }
}

#[must_use]
pub fn frame(theme: &Theme) -> container::Style {
    let mut frame = outline(theme);
    frame.border.radius = radius::SMALL.into();
    frame
}

#[must_use]
pub fn code_block(theme: &Theme) -> container::Style {
    let colors = colors(theme);
    container::Style {
        text_color: Some(colors.ink),
        background: Some(colors.chrome.into()),
        border: Border {
            color: colors.rule,
            width: 1.0,
            radius: radius::SMALL.into(),
        },
        ..container::Style::default()
    }
}

#[must_use]
pub fn field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let colors = colors(theme);
    let border = match status {
        text_input::Status::Focused { .. } => colors.accent,
        text_input::Status::Hovered => colors.ink_faint,
        text_input::Status::Active => colors.rule_strong,
        text_input::Status::Disabled => colors.rule,
    };
    text_input::Style {
        background: colors.raised.into(),
        border: Border {
            color: border,
            width: 1.0,
            radius: radius::MEDIUM.into(),
        },
        icon: colors.ink_muted,
        placeholder: colors.placeholder,
        value: colors.ink,
        selection: mix(colors.raised, colors.accent, FIELD_SELECTION),
    }
}

/// A field in a row of tools. It looks like text until the pointer or the focus is on it.
#[must_use]
pub fn quiet_field(theme: &Theme, status: text_input::Status) -> text_input::Style {
    let mut style = field(theme, status);
    if matches!(status, text_input::Status::Active) {
        style.background = Color::TRANSPARENT.into();
        style.border.color = Color::TRANSPARENT;
        style.value = colors(theme).ink_muted;
    }
    style
}

pub fn field_or_error(correct: bool) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |theme, status| {
        let mut style = field(theme, status);
        if !correct {
            style.border.color = colors(theme).danger;
        }
        style
    }
}

pub fn area_or_error(correct: bool) -> impl Fn(&Theme, text_editor::Status) -> text_editor::Style {
    move |theme, status| {
        let colors = colors(theme);
        let border = match status {
            _ if !correct => colors.danger,
            text_editor::Status::Focused { .. } => colors.accent,
            text_editor::Status::Hovered => colors.ink_faint,
            text_editor::Status::Active => colors.rule_strong,
            text_editor::Status::Disabled => colors.rule,
        };
        text_editor::Style {
            background: colors.raised.into(),
            border: Border {
                color: border,
                width: 1.0,
                radius: radius::MEDIUM.into(),
            },
            placeholder: colors.placeholder,
            value: colors.ink,
            selection: mix(colors.raised, colors.accent, FIELD_SELECTION),
        }
    }
}

#[must_use]
pub fn check(theme: &Theme, status: checkbox::Status) -> checkbox::Style {
    let colors = colors(theme);
    let (is_checked, fill, empty, border) = match status {
        checkbox::Status::Active { is_checked } => (
            is_checked,
            colors.accent_fill,
            colors.raised,
            colors.ink_muted,
        ),
        checkbox::Status::Hovered { is_checked } => {
            (is_checked, colors.accent_strong, colors.hover, colors.ink)
        }
        checkbox::Status::Disabled { is_checked } => (
            is_checked,
            colors.ink_faint,
            colors.hover,
            colors.rule_strong,
        ),
    };
    checkbox::Style {
        background: if is_checked { fill } else { empty }.into(),
        icon_color: colors.on_accent,
        border: Border {
            color: if is_checked { fill } else { border },
            width: 1.0,
            radius: radius::SMALL.into(),
        },
        text_color: None,
    }
}

#[must_use]
pub fn choice(theme: &Theme, status: pick_list::Status) -> pick_list::Style {
    let colors = colors(theme);
    let border = match status {
        pick_list::Status::Opened { .. } => colors.accent,
        pick_list::Status::Hovered => colors.ink_faint,
        pick_list::Status::Active => colors.rule_strong,
    };
    pick_list::Style {
        text_color: colors.ink,
        placeholder_color: colors.placeholder,
        handle_color: colors.ink_muted,
        background: colors.raised.into(),
        border: Border {
            color: border,
            width: 1.0,
            radius: radius::MEDIUM.into(),
        },
    }
}

#[must_use]
pub fn choices(theme: &Theme) -> menu::Style {
    let colors = colors(theme);
    menu::Style {
        background: colors.raised.into(),
        border: Border {
            color: colors.rule,
            width: 1.0,
            radius: radius::MEDIUM.into(),
        },
        text_color: colors.ink,
        selected_text_color: colors.ink,
        selected_background: colors.accent_soft.into(),
        shadow: Shadow::default(),
    }
}

#[must_use]
pub fn scroll_handle(ink: Color, is_used: bool) -> Color {
    ink.scale_alpha(if is_used {
        SCROLL_HANDLE_USED
    } else {
        SCROLL_HANDLE
    })
}

#[must_use]
pub fn scroll(theme: &Theme, status: scrollable::Status) -> scrollable::Style {
    let ink = colors(theme).ink;
    let rail = |used: bool| scrollable::Rail {
        background: None,
        border: Border::default(),
        scroller: scrollable::Scroller {
            background: scroll_handle(ink, used).into(),
            border: iced::border::rounded(size::SCROLLBAR / 2.0),
        },
    };
    let (vertical, horizontal) = match status {
        scrollable::Status::Active { .. } => (false, false),
        scrollable::Status::Hovered {
            is_vertical_scrollbar_hovered,
            is_horizontal_scrollbar_hovered,
            ..
        } => (
            is_vertical_scrollbar_hovered,
            is_horizontal_scrollbar_hovered,
        ),
        scrollable::Status::Dragged {
            is_vertical_scrollbar_dragged,
            is_horizontal_scrollbar_dragged,
            ..
        } => (
            is_vertical_scrollbar_dragged,
            is_horizontal_scrollbar_dragged,
        ),
    };
    scrollable::Style {
        vertical_rail: rail(vertical),
        horizontal_rail: rail(horizontal),
        ..scrollable::default(theme, status)
    }
}

#[must_use]
pub fn slider(theme: &Theme, status: bar::Status) -> bar::Style {
    let colors = colors(theme);
    let handle = match status {
        bar::Status::Active => colors.accent_fill,
        bar::Status::Hovered | bar::Status::Dragged => colors.accent_strong,
    };
    bar::Style {
        rail: bar::Rail {
            backgrounds: (colors.accent_fill.into(), colors.rule.into()),
            width: 4.0,
            border: Border {
                radius: radius::SMALL.into(),
                ..Border::default()
            },
        },
        handle: bar::Handle {
            shape: bar::HandleShape::Circle { radius: 7.0 },
            background: handle.into(),
            border_width: 2.0,
            border_color: colors.page,
        },
    }
}

fn surface(background: Color, colors: &Colors) -> container::Style {
    container::Style {
        text_color: Some(colors.ink),
        background: Some(background.into()),
        ..container::Style::default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::tests::assert_readable;
    use crate::color::{DARK, LIGHT, contrast};
    use crate::theme::{Mode, Scheme, dark, light};

    #[test]
    fn a_selected_tab_has_an_accent_line_around_the_soft_accent() {
        let style = tab(true)(&light(), button::Status::Active);

        assert_eq!(style.text_color, LIGHT.ink);
        assert_eq!(style.background, Some(Background::Color(LIGHT.accent_soft)));
        assert_eq!(style.border.color, LIGHT.accent_line);
        assert_eq!(style.border.width, 1.0);
    }

    #[test]
    fn an_unselected_tab_stays_quiet_until_hovered() {
        let quiet = tab(false)(&light(), button::Status::Active);
        let hovered = tab(false)(&light(), button::Status::Hovered);

        assert_eq!(quiet.background, None);
        assert_eq!(quiet.text_color, LIGHT.ink_muted);
        assert_eq!(quiet.border.width, 0.0);
        assert_eq!(hovered.background, Some(Background::Color(LIGHT.hover)));
        assert_eq!(hovered.text_color, LIGHT.ink);
    }

    #[test]
    fn a_link_button_has_the_accent_color_until_it_is_disabled() {
        let active = link(&light(), button::Status::Active);
        let disabled = link(&light(), button::Status::Disabled);

        assert_eq!(Some(active.text_color), tone(Tone::Accent)(&light()).color);
        assert_eq!(active.background, None);
        assert_eq!(disabled.text_color, LIGHT.ink_faint);
    }

    #[test]
    fn a_strip_button_of_an_open_panel_has_a_quiet_accent() {
        let open = strip(true)(&light(), button::Status::Active);
        let closed = strip(false)(&light(), button::Status::Active);
        let hovered = strip(false)(&light(), button::Status::Hovered);

        assert_eq!(open.background, Some(Background::Color(LIGHT.accent_soft)));
        assert_eq!(Some(open.text_color), tone(Tone::Accent)(&light()).color);
        assert_eq!(closed.background, None);
        assert_eq!(closed.text_color, LIGHT.ink_muted);
        assert_eq!(hovered.background, Some(Background::Color(LIGHT.hover)));
    }

    #[test]
    fn a_list_item_uses_the_ink_and_the_hover_color() {
        let quiet = list_item(false)(&light(), button::Status::Active);
        let hovered = list_item(false)(&light(), button::Status::Hovered);

        assert_eq!(quiet.background, None);
        assert_eq!(quiet.text_color, LIGHT.ink);
        assert_eq!(hovered.background, Some(Background::Color(LIGHT.hover)));
        assert_eq!(quiet.border.radius, radius::SMALL.into());
    }

    #[test]
    fn a_selected_list_item_uses_the_ink_on_the_soft_accent() {
        let style = list_item(true)(&dark(), button::Status::Hovered);

        assert_eq!(style.text_color, DARK.ink);
        assert_eq!(style.background, Some(Background::Color(DARK.accent_soft)));
    }

    #[test]
    fn styles_follow_the_theme() {
        let style = tab(true)(&dark(), button::Status::Active);

        assert_eq!(style.text_color, DARK.ink);
    }

    #[test]
    fn a_focused_field_has_an_accent_border() {
        let style = field(&light(), text_input::Status::Focused { is_hovered: false });

        assert_eq!(style.border.color, LIGHT.accent);
    }

    #[test]
    fn the_selected_text_of_a_field_stands_out_and_is_readable() {
        let themes = Scheme::ALL
            .into_iter()
            .flat_map(|scheme| [Mode::Light, Mode::Dark].map(|mode| scheme.theme(mode)));
        for theme in themes {
            let raised = colors(&theme).raised;
            let field = field(&theme, text_input::Status::Focused { is_hovered: false });
            let area =
                area_or_error(true)(&theme, text_editor::Status::Focused { is_hovered: false });

            assert!(
                contrast(field.selection, raised) >= 1.5,
                "{theme}: {}",
                contrast(field.selection, raised)
            );
            assert_readable(&format!("{theme} selection"), field.value, field.selection);
            assert_eq!(area.selection, field.selection, "{theme}");
        }
    }

    #[test]
    fn a_slider_fills_its_rail_with_the_accent_up_to_the_handle() {
        let style = slider(&light(), bar::Status::Active);
        let dragged = slider(&dark(), bar::Status::Dragged);

        assert_eq!(
            style.rail.backgrounds.0,
            Background::Color(LIGHT.accent_fill)
        );
        assert_eq!(style.rail.backgrounds.1, Background::Color(LIGHT.rule));
        assert_eq!(
            style.handle.background,
            Background::Color(LIGHT.accent_fill)
        );
        assert_eq!(
            dragged.handle.background,
            Background::Color(DARK.accent_strong)
        );
    }

    #[test]
    fn a_choice_looks_like_a_field_and_its_menu_marks_the_selected_option() {
        let quiet = choice(&light(), pick_list::Status::Active);
        let opened = choice(&dark(), pick_list::Status::Opened { is_hovered: false });
        let menu = choices(&light());

        assert_eq!(quiet.background, Background::Color(LIGHT.raised));
        assert_eq!(quiet.border.color, LIGHT.rule_strong);
        assert_eq!(opened.border.color, DARK.accent);
        assert_eq!(
            menu.selected_background,
            Background::Color(LIGHT.accent_soft)
        );
    }

    #[test]
    fn a_badge_tints_the_chrome_with_its_tone() {
        let style = badge(Tone::Danger)(&dark());

        assert_eq!(style.text_color, Some(DARK.danger));
        assert_ne!(style.background, Some(Background::Color(DARK.chrome)));
    }

    #[test]
    fn a_notice_shows_more_tint_when_hovered() {
        let quiet = notice(Tone::Danger)(&light(), button::Status::Active);
        let hovered = notice(Tone::Danger)(&light(), button::Status::Hovered);

        assert_eq!(quiet.text_color, LIGHT.danger);
        assert_ne!(quiet.background, hovered.background);
        assert_eq!(quiet.background, badge(Tone::Danger)(&light()).background);
    }

    #[test]
    fn window_buttons_show_the_hover_color_under_the_pointer() {
        let quiet = window_button(&light(), button::Status::Active);
        let hovered = window_button(&light(), button::Status::Hovered);

        assert_eq!(quiet.background, None);
        assert_eq!(quiet.text_color, LIGHT.ink);
        assert_eq!(hovered.background, Some(Background::Color(LIGHT.hover)));
    }

    #[test]
    fn the_close_button_becomes_red_under_the_pointer() {
        for (theme, colors) in [(light(), LIGHT), (dark(), DARK)] {
            let quiet = close_button(&theme, button::Status::Active);
            let hovered = close_button(&theme, button::Status::Hovered);

            assert_eq!(quiet.background, None);
            assert_eq!(hovered.background, Some(Background::Color(colors.close)));
            assert_eq!(hovered.text_color, colors.on_close);
        }
    }

    #[test]
    fn a_popup_is_raised_with_a_rule_and_a_shadow() {
        let style = popup(&light());

        assert_eq!(style.background, Some(Background::Color(LIGHT.raised)));
        assert_eq!(style.border.color, LIGHT.rule);
        assert_eq!(style.border.width, 1.0);
        assert!(style.shadow.blur_radius > 0.0);
    }

    #[test]
    fn a_card_is_a_popup_without_a_shadow() {
        let style = card(&light());

        assert_eq!(style.shadow, Shadow::default());
        assert_eq!(style.background, popup(&light()).background);
        assert_eq!(style.border, popup(&light()).border);
    }

    #[test]
    fn a_menu_item_is_faint_when_it_is_not_available() {
        let hovered = menu_item(&light(), button::Status::Hovered);
        let disabled = menu_item(&light(), button::Status::Disabled);

        assert_eq!(hovered.background, Some(Background::Color(LIGHT.hover)));
        assert_eq!(hovered.text_color, LIGHT.ink);
        assert_eq!(disabled.text_color, LIGHT.ink_faint);
    }

    #[test]
    fn the_primary_button_uses_the_accent() {
        let quiet = primary(&light(), button::Status::Active);
        let hovered = primary(&light(), button::Status::Hovered);

        assert_eq!(quiet.background, Some(Background::Color(LIGHT.accent_fill)));
        assert_eq!(quiet.text_color, LIGHT.on_accent);
        assert_eq!(
            hovered.background,
            Some(Background::Color(LIGHT.accent_strong))
        );
    }

    #[test]
    fn a_disabled_primary_button_is_quiet() {
        let style = primary(&light(), button::Status::Disabled);

        assert_eq!(style.background, Some(Background::Color(LIGHT.hover)));
        assert_eq!(style.text_color, LIGHT.ink_faint);
    }

    #[test]
    fn a_button_that_removes_has_the_danger_color() {
        let style = danger(&light(), button::Status::Active);

        assert_eq!(style.text_color, LIGHT.danger);
        assert_eq!(style.border.color, LIGHT.danger);
    }

    #[test]
    fn a_secondary_button_is_raised_with_a_rule() {
        let quiet = secondary(&light(), button::Status::Active);
        let hovered = secondary(&light(), button::Status::Hovered);

        assert_eq!(quiet.background, Some(Background::Color(LIGHT.raised)));
        assert_eq!(quiet.border.color, LIGHT.rule_strong);
        assert_eq!(quiet.text_color, LIGHT.ink);
        assert_eq!(hovered.background, Some(Background::Color(LIGHT.hover)));
    }

    #[test]
    fn the_scrim_darkens_the_window_partly() {
        let Some(Background::Color(color)) = scrim(&light()).background else {
            panic!("the scrim has no color");
        };

        assert!(color.a > 0.0 && color.a < 1.0, "{color:?}");
    }

    #[test]
    fn the_window_outline_is_a_rule() {
        let style = outline(&dark());

        assert_eq!(style.border.color, DARK.rule);
        assert_eq!(style.border.width, 1.0);
        assert_eq!(style.background, None);
    }

    #[test]
    fn a_scrollbar_has_no_track_and_a_darker_handle_in_use() {
        let quiet = scroll(
            &light(),
            scrollable::Status::Active {
                is_horizontal_scrollbar_disabled: false,
                is_vertical_scrollbar_disabled: false,
            },
        );
        let dragged = scroll(
            &light(),
            scrollable::Status::Dragged {
                is_horizontal_scrollbar_dragged: false,
                is_vertical_scrollbar_dragged: true,
                is_horizontal_scrollbar_disabled: false,
                is_vertical_scrollbar_disabled: false,
            },
        );

        assert_eq!(quiet.vertical_rail.background, None);
        assert_eq!(quiet.vertical_rail, quiet.horizontal_rail);
        assert_eq!(dragged.horizontal_rail, quiet.horizontal_rail);
        assert_ne!(dragged.vertical_rail, quiet.vertical_rail);
    }

    #[test]
    fn paper_has_a_rule_and_no_shadow() {
        let style = paper(&light());

        assert_eq!(style.border.color, LIGHT.rule);
        assert_eq!(style.border.width, 1.0);
        assert_eq!(style.shadow, Shadow::default());
    }

    #[test]
    fn badge_and_notice_text_is_readable_in_each_tone() {
        let tones = [
            Tone::Neutral,
            Tone::Accent,
            Tone::Danger,
            Tone::Warning,
            Tone::Success,
            Tone::Info,
        ];
        let themes = Scheme::ALL
            .into_iter()
            .flat_map(|scheme| [Mode::Light, Mode::Dark].map(|mode| scheme.theme(mode)));
        for (theme, tone) in themes.flat_map(|theme| tones.map(|tone| (theme.clone(), tone))) {
            let badge = badge(tone)(&theme);
            let notice = notice(tone)(&theme, button::Status::Hovered);
            for (part, text, background) in [
                ("badge", badge.text_color, badge.background),
                ("notice", Some(notice.text_color), notice.background),
            ] {
                let (Some(text), Some(Background::Color(background))) = (text, background) else {
                    panic!("the {theme} {tone:?} {part} has no text color or background color");
                };
                assert_readable(&format!("{theme} {tone:?} {part}"), text, background);
            }
        }
    }

    #[test]
    fn disabled_buttons_use_the_faint_ink() {
        let theme = light();

        for style in [
            tab(false)(&theme, button::Status::Disabled),
            ghost(&theme, button::Status::Disabled),
            list_item(false)(&theme, button::Status::Disabled),
            menu_item(&theme, button::Status::Disabled),
        ] {
            assert_eq!(style.text_color, LIGHT.ink_faint);
            assert_eq!(style.background, None);
        }
    }

    #[test]
    fn a_pressed_window_button_is_darker_than_a_hovered_one() {
        let theme = light();

        let pressed = window_button(&theme, button::Status::Pressed);
        let close = close_button(&theme, button::Status::Pressed);
        let quiet = menu_item(&theme, button::Status::Active);

        assert_eq!(
            pressed.background,
            Some(Background::Color(mix(LIGHT.hover, LIGHT.ink, PRESSED_TINT)))
        );
        assert_eq!(
            close.background,
            Some(Background::Color(Color {
                a: PRESSED_CLOSE,
                ..LIGHT.close
            }))
        );
        assert_eq!((quiet.background, quiet.text_color), (None, LIGHT.ink));
    }

    #[test]
    fn a_pressed_button_differs_from_a_hovered_one_and_is_readable() {
        type Look<'a> = &'a dyn Fn(&Theme, button::Status) -> button::Style;
        let looks: [(&str, Look<'_>); 9] = [
            ("tab", &tab(false)),
            ("link", &link),
            ("list item", &list_item(false)),
            ("menu item", &menu_item),
            ("primary", &primary),
            ("secondary", &secondary),
            ("danger", &danger),
            ("window", &window_button),
            ("notice", &notice(Tone::Danger)),
        ];
        let themes = Scheme::ALL
            .into_iter()
            .flat_map(|scheme| [Mode::Light, Mode::Dark].map(|mode| scheme.theme(mode)));
        for (theme, (name, look)) in
            themes.flat_map(|theme| looks.map(|look| (theme.clone(), look)))
        {
            let hovered = look(&theme, button::Status::Hovered);
            let pressed = look(&theme, button::Status::Pressed);
            let (Some(Background::Color(hover)), Some(Background::Color(press))) =
                (hovered.background, pressed.background)
            else {
                panic!("the {theme} {name} button has no background color");
            };

            assert!(contrast(hover, press) >= 1.1, "{theme} {name}");
            assert_readable(&format!("{theme} {name}"), pressed.text_color, press);
        }
    }

    #[test]
    fn surfaces_use_their_colors_of_the_theme() {
        let theme = dark();

        let page = page(&theme);
        let code = code_block(&theme);
        let mark = mark(&theme);
        let line = hairline(&theme);

        assert_eq!(page.background, Some(Background::Color(DARK.page)));
        assert_eq!(page.text_color, Some(DARK.ink));
        assert_eq!(code.background, Some(Background::Color(DARK.chrome)));
        assert_eq!(code.border.color, DARK.rule);
        assert_eq!(mark.background, Some(Background::Color(DARK.accent_fill)));
        assert_eq!(line.color, DARK.rule);
    }

    #[test]
    fn a_tone_gives_the_color_of_its_text() {
        let theme = light();

        assert_eq!(
            tone(Tone::Danger)(&theme).color,
            Some(Tone::Danger.color(&LIGHT))
        );
        assert_eq!(tone(Tone::Accent)(&theme).color, Some(LIGHT.accent));
    }

    #[test]
    fn a_quiet_field_shows_its_border_only_for_the_pointer_and_the_focus() {
        let theme = light();
        let border = |status| quiet_field(&theme, status).border.color;

        assert_eq!(border(text_input::Status::Active), Color::TRANSPARENT);
        for status in [
            text_input::Status::Hovered,
            text_input::Status::Focused { is_hovered: false },
        ] {
            assert_eq!(border(status), field(&theme, status).border.color);
        }
    }

    #[test]
    fn a_field_with_an_error_has_a_red_border() {
        let theme = light();
        let status = text_input::Status::Active;

        assert_eq!(
            field_or_error(false)(&theme, status).border.color,
            LIGHT.danger
        );
        assert_eq!(field_or_error(true)(&theme, status), field(&theme, status));
    }

    #[test]
    fn a_text_area_with_an_error_has_a_red_border() {
        let theme = light();
        let status = text_editor::Status::Active;

        let border = |correct| area_or_error(correct)(&theme, status).border.color;

        assert_eq!(border(false), LIGHT.danger);
        assert_eq!(border(true), LIGHT.rule_strong);
    }

    #[test]
    fn an_empty_checkbox_has_a_border_that_is_easy_to_see() {
        for theme in [light(), dark()] {
            let status = checkbox::Status::Active { is_checked: false };
            let empty = check(&theme, status);

            assert!(contrast(empty.border.color, colors(&theme).raised) >= 3.0);
        }
    }

    #[test]
    fn a_checked_checkbox_has_the_accent_color() {
        let status = checkbox::Status::Active { is_checked: true };
        let checked = check(&light(), status);

        assert_eq!(checked.background, LIGHT.accent_fill.into());
        assert_eq!(checked.border.color, LIGHT.accent_fill);
    }

    #[test]
    fn a_field_border_shows_the_pointer_and_stays_quiet_otherwise() {
        let theme = light();

        let hovered = field(&theme, text_input::Status::Hovered);
        let active = field(&theme, text_input::Status::Active);

        assert_eq!(hovered.border.color, LIGHT.ink_faint);
        assert_eq!(active.border.color, LIGHT.rule_strong);
    }
}
