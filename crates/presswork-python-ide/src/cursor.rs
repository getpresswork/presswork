use std::path::Path;

use ruff_db::parsed::{ParsedModuleRef, parsed_module};
use ruff_db::system::System as _;
use ruff_python_ast::token::{Token, TokenKind};
use ruff_python_ast::visitor::source_order::{SourceOrderVisitor, TraversalSignal, walk_body};
use ruff_python_ast::{AnyNodeRef, PySourceType};
use ruff_python_parser::parse_unchecked_source;
use ruff_text_size::{Ranged, TextRange, TextSize};
use ty_python_semantic::{Db as _, SemanticModel};

use crate::Engine;

/// The word before the cursor and the parts of its statement.
pub(crate) struct Word<'a> {
    /// The start of the word. Without a word, this is the cursor.
    pub(crate) start: usize,
    pub(crate) typed: &'a str,
    pub(crate) is_keyword: bool,
    /// The kinds of the parts from the start of the statement to the word.
    pub(crate) before: Vec<(TokenKind, usize)>,
}

impl<'a> Word<'a> {
    /// The word at the offset. A comment, a string, and a number have no words.
    pub(crate) fn at(text: &'a str, offset: usize) -> Option<Self> {
        let parsed = parse_unchecked_source(text, PySourceType::Python);
        let tokens = parsed.tokens();
        let cursor = TextSize::try_from(offset).ok()?;
        if tokens.iter().any(|token| hides_words(token, cursor)) {
            return None;
        }
        let is_word = |token: &&Token| {
            let is_name = token.kind() == TokenKind::Identifier || token.kind().is_keyword();
            is_name && token.start() < cursor && cursor <= token.end()
        };
        let word = tokens.iter().find(is_word);
        let start = word.map_or(offset, |token| token.start().to_usize());
        let mut before = Vec::new();
        for token in tokens {
            if token.start().to_usize() >= start {
                break;
            }
            match token.kind() {
                TokenKind::Newline | TokenKind::Semi => before.clear(),
                TokenKind::Indent
                | TokenKind::Dedent
                | TokenKind::NonLogicalNewline
                | TokenKind::Comment => {}
                kind => before.push((kind, token.start().to_usize())),
            }
        }
        Some(Self {
            start,
            typed: text.get(start..offset)?,
            is_keyword: word.is_some_and(|token| token.kind().is_keyword()),
            before,
        })
    }

    pub(crate) fn previous(&self) -> Option<TokenKind> {
        self.before.last().map(|(kind, _)| *kind)
    }
}

fn hides_words(token: &Token, cursor: TextSize) -> bool {
    let range = token.range();
    match token.kind() {
        TokenKind::Comment | TokenKind::Int | TokenKind::Float | TokenKind::Complex => {
            range.start() < cursor && cursor <= range.end()
        }
        TokenKind::String
        | TokenKind::FStringStart
        | TokenKind::FStringMiddle
        | TokenKind::TStringStart
        | TokenKind::TStringMiddle => range.start() < cursor && cursor < range.end(),
        _ => false,
    }
}

/// A file of the project as the type checker reads it.
pub(crate) struct Module<'db> {
    pub(crate) model: SemanticModel<'db>,
    pub(crate) parsed: ParsedModuleRef,
}

impl Module<'_> {
    /// The nodes at the offset. An outer node is before its inner nodes.
    pub(crate) fn nodes(&self, offset: usize) -> Vec<AnyNodeRef<'_>> {
        let Ok(offset) = TextSize::try_from(offset) else {
            return Vec::new();
        };
        let mut nodes = Nodes {
            offset,
            found: Vec::new(),
        };
        walk_body(&mut nodes, &self.parsed.syntax().body);
        nodes.found
    }
}

struct Nodes<'a> {
    offset: TextSize,
    found: Vec<AnyNodeRef<'a>>,
}

impl<'a> SourceOrderVisitor<'a> for Nodes<'a> {
    fn enter_node(&mut self, node: AnyNodeRef<'a>) -> TraversalSignal {
        let range: TextRange = node.range();
        if !range.contains_inclusive(self.offset) {
            return TraversalSignal::Skip;
        }
        self.found.push(node);
        TraversalSignal::Traverse
    }
}

impl Engine {
    pub(crate) fn text(&self, file: &Path) -> Option<String> {
        self.db.disk.read_to_string(&self.path(file)?).ok()
    }

    pub(crate) fn module(&self, file: &Path) -> Option<Module<'_>> {
        let program_file = self.db.program_file(self.file(file)?);
        Some(Module {
            model: SemanticModel::new(&self.db, program_file),
            parsed: parsed_module(&self.db, program_file.python_file(&self.db)).load(&self.db),
        })
    }
}
