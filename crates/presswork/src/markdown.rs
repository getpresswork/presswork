use iced::widget::markdown::{self, HeadingLevel, Highlight, Item, Settings, Style, Text, Uri};
use iced::widget::{Id, column, container, image, rich_text};
use iced::{Element, Fill, Font, Theme, border, padding};
use presswork_editor::example_spans;
use presswork_typst::example_id;
use presswork_ui::color::Colors;
use presswork_ui::theme as ui_theme;
use presswork_ui::{font, font_size, space as gap, style};

use crate::examples::{ExamplePage, Examples};

#[derive(Debug, Clone, Copy)]
pub(crate) struct Viewer<'a> {
    examples: Option<&'a Examples>,
    colors: &'static Colors,
}

pub(crate) fn view<'a>(items: &'a [Item], theme: &Theme) -> Element<'a, Uri> {
    markdown::view_with(
        items,
        settings(theme),
        &Viewer {
            examples: None,
            colors: ui_theme::colors(theme),
        },
    )
}

pub(crate) fn view_with_examples<'a>(
    items: &'a [Item],
    theme: &Theme,
    examples: &'a Examples,
) -> Element<'a, Uri> {
    markdown::view_with(
        items,
        settings(theme),
        &Viewer {
            examples: Some(examples),
            colors: ui_theme::colors(theme),
        },
    )
}

pub(crate) fn example_widget(id: u128) -> Id {
    Id::from(format!("docs-example-{id:032x}"))
}

fn text_style(font: Font, colors: &Colors) -> Style {
    Style {
        font,
        inline_code_highlight: Highlight {
            background: colors.chrome.into(),
            border: border::rounded(3),
        },
        inline_code_padding: padding::left(1).right(1),
        inline_code_color: colors.ink,
        inline_code_font: font::MONO,
        code_block_font: font::MONO,
        link_color: colors.accent,
    }
}

fn settings(theme: &Theme) -> Settings {
    let style = text_style(font::UI, ui_theme::colors(theme));
    Settings {
        // The page around the text has its own title of this size.
        h1_size: font_size::TITLE.into(),
        h2_size: font_size::LARGE.into(),
        h3_size: font_size::LARGE.into(),
        h4_size: font_size::BODY.into(),
        h5_size: font_size::BODY.into(),
        h6_size: font_size::BODY.into(),
        code_size: font_size::SMALL.into(),
        spacing: gap::M.into(),
        ..Settings::with_text_size(font_size::BODY, style)
    }
}

fn example_view<'a>(id: u128, pages: &[ExamplePage]) -> Element<'a, Uri> {
    container(
        column(pages.iter().map(|page| {
            container(image(page.handle.clone()).width(Fill))
                .padding(1)
                .max_width(page.width + 2.0)
                .style(style::outline)
                .into()
        }))
        .spacing(gap::XS),
    )
    .id(example_widget(id))
    .into()
}

impl<'a> markdown::Viewer<'a, Uri> for Viewer<'a> {
    fn on_link_click(url: Uri) -> Uri {
        url
    }

    fn heading(
        &self,
        settings: Settings,
        level: &'a HeadingLevel,
        text: &'a Text,
        index: usize,
    ) -> Element<'a, Uri> {
        markdown::heading(
            Settings {
                style: text_style(font::UI_SEMIBOLD, self.colors),
                ..settings
            },
            level,
            text,
            index,
            Self::on_link_click,
        )
    }

    fn image(
        &self,
        settings: Settings,
        _url: &'a Uri,
        _title: &'a str,
        alt: &Text,
    ) -> Element<'a, Uri> {
        container(rich_text(alt.spans(settings.style)).on_link_click(Self::on_link_click))
            .padding(gap::S)
            .style(style::code_block)
            .into()
    }

    fn code_block(
        &self,
        settings: Settings,
        language: Option<&'a str>,
        code: &'a str,
        _lines: &'a [Text],
    ) -> Element<'a, Uri> {
        let example = language.and_then(example_id);
        let language = match example {
            Some(_) => "typ",
            None => language.unwrap_or_default(),
        };
        let spans = example_spans(code.trim_end_matches('\n'), language, self.colors);
        let block = container(rich_text::<(), _, _, _>(spans).size(settings.code_size))
            .padding(gap::S)
            .width(Fill)
            .style(style::code_block);
        let example = example.and_then(|id| Some((id, self.examples?.pages(id)?)));
        match example {
            Some((id, pages)) if !pages.is_empty() => column![block, example_view(id, pages)]
                .spacing(gap::XS)
                .into(),
            _ => block.into(),
        }
    }
}

#[cfg(test)]
mod tests {
    use iced::widget::column;
    use iced::widget::markdown::Viewer as _;
    use iced_test::{selector, simulator};
    use presswork_ui::theme::{dark, light};
    use presswork_ui::widget::text;

    use super::*;

    #[test]
    fn a_heading_is_wider_than_the_same_words_in_a_paragraph() {
        let settings = settings(&light());
        let viewer = Viewer {
            examples: None,
            colors: ui_theme::colors(&light()),
        };
        let items: Vec<_> = markdown::parse("###### Paper weight\n\nPaper weight").collect();
        let [Item::Heading(level, title), Item::Paragraph(words)] = items.as_slice() else {
            panic!("the text has other items: {items:?}");
        };
        let mut screen = simulator(column![
            container(viewer.heading(settings, level, title, 0)).id("heading"),
            container(viewer.paragraph(settings, words)).id("paragraph"),
        ]);

        let [heading, paragraph] =
            ["heading", "paragraph"].map(|id| screen.find(selector::id(id)).unwrap().bounds());

        assert_eq!(heading.height, paragraph.height);
        assert!(heading.width > paragraph.width);
    }

    #[test]
    fn no_heading_is_larger_than_the_title_of_its_page() {
        let settings = settings(&dark());

        let sizes = [
            settings.h1_size,
            settings.h2_size,
            settings.h3_size,
            settings.h4_size,
            settings.h5_size,
            settings.h6_size,
        ];

        assert_eq!(sizes[0], font_size::TITLE.into());
        assert!(
            sizes.is_sorted_by(|above, below| above >= below),
            "{sizes:?}"
        );
        assert!(sizes.iter().all(|size| *size >= settings.text_size));
    }

    #[test]
    fn the_box_of_inline_code_keeps_the_space_next_to_it_clear() {
        let style = settings(&light()).style;
        let width = |words: &'static str| {
            let mut screen = simulator::<Uri, _, _>(text(words));
            screen.find(words).unwrap().bounds().width
        };

        let space = width("a b") - width("ab");

        assert!(
            style.inline_code_padding.right <= space / 4.0,
            "the space has {space} pixels"
        );
        assert_eq!(
            style.inline_code_padding.left,
            style.inline_code_padding.right
        );
    }
}
