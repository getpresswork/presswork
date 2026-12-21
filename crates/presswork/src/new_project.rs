use iced::widget::{button, column, container, opaque, row, space, text};
use iced::{Element, Fill};
use presswork_project::Template;
use presswork_ui::widget::dialog_button;
use presswork_ui::{font, font_size, size, space as gap, style};

use crate::i18n::Localizer;

#[cfg(test)]
pub(crate) const TEXT_IDS: [&str; 4] = [
    "new-project-heading",
    "new-project-hint",
    "new-project-cancel",
    "new-project-folder",
];

#[derive(Debug, Clone)]
pub(crate) enum Message {
    Choose(Template),
    SelectFolder,
    Cancel,
}

#[derive(Debug, Default)]
pub(crate) struct NewProject {
    pub(crate) template: Template,
}

impl NewProject {
    pub(crate) fn view(&self, localizer: &Localizer) -> Element<'_, Message> {
        let mut templates = column![].spacing(gap::XXS);
        for template in Template::ALL {
            let (name, description) = text_ids(template);
            let label = column![
                text(localizer.text(name)).font(font::UI_SEMIBOLD),
                text(localizer.text(description))
                    .size(font_size::SMALL)
                    .style(style::muted),
            ]
            .spacing(gap::XXS);
            templates = templates.push(
                button(label)
                    .width(Fill)
                    .padding([gap::S, gap::M])
                    .style(style::list_item(template == self.template))
                    .on_press(Message::Choose(template)),
            );
        }
        let buttons = row![
            space::horizontal(),
            dialog_button(localizer.text("new-project-cancel"), style::secondary)
                .on_press(Message::Cancel),
            dialog_button(localizer.text("new-project-folder"), style::primary)
                .on_press(Message::SelectFolder),
        ]
        .spacing(gap::S);
        let card = container(
            column![
                text(localizer.text("new-project-heading"))
                    .font(font::UI_SEMIBOLD)
                    .size(font_size::LARGE),
                templates,
                text(localizer.text("new-project-hint"))
                    .size(font_size::SMALL)
                    .style(style::muted),
                buttons,
            ]
            .spacing(gap::M),
        )
        .padding(gap::L)
        .width(size::DIALOG)
        .style(style::popup);
        opaque(container(card).center(Fill).style(style::scrim))
    }
}

fn text_ids(template: Template) -> (&'static str, &'static str) {
    match template {
        Template::Empty => ("template-empty", "template-empty-description"),
        Template::Book => ("template-book", "template-book-description"),
        Template::Article => ("template-article", "template-article-description"),
        Template::Report => ("template-report", "template-report-description"),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use iced_test::simulator::simulator;
    use presswork_project::Project;
    use presswork_typst::{Fonts, World, compile, today};

    use super::*;

    #[test]
    fn each_template_makes_a_project_that_compiles_without_a_problem() {
        let fonts = Arc::new(Fonts::embedded());
        for template in Template::ALL {
            let parent = tempfile::tempdir().unwrap();
            let root = parent.path().join("Field #Notes");
            std::fs::create_dir(&root).unwrap();
            let project = Project::create(&root, template).unwrap();
            let world = World::open(Arc::clone(&fonts), today(), root, &project.manifest().main);

            let compiled = compile(&world);

            assert!(compiled.document.is_some(), "{template:?}");
            assert!(
                compiled.diagnostics.is_empty(),
                "{template:?}: {:?}",
                compiled.diagnostics
            );
        }
    }

    #[test]
    fn a_click_on_a_template_selects_it() {
        let localizer = Localizer::english();
        let dialog = NewProject::default();
        let mut ui = simulator(dialog.view(&localizer));

        ui.click("Book").unwrap();

        let messages: Vec<Message> = ui.into_messages().collect();
        assert!(matches!(
            messages.as_slice(),
            [Message::Choose(Template::Book)]
        ));
    }

    #[test]
    fn each_text_of_the_dialog_has_words() {
        let localizer = Localizer::english();
        let templates = Template::ALL
            .into_iter()
            .map(text_ids)
            .flat_map(|(name, description)| [name, description]);
        for id in TEXT_IDS.into_iter().chain(templates) {
            assert_ne!(localizer.text(id), id);
        }
    }
}
