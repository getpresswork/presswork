use std::path::PathBuf;

use iced::widget::{container, image};
use iced::{ContentFit, Element, Fill, Task};
use presswork_typst::draw_picture;
use presswork_ui::skeleton::skeleton;
use presswork_ui::space as gap;
use presswork_ui::style::{self, Tone};
use presswork_ui::widget::text;

use crate::compiler::fonts;
use crate::i18n::Localizer;

const LONGER_SIDE: f32 = 2_400.0;

/// The result for the file with this name. It has no picture if Typst cannot
/// read the file.
#[derive(Debug, Clone)]
pub(crate) struct Drawn(String, Option<image::Handle>);

#[derive(Debug)]
enum State {
    Loading,
    Failed,
    Shown(image::Handle),
}

/// A picture file of the project in the right pane.
#[derive(Debug)]
pub(crate) struct PictureView {
    title: String,
    state: State,
}

impl PictureView {
    pub(crate) fn open(title: String, file: PathBuf) -> (Self, Task<Drawn>) {
        let name = title.clone();
        let draw = async move {
            let drawn = tokio::task::spawn_blocking(move || {
                draw_picture(fonts(), &file, LONGER_SIDE).map(|picture| {
                    image::Handle::from_rgba(picture.width, picture.height, picture.rgba)
                })
            });
            Drawn(name, drawn.await.unwrap_or_default())
        };
        let view = Self {
            title,
            state: State::Loading,
        };
        (view, Task::perform(draw, |drawn| drawn))
    }

    pub(crate) fn title(&self) -> &str {
        &self.title
    }

    pub(crate) fn drawn(&mut self, Drawn(name, picture): Drawn) {
        if name == self.title {
            self.state = picture.map_or(State::Failed, State::Shown);
        }
    }

    pub(crate) fn view<'a, M: 'a>(&self, localizer: &Localizer) -> Element<'a, M> {
        let content: Element<'a, M> = match &self.state {
            State::Loading => skeleton(12).view(),
            State::Failed => text(localizer.text("picture-not-read"))
                .style(style::tone(Tone::Danger))
                .into(),
            State::Shown(picture) => image(picture.clone())
                .content_fit(ContentFit::ScaleDown)
                .into(),
        };
        container(content).center(Fill).padding(gap::XL).into()
    }
}

#[cfg(test)]
mod tests {
    use iced_test::simulator;

    use super::*;
    use crate::testing::run_task;

    fn opened(name: &str, text: &str) -> PictureView {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(name);
        std::fs::write(&file, text).unwrap();
        let (mut view, task) = PictureView::open(name.to_owned(), file);
        for drawn in run_task(task) {
            view.drawn(drawn);
        }
        view
    }

    #[test]
    fn a_picture_shows() {
        let picture = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"4\" height=\"2\"/>";

        assert!(matches!(opened("line.svg", picture).state, State::Shown(_)));
    }

    #[test]
    fn a_file_that_is_not_a_picture_tells_it() {
        let view = opened("notes.png", "Notes");
        let localizer = Localizer::english();

        let content: Element<'_, ()> = view.view(&localizer);
        let mut ui = simulator(content);

        assert!(ui.find("Typst cannot read this picture.").is_ok());
    }

    #[test]
    fn the_picture_of_an_earlier_file_does_not_show() {
        let mut view = opened("notes.png", "Notes");
        let picture = image::Handle::from_rgba(1, 1, vec![0; 4]);

        view.drawn(Drawn("other.png".to_owned(), Some(picture)));

        assert!(matches!(view.state, State::Failed));
    }
}
