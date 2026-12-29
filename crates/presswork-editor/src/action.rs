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

impl Action {
    #[must_use]
    pub fn changes_text(&self) -> bool {
        match self {
            Self::Replace { .. }
            | Self::ReplaceAll(_)
            | Self::Paste(_)
            | Self::Insert(_)
            | Self::Newline
            | Self::Surround(_)
            | Self::Comment(_)
            | Self::Indent { .. }
            | Self::MoveLines { .. }
            | Self::Duplicate
            | Self::Delete(_)
            | Self::Accept(_)
            | Self::Reject(_)
            | Self::Undo
            | Self::Redo => true,
            Self::AddCursor(_)
            | Self::AddCursorLine { .. }
            | Self::SelectNext
            | Self::SelectEvery
            | Self::SingleCursor
            | Self::MoveEach { .. }
            | Self::Fold(_)
            | Self::Unfold(_)
            | Self::Move { .. }
            | Self::MoveTo { .. }
            | Self::Select(_)
            | Self::SelectAll
            | Self::SelectWord(_)
            | Self::SelectLine(_) => false,
        }
    }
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
    LineBackward,
    LineForward,
}
