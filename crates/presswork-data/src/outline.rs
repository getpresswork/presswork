use std::ops::Range;

/// What a part of the text is. The editor has a color for each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TokenKind {
    Comment,
    Key,
    /// The name of a table in TOML, with its brackets.
    Header,
    Text,
    Number,
    /// `true`, `false`, or `null`.
    Constant,
    Mark,
    /// An anchor, an alias, or a tag in YAML.
    Link,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub range: Range<usize>,
    pub kind: TokenKind,
}

/// A key and its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The names from the top of the file to this key. The items of a list have
    /// the path of the list.
    pub path: Vec<String>,
    /// The table of the key. Two tables of one list have different numbers.
    pub table: usize,
    pub key: Range<usize>,
    /// The place of the value. It is empty if there is no value.
    pub value: Range<usize>,
}

impl Entry {
    /// The name of the key in its table.
    #[must_use]
    pub fn name(&self) -> &str {
        self.path.last().map_or("", String::as_str)
    }
}

/// The parts of a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Outline {
    /// The colored parts in the order of the text. They do not overlap.
    pub tokens: Vec<Token>,
    pub entries: Vec<Entry>,
}

impl Outline {
    /// The first entry with this path.
    #[must_use]
    pub fn entry(&self, path: &[&str]) -> Option<&Entry> {
        self.entries.iter().find(|entry| entry.path == path)
    }

    /// The entries of one table of a list, for example of the second `[[export]]`.
    #[must_use]
    pub fn table(&self, list: &str, index: usize) -> Vec<&Entry> {
        let entries = || {
            self.entries
                .iter()
                .filter(|entry| matches!(entry.path.as_slice(), [first, _] if first == list))
        };
        let mut tables: Vec<usize> = entries().map(|entry| entry.table).collect();
        tables.dedup();
        let Some(table) = tables.get(index) else {
            return Vec::new();
        };
        entries().filter(|entry| entry.table == *table).collect()
    }
}

/// What the author can write at a place in the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Place {
    /// A key in the table with this path.
    Key {
        path: Vec<String>,
        /// The table, if it already has a key.
        table: Option<usize>,
        from: usize,
        /// The number of characters before the key in its line.
        column: usize,
    },
    /// The name of a table in brackets.
    Header { from: usize, is_list: bool },
    /// The value of the key with this path.
    Value { path: Vec<String>, from: usize },
}

#[cfg(test)]
mod tests {
    use crate::Format;

    #[test]
    fn a_list_of_tables_has_the_entries_of_each_table() {
        let text = "[[rule]]\ntext = 1\n\n[other]\na = 1\n\n[[rule]]\ntext = 2\nmessage = 3\n";
        let outline = Format::Toml.outline(text);
        let table = |index| -> Vec<&str> {
            outline
                .table("rule", index)
                .into_iter()
                .map(|entry| &text[entry.key.start..entry.value.end])
                .collect()
        };

        assert_eq!(table(0), ["text = 1"]);
        assert_eq!(table(1), ["text = 2", "message = 3"]);
        assert_eq!(table(2), <[&str; 0]>::default());
    }
}
