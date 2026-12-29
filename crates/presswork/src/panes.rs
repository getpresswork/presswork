use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use iced::Element;
use presswork_project::write_whole;
use presswork_ui::size;
use presswork_ui::split::{Change, Direction, Extent, split};
use serde::{Deserialize, Serialize};

const FILE: &str = "panes.json";
const PROBLEMS: f32 = 340.0;
const LEAST_SIDE: f32 = 180.0;
const LEAST_PROBLEMS: f32 = 260.0;
const LEAST_PANE: f32 = 280.0;
const LEAST_PANEL: f32 = 96.0;

/// An edge between two panes that a person can drag.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Edge {
    /// Between the side panels and the editor.
    Side,
    /// Between the editor and the preview.
    Preview,
    /// Between the list of the Typeset workspace and the preview.
    Problems,
    /// Below a side panel. The panels below it have this part of the height together.
    Panel { name: &'static str, others: f32 },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Message(pub(crate) Edge, pub(crate) Change);

/// The sizes of the panes, the same for all projects of a person.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Sizes {
    side: f32,
    editor: f32,
    problems: f32,
    /// The part of each side panel in the height, where 1 is the usual part.
    panels: BTreeMap<String, f32>,
}

impl Default for Sizes {
    fn default() -> Self {
        Self {
            side: size::PANEL,
            editor: 0.5,
            problems: PROBLEMS,
            panels: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Default)]
pub(crate) struct Panes {
    file: Option<PathBuf>,
    sizes: Sizes,
}

impl Panes {
    pub(crate) fn load(file: Option<PathBuf>) -> Self {
        let sizes = file
            .as_deref()
            .and_then(|file| fs::read_to_string(file).ok())
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default();
        Self { file, sizes }
    }

    pub(crate) fn update(&mut self, Message(edge, change): Message) {
        match change {
            Change::Drag(extent) => self.drag(edge, extent),
            Change::Release => self.save(),
            Change::Reset => {
                let usual = Sizes::default();
                match edge {
                    Edge::Side => self.sizes.side = usual.side,
                    Edge::Preview => self.sizes.editor = usual.editor,
                    Edge::Problems => self.sizes.problems = usual.problems,
                    Edge::Panel { name, .. } => {
                        self.sizes.panels.remove(name);
                    }
                }
                self.save();
            }
        }
    }

    fn drag(&mut self, edge: Edge, extent: Extent) {
        match (edge, extent) {
            (Edge::Side, Extent::Pixels(width)) => self.sizes.side = width,
            (Edge::Problems, Extent::Pixels(width)) => self.sizes.problems = width,
            (Edge::Preview, Extent::Share(share)) => self.sizes.editor = share,
            (Edge::Panel { name, others }, Extent::Share(share)) if share < 1.0 => {
                let part = others * share / (1.0 - share);
                self.sizes.panels.insert(name.to_owned(), part);
            }
            _ => {}
        }
    }

    fn save(&self) {
        let Some(file) = &self.file else {
            return;
        };
        let written = file
            .parent()
            .map_or(Ok(()), fs::create_dir_all)
            .and_then(|()| {
                let text =
                    serde_json::to_string_pretty(&self.sizes).map_err(std::io::Error::other)?;
                write_whole(file, text)
            });
        if let Err(error) = written {
            tracing::warn!(%error, path = %file.display(), "The sizes of the panes were not saved");
        }
    }

    #[cfg(test)]
    pub(crate) fn problems(&self) -> f32 {
        self.sizes.problems
    }

    fn part(&self, name: &str) -> f32 {
        let usual = if name == "search" { 2.0 } else { 1.0 };
        let part = self.sizes.panels.get(name).copied();
        part.filter(|part| *part > 0.0).unwrap_or(usual)
    }

