use std::ops::Range;

use presswork_text::{Position, SelectionRange};

#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    Replace {
        range: Range<Position>,
        text: String,
        select: Range<usize>,
    },
    ReplaceAll(Vec<(Range<Position>, String)>),
    AddCursor(Position),
    AddCursorLine {
        down: bool,
    },
    SelectNext,
    SelectEvery,
    SingleCursor,
    MoveEach {
        heads: Vec<Position>,
        extend: bool,
    },
    Paste(String),
    Fold(Range<Position>),
    Unfold(Range<Position>),
    Move {
        motion: Motion,
        extend: bool,
    },
    MoveTo {
        position: Position,
        extend: bool,
        goal: Option<f32>,
    },
    Select(SelectionRange),
    SelectAll,
    SelectWord(Position),
    SelectLine(Position),
    Insert(String),
    Newline,
    Surround(Emphasis),
    Comment(String),
    Indent {
        out: bool,
    },
    MoveLines {
        down: bool,
    },
    Duplicate,
    Delete(Deletion),
    Accept(Range<Position>),
    Reject(Range<Position>),
    Undo,
    Redo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Emphasis {
    Strong,
    Emph,
}

impl Emphasis {
    pub(crate) fn marks(self) -> (&'static str, &'static str) {
        match self {
            Self::Strong => ("*", "#strong["),
            Self::Emph => ("_", "#emph["),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Motion {
    Left,
    LeftInLine,
    Right,
    WordLeft,
    WordRight,
    LineStart,
    LineEnd,
    DocumentStart,
    DocumentEnd,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Deletion {
    Backward,
    Forward,
    WordBackward,
    WordForward,
}
