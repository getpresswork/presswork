//! A row of cells. In a narrow window, the less important cells go away, and the words at the
//! start keep their place.

use iced::advanced::layout::Node;
use iced::{Element, Point, Size};

use crate::arranged::arranged;
use crate::space;

const BETWEEN: f32 = space::M;
/// The words at the start get no less than this, if a cell can go away for them.
const LEAST: f32 = 220.0;

#[derive(Debug, Clone, Copy)]
struct Cell {
    width: f32,
    weight: u8,
}

pub struct Cells<'a, Message> {
    cells: Vec<Cell>,
    /// The words at the start, and then the cells.
    parts: Vec<Element<'a, Message>>,
}

impl<'a, Message: 'a> Cells<'a, Message> {
    pub fn new(words: impl Into<Element<'a, Message>>) -> Self {
        Self {
            cells: Vec::new(),
            parts: vec![words.into()],
        }
    }

    /// A cell has one width in all rows, also without a value. The cell with the smallest weight
    /// goes away first, and the one with the largest weight always shows.
    #[must_use]
    pub fn cell(mut self, width: f32, weight: u8, part: impl Into<Element<'a, Message>>) -> Self {
        self.cells.push(Cell { width, weight });
        self.parts.push(part.into());
        self
    }
}

impl<'a, Message: 'a> From<Cells<'a, Message>> for Element<'a, Message> {
    fn from(row: Cells<'a, Message>) -> Self {
        let cells = row.cells;
        arranged(row.parts, move |parts, most| {
            let widths = widths(&cells, most.width);
            let nodes: Vec<Node> = widths
                .iter()
                .enumerate()
                .map(|(number, width)| match width {
                    Some(width) => parts.layout(number, Size::new(*width, most.height)),
                    None => Node::new(Size::ZERO),
                })
                .collect();
            let height = nodes
                .iter()
                .map(|node| node.size().height)
                .fold(0.0, f32::max);
            let mut left = 0.0;
            let nodes = nodes.into_iter().zip(widths).map(|(node, width)| {
                let Some(width) = width else {
                    return node;
                };
                let top = ((height - node.size().height) / 2.0).round();
                let node = node.move_to(Point::new(left, top));
                left += width + BETWEEN;
                node
            });
            let nodes = nodes.collect();
            Node::with_children(Size::new(most.width, height), nodes)
        })
    }
}

/// The width of the words and of each cell that shows in a row with this width.
fn widths(cells: &[Cell], row: f32) -> Vec<Option<f32>> {
    let words = |least: u8| {
        let shown = cells.iter().filter(|cell| cell.weight >= least);
        row - shown.map(|cell| cell.width + BETWEEN).sum::<f32>()
    };
    let mut weights: Vec<u8> = cells.iter().map(|cell| cell.weight).collect();
    weights.sort_unstable();
    let fits = |weight: &u8| words(*weight) >= LEAST;
    let least = weights.iter().copied().find(fits);
    let least = least.or(weights.last().copied()).unwrap_or_default();
    let cells = cells
        .iter()
        .map(|cell| (cell.weight >= least).then_some(cell.width));
    std::iter::once(Some(words(least).max(1.0)))
        .chain(cells)
        .collect()
}

#[cfg(test)]
mod tests {
    use iced::widget::{column, container};
    use iced_test::simulator::Simulator;

    use super::*;
    use crate::widget::text;

    fn rows(width: f32) -> Simulator<'static, ()> {
        let row = |words: &'static str, number: &'static str, due: &'static str| {
            Cells::new(text(words))
                .cell(40.0, 1, container(text(number)))
                .cell(100.0, 2, text(due))
        };
        let rows = column![
            row("Proof the cover", "#4", "Today"),
            row("Order", "#12", "")
        ];
        Simulator::with_size(iced::Settings::default(), Size::new(width, 400.0), rows)
    }

    #[test]
    fn the_cells_of_all_rows_are_in_line() {
        let mut ui = rows(600.0);
        let [first, second] = ["#4", "#12"].map(|words| ui.find(words).unwrap().bounds().x);

        assert!((first - second).abs() < 0.01);
    }

    #[test]
    fn in_a_narrow_row_the_least_important_cell_goes_away() {
        let mut ui = rows(360.0);

        assert!(ui.find("#4").is_err());
        assert!(ui.find("Today").is_ok());
    }

    #[test]
    fn the_most_important_cell_always_shows() {
        let mut ui = rows(150.0);

        assert!(ui.find("Today").is_ok());
        assert!(ui.find("Proof the cover").is_ok());
    }
}