    /// The side panels, one above the other.
    pub(crate) fn stack<'a, M: 'a>(
        &self,
        panels: Vec<(&'static str, Element<'a, M>)>,
        on: fn(Message) -> M,
    ) -> Option<Element<'a, M>> {
        let mut below: Option<(Element<'a, M>, f32, f32)> = None;
        for (name, panel) in panels.into_iter().rev() {
            let part = self.part(name);
            below = Some(match below {
                None => (panel, part, LEAST_PANEL),
                Some((rest, others, least)) => {
                    let edge = Edge::Panel { name, others };
                    let share = Extent::Share(part / (part + others));
                    let both = split(
                        Direction::Above,
                        share,
                        Some(panel),
                        Some(rest),
                        move |change| on(Message(edge, change)),
                    );
                    (
                        both.least(LEAST_PANEL, least).into(),
                        part + others,
                        LEAST_PANEL + size::ISLAND_GAP + least,
                    )
                }
            });
        }
        below.map(|(panels, ..)| panels)
    }

    /// The side panels, the editor, and the pane at its right.
    pub(crate) fn write<'a, M: 'a>(
        &self,
        side: Option<Element<'a, M>>,
        editor: Element<'a, M>,
        pane: Option<Element<'a, M>>,
        on: fn(Message) -> M,
    ) -> Element<'a, M> {
        let least = if pane.is_some() {
            2.0 * LEAST_PANE + size::ISLAND_GAP
        } else {
            LEAST_PANE
        };
        let main = split(
            Direction::Beside,
            Extent::Share(self.sizes.editor),
            Some(editor),
            pane,
            move |change| on(Message(Edge::Preview, change)),
        );
        split(
            Direction::Beside,
            Extent::Pixels(self.sizes.side),
            side,
            Some(main.least(LEAST_PANE, LEAST_PANE).into()),
            move |change| on(Message(Edge::Side, change)),
        )
        .least(LEAST_SIDE, least)
        .into()
    }

    pub(crate) fn typeset<'a, M: 'a>(
        &self,
        problems: Element<'a, M>,
        preview: Option<Element<'a, M>>,
        on: fn(Message) -> M,
    ) -> Element<'a, M> {
        split(
            Direction::Beside,
            Extent::Pixels(self.sizes.problems),
            Some(problems),
            preview,
            move |change| on(Message(Edge::Problems, change)),
        )
        .least(LEAST_PROBLEMS, LEAST_PANE)
        .into()
    }
}

pub(crate) fn panes_file() -> Option<PathBuf> {
    directories::ProjectDirs::from("io.github", "getpresswork", "Presswork")
        .map(|folders| folders.data_local_dir().join(FILE))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drag(panes: &mut Panes, edge: Edge, extent: Extent) {
        panes.update(Message(edge, Change::Drag(extent)));
    }

    #[test]
    fn the_sizes_come_back_after_a_restart() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join("data").join(FILE);
        let mut panes = Panes::load(Some(file.clone()));
        drag(&mut panes, Edge::Side, Extent::Pixels(320.0));
        drag(&mut panes, Edge::Preview, Extent::Share(0.4));
        assert!(!file.exists());

        panes.update(Message(Edge::Preview, Change::Release));

        assert_eq!(Panes::load(Some(file)).sizes, panes.sizes);
    }

    #[test]
    fn a_file_from_a_different_version_gives_the_usual_sizes_for_the_rest() {
        let folder = tempfile::tempdir().unwrap();
        let file = folder.path().join(FILE);
        fs::write(&file, r#"{ "side": 300.0, "later": true }"#).unwrap();

        let panes = Panes::load(Some(file));

        let expected = Sizes {
            side: 300.0,
            ..Sizes::default()
        };
        assert_eq!(panes.sizes, expected);
    }

    #[test]
    fn a_panel_gets_the_share_that_the_pointer_gives_it() {
        let mut panes = Panes::default();
        let edge = Edge::Panel {
            name: "files",
            others: 1.0,
        };

        drag(&mut panes, edge, Extent::Share(0.75));

        assert!((panes.part("files") - 3.0).abs() < 0.001);
        assert!((panes.part("outline") - 1.0).abs() < 0.001);
    }

    #[test]
    fn a_reset_gives_back_only_the_usual_size_of_its_edge() {
        let mut panes = Panes::default();
        drag(&mut panes, Edge::Side, Extent::Pixels(320.0));
        drag(&mut panes, Edge::Problems, Extent::Pixels(400.0));

        panes.update(Message(Edge::Side, Change::Reset));

        let expected = Sizes {
            problems: 400.0,
            ..Sizes::default()
        };
        assert_eq!(panes.sizes, expected);
    }
}
