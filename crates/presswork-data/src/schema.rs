/// The name of a key that stands for all names, for example the name of a work
/// in a bibliography.
pub const ANY_NAME: &str = "*";

/// A key that Presswork knows.
#[derive(Debug)]
pub struct Key {
    pub name: &'static str,
    /// The identifier of the text that describes what the key does.
    pub text: &'static str,
    pub shape: Shape,
    /// All correct values, or none if there are too many.
    pub values: &'static [&'static str],
    /// The keys in the table of this key. An empty list permits all keys.
    pub keys: &'static [Self],
}

impl Key {
    #[must_use]
    pub const fn new(name: &'static str, text: &'static str, shape: Shape) -> Self {
        Self {
            name,
            text,
            shape,
            values: &[],
            keys: &[],
        }
    }

    #[must_use]
    pub const fn with_values(mut self, values: &'static [&'static str]) -> Self {
        self.values = values;
        self
    }

    #[must_use]
    pub const fn with_keys(mut self, keys: &'static [Self]) -> Self {
        self.keys = keys;
        self
    }
}

/// The usual form of a value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Text,
    /// A number, a date, or `true` and `false`.
    Plain,
    List,
    Table,
    /// A list of tables, for example `[[export]]`.
    Tables,
}

/// The key with this path.
#[must_use]
pub fn find<'a>(keys: &'a [Key], path: &[impl AsRef<str>]) -> Option<&'a Key> {
    let (name, rest) = path.split_first()?;
    let name = name.as_ref();
    let key = keys
        .iter()
        .find(|key| key.name == name)
        .or_else(|| keys.iter().find(|key| key.name == ANY_NAME))?;
    if rest.is_empty() {
        Some(key)
    } else {
        find(key.keys, rest)
    }
}

/// The keys of the table with this path.
pub(crate) fn keys_in<'a>(keys: &'a [Key], path: &[String]) -> &'a [Key] {
    if path.is_empty() {
        return keys;
    }
    find(keys, path).map_or(&[], |key| key.keys)
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) static BOOK: [Key; 3] = [
        Key::new("project", "project", Shape::Table).with_keys(&[
            Key::new("name", "project-name", Shape::Text),
            Key::new("typst-corrections", "corrections", Shape::Plain)
                .with_values(&["true", "false"]),
        ]),
        Key::new("export", "export", Shape::Tables).with_keys(&[
            Key::new("name", "export-name", Shape::Text),
            Key::new("format", "format", Shape::Text).with_values(&["pdf", "png", "epub"]),
            Key::new("standards", "standards", Shape::List).with_values(&["a-2b", "ua-1"]),
        ]),
        Key::new("author", "author", Shape::Table).with_keys(&[Key::new(
            "address",
            "address",
            Shape::Table,
        )
        .with_keys(&[Key::new("city", "city", Shape::Text)])]),
    ];

    pub(crate) static WORKS: [Key; 1] =
        [Key::new(ANY_NAME, "work", Shape::Table).with_keys(&FIELDS)];

    static FIELDS: [Key; 5] = [
        Key::new("type", "type", Shape::Text).with_values(&["article", "book", "periodical"]),
        Key::new("title", "title", Shape::Text),
        Key::new("author", "author", Shape::Text).with_keys(&[
            Key::new("name", "person-name", Shape::Text),
            Key::new("given-name", "given-name", Shape::Text),
        ]),
        Key::new("serial-number", "serial-number", Shape::Table).with_keys(&[
            Key::new("doi", "doi", Shape::Text),
            Key::new(ANY_NAME, "serial", Shape::Text),
        ]),
        Key::new("parent", "parent", Shape::Table).with_keys(&FIELDS),
    ];

    fn text_of(keys: &[Key], path: &[&str]) -> Option<&'static str> {
        find(keys, path).map(|key| key.text)
    }

    #[test]
    fn a_path_finds_its_key() {
        assert_eq!(text_of(&BOOK, &["export", "format"]), Some("format"));
        assert_eq!(text_of(&BOOK, &["export"]), Some("export"));
        assert_eq!(text_of(&BOOK, &["export", "city"]), None);
        assert_eq!(text_of(&BOOK, &[]), None);
    }

    #[test]
    fn a_table_can_contain_a_table_of_the_same_kind() {
        let path = ["knuth", "parent", "parent", "title"];
        assert_eq!(text_of(&WORKS, &path), Some("title"));
    }

    #[test]
    fn a_name_that_is_known_comes_before_any_name() {
        let doi = ["knuth", "serial-number", "doi"];
        let other = ["knuth", "serial-number", "lccn"];
        assert_eq!(text_of(&WORKS, &doi), Some("doi"));
        assert_eq!(text_of(&WORKS, &other), Some("serial"));
    }
}
