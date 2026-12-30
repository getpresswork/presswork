use std::ops::Range;
use std::time::{Duration, Instant};

use crate::buffer::Buffer;
use crate::change::{Assoc, ChangeSet};
use crate::error::TextError;
use crate::position::Position;
use crate::selection::Selection;
use crate::suggestion::{Suggestion, map_all};
use crate::transaction::Transaction;

pub const GROUP_DELAY: Duration = Duration::from_millis(500);

#[derive(Debug, Clone)]
struct Entry {
    changes: ChangeSet,
    selection: Selection,
    suggestions: Vec<Suggestion>,
    replaced: Vec<Suggestion>,
}

impl Entry {
    /// Moves the entry past a change of another person. The second value is the same change for
    /// the text before this entry, which is the text of the entry below.
    fn past(&self, remote: &ChangeSet) -> Result<(Self, ChangeSet), TextError> {
        let below = remote.map(&self.changes, true)?;
        let entry = Self {
            changes: self.changes.map(remote, false)?,
            selection: self.selection.map(&below),
            suggestions: map_all(&self.suggestions, &below),
            replaced: map_all(&self.replaced, remote),
        };
        Ok((entry, below))
    }
}

#[derive(Debug, Clone)]
struct Layer {
    entry: Entry,
    /// Changes of other persons that this entry and the entries below it do not have yet.
    remote: Option<ChangeSet>,
}

/// The entries of one direction. The last entry always agrees with the text. The other entries
/// wait with the changes of other persons until they are the last one. So such a change takes
/// the same time after ten entries and after ten thousand.
#[derive(Debug, Clone, Default)]
struct Stack(Vec<Layer>);

impl Stack {
    fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    fn clear(&mut self) {
        self.0.clear();
    }

    fn push(&mut self, entry: Entry) {
        self.0.push(Layer {
            entry,
            remote: None,
        });
    }

    fn last_mut(&mut self) -> Option<&mut Entry> {
        self.0.last_mut().map(|layer| &mut layer.entry)
    }

    fn pop(&mut self) -> Result<Option<Entry>, TextError> {
        let last = self.0.pop();
        self.settle()?;
        Ok(last.map(|layer| layer.entry))
    }

    fn rebase(&mut self, remote: &ChangeSet) -> Result<(), TextError> {
        self.wait(remote)?;
        self.settle()
    }

    fn wait(&mut self, remote: &ChangeSet) -> Result<(), TextError> {
        if let Some(last) = self.0.last_mut() {
            last.remote = Some(match &last.remote {
                Some(earlier) => earlier.compose(remote)?,
                None => remote.clone(),
            });
        }
        Ok(())
    }

    fn settle(&mut self) -> Result<(), TextError> {
        while let Some(Layer {
            entry,
            remote: Some(remote),
        }) = self.0.last()
        {
            let (moved, below) = entry.past(remote)?;
            let stays = entry.changes.is_empty() || !moved.changes.is_empty();
            self.0.pop();
            self.wait(&below)?;
            if stays {
                self.push(moved);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone)]
struct Last {
    time: Instant,
    touched: Vec<Range<usize>>,
}

#[derive(Debug, Clone)]
pub struct History {
    undo: Stack,
    redo: Stack,
    last: Option<Last>,
    group_delay: Duration,
}

impl Default for History {
    fn default() -> Self {
        Self::with_group_delay(GROUP_DELAY)
    }
}

impl History {
    #[must_use]
    pub fn with_group_delay(group_delay: Duration) -> Self {
        Self {
            undo: Stack::default(),
            redo: Stack::default(),
            last: None,
            group_delay,
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    pub fn record(
        &mut self,
        inverse: ChangeSet,
        changes: &ChangeSet,
        selection: Selection,
        suggestions: Vec<Suggestion>,
        replaced: Vec<Suggestion>,
        at: Instant,
    ) -> Result<(), TextError> {
        let joins = self.last.as_ref().is_some_and(|last| {
            at.saturating_duration_since(last.time) < self.group_delay
                && changes.replacements().any(|(old, _, _)| {
                    last.touched
                        .iter()
                        .any(|range| old.start <= range.end && range.start <= old.end)
                })
        });
        match self.undo.last_mut() {
            Some(entry) if joins => {
                entry.changes = inverse.compose(&entry.changes)?;
                entry.replaced = replaced;
            }
            _ => self.undo.push(Entry {
                changes: inverse,
                selection,
                suggestions,
                replaced,
            }),
        }
        self.redo.clear();
        self.last = Some(Last {
            time: at,
            touched: changes.replacements().map(|(_, new, _)| new).collect(),
        });
        Ok(())
    }

    pub fn break_group(&mut self) {
        self.last = None;
    }

    pub fn undo(
        &mut self,
        buffer: &Buffer,
        selection: &Selection,
        suggestions: &[Suggestion],
    ) -> Result<Option<Transaction>, TextError> {
        self.last = None;
        step(
            &mut self.undo,
            &mut self.redo,
            buffer,
            selection,
            suggestions,
        )
    }

    pub fn redo(
        &mut self,
        buffer: &Buffer,
        selection: &Selection,
        suggestions: &[Suggestion],
    ) -> Result<Option<Transaction>, TextError> {
        self.last = None;
        step(
            &mut self.redo,
            &mut self.undo,
            buffer,
            selection,
            suggestions,
        )
    }

    pub fn rebase(&mut self, remote: &ChangeSet) -> Result<(), TextError> {
        self.undo.rebase(remote)?;
        self.redo.rebase(remote)?;
        if let Some(last) = &mut self.last {
            for range in &mut last.touched {
                let start = remote.map_position(Position::new(range.start), Assoc::Before);
                let end = remote.map_position(Position::new(range.end), Assoc::After);
                *range = start.offset()..end.offset();
            }
        }
        Ok(())
    }
}

fn step(
    from: &mut Stack,
    to: &mut Stack,
    buffer: &Buffer,
    selection: &Selection,
    suggestions: &[Suggestion],
) -> Result<Option<Transaction>, TextError> {
    let Some(entry) = from.pop()? else {
        return Ok(None);
    };
    let reverse = match entry.changes.invert(buffer) {
        Ok(reverse) => reverse,
        Err(error) => {
            from.push(entry);
            return Err(error);
        }
    };
    let restored = restored(&entry, suggestions);
    to.push(Entry {
        changes: reverse,
        selection: selection.clone(),
        suggestions: suggestions.to_vec(),
        replaced: restored.clone(),
    });
    Ok(Some(
        Transaction::new(entry.changes)
            .with_selection(entry.selection)
            .with_suggestions(restored),
    ))
}

fn restored(entry: &Entry, current: &[Suggestion]) -> Vec<Suggestion> {
    let left = map_all(&entry.replaced, &entry.changes);
    let added: Vec<&Suggestion> = entry
        .replaced
        .iter()
        .filter(|suggestion| {
            suggestion
                .map(&entry.changes)
                .is_none_or(|mapped| !entry.suggestions.contains(&mapped))
        })
        .collect();
    let mut result: Vec<Suggestion> = current
        .iter()
        .filter(|suggestion| !added.contains(suggestion))
        .filter_map(|suggestion| suggestion.map(&entry.changes))
        .collect();
    for suggestion in &entry.suggestions {
        if !left.contains(suggestion) && !result.contains(suggestion) {
            result.push(suggestion.clone());
        }
    }
    result.sort_by_key(|suggestion| (suggestion.range.start, suggestion.range.end));
    result
}
