use hayagriva::io::from_yaml_str;
use presswork_data::{
    ANY_NAME, Format, Key, Outline, Problem, Shape, problems, unknown_keys, with_unknown_keys,
};

/// The keys of a bibliography in the format of Typst.
pub static BIBLIOGRAPHY_KEYS: [Key; 1] =
    [Key::new(ANY_NAME, "key-work", Shape::Table).with_keys(&WORK)];

static WORK: [Key; 28] = [
    Key::new("type", "key-work-type", Shape::Text).with_values(TYPES),
    Key::new("title", "key-work-title", Shape::Text),
    Key::new("author", "key-work-author", Shape::Text).with_keys(PERSON),
    Key::new("date", "key-work-date", Shape::Plain),
    Key::new("parent", "key-work-parent", Shape::Table).with_keys(&WORK),
    Key::new("publisher", "key-work-publisher", Shape::Text).with_keys(PUBLISHER),
    Key::new("editor", "key-work-editor", Shape::Text).with_keys(PERSON),
    Key::new("affiliated", "key-work-affiliated", Shape::Table).with_keys(ROLE),
    Key::new("edition", "key-work-edition", Shape::Plain),
    Key::new("volume", "key-work-volume", Shape::Plain),
    Key::new("volume-total", "key-work-volume-total", Shape::Plain),
    Key::new("issue", "key-work-issue", Shape::Plain),
    Key::new("chapter", "key-work-chapter", Shape::Plain),
    Key::new("page-range", "key-work-page-range", Shape::Plain),
    Key::new("page-total", "key-work-page-total", Shape::Plain),
    Key::new("serial-number", "key-work-serial-number", Shape::Table).with_keys(SERIAL_NUMBER),
    Key::new("url", "key-work-url", Shape::Text).with_keys(LINK),
    Key::new("language", "key-work-language", Shape::Text),
    Key::new("genre", "key-work-genre", Shape::Text),
    Key::new("organization", "key-work-organization", Shape::Text),
    Key::new("location", "key-work-location", Shape::Text),
    Key::new("archive", "key-work-archive", Shape::Text),
    Key::new("archive-location", "key-work-archive-location", Shape::Text),
    Key::new("call-number", "key-work-call-number", Shape::Text),
    Key::new("time-range", "key-work-time-range", Shape::Plain),
    Key::new("runtime", "key-work-runtime", Shape::Plain),
    Key::new("note", "key-work-note", Shape::Text),
    Key::new("abstract", "key-work-abstract", Shape::Text),
];

const TYPES: &[&str] = &[
    "book",
    "article",
    "chapter",
    "anthology",
    "anthos",
    "periodical",
    "newspaper",
    "thesis",
    "report",
    "proceedings",
    "conference",
    "manuscript",
    "reference",
    "entry",
    "web",
    "blog",
    "post",
    "thread",
    "video",
    "audio",
    "scene",
    "performance",
    "exhibition",
    "artwork",
    "repository",
    "patent",
    "legislation",
    "case",
    "original",
    "misc",
];

const PERSON: &[Key] = &[
    Key::new("name", "key-person-name", Shape::Text),
    Key::new("given-name", "key-person-given-name", Shape::Text),
    Key::new("prefix", "key-person-prefix", Shape::Text),
    Key::new("suffix", "key-person-suffix", Shape::Text),
    Key::new("comma-suffix", "key-person-comma-suffix", Shape::Plain)
        .with_values(&["true", "false"]),
    Key::new("alias", "key-person-alias", Shape::Text),
];

const ROLE: &[Key] = &[
    Key::new("role", "key-role", Shape::Text).with_values(&[
        "translator",
        "afterword",
        "foreword",
        "introduction",
        "annotator",
        "commentator",
        "holder",
        "compiler",
        "founder",
        "collaborator",
        "organizer",
        "cast-member",
        "composer",
        "producer",
        "executive-producer",
        "writer",
        "cinematography",
        "director",
        "illustrator",
        "narrator",
    ]),
    Key::new("names", "key-role-names", Shape::Text).with_keys(PERSON),
];

const PUBLISHER: &[Key] = &[
    Key::new("name", "key-publisher-name", Shape::Text),
    Key::new("location", "key-publisher-location", Shape::Text),
];

const LINK: &[Key] = &[
    Key::new("value", "key-url-value", Shape::Text),
    Key::new("date", "key-url-date", Shape::Plain),
];

const SERIAL_NUMBER: &[Key] = &[
    Key::new("doi", "key-serial-doi", Shape::Text),
    Key::new("isbn", "key-serial-isbn", Shape::Text),
    Key::new("issn", "key-serial-issn", Shape::Text),
    Key::new("pmid", "key-serial-pmid", Shape::Text),
    Key::new("pmcid", "key-serial-pmcid", Shape::Text),
    Key::new("arxiv", "key-serial-arxiv", Shape::Text),
    Key::new("serial", "key-serial-serial", Shape::Text),
    Key::new(ANY_NAME, "key-serial-other", Shape::Text),
];

/// Whether a YAML file is a bibliography. A work in it has a type.
#[must_use]
pub fn is_bibliography(text: &str, outline: &Outline) -> bool {
    outline.entries.iter().any(|entry| {
        let [_, name] = entry.path.as_slice() else {
            return false;
        };
        let value = text[entry.value.clone()].to_lowercase();
        name == "type" && TYPES.contains(&value.trim_matches(['"', '\'']))
    })
}

/// The problems in the text of a bibliography, with their places.
#[must_use]
pub fn bibliography_problems(text: &str, outline: &Outline) -> Vec<Problem> {
    if outline.entries.is_empty()
        && text
            .lines()
            .all(|line| line.trim().is_empty() || line.starts_with('#'))
    {
        // Typst also accepts a bibliography without works.
        return Vec::new();
    }
    let error = from_yaml_str(text).err();
    if error.is_some() {
        let syntax = problems(Format::Yaml, text);
        if !syntax.is_empty() {
            return with_unknown_keys(Format::Yaml, syntax, &BIBLIOGRAPHY_KEYS, outline);
        }
    }
    let mut found = unknown_keys(&BIBLIOGRAPHY_KEYS, outline);
    found.extend(error.map(|error| {
        let place = error.location().map_or(0, |place| place.index());
        Problem::invalid(text, place..place, &error.to_string())
    }));
    found.sort_by_key(|problem| problem.range.start);
    found
}

#[cfg(test)]
mod tests {
    use presswork_data::{ProblemKind, find};

    use super::*;

    fn found(text: &str) -> Vec<(&str, ProblemKind)> {
        bibliography_problems(text, &Format::Yaml.outline(text))
            .into_iter()
            .map(|problem| (&text[problem.range], problem.kind))
            .collect()
    }

    fn values(path: &[&str]) -> Vec<&'static str> {
        find(&BIBLIOGRAPHY_KEYS, path).map_or_else(Vec::new, |key| key.values.to_vec())
    }

    /// The names in an error such as “unknown variant `a`, expected one of `b`, `c`”.
    fn expected(text: &str) -> Vec<String> {
        let message = from_yaml_str(text).unwrap_err().to_string();
        let (_, names) = message.split_once("expected one of ").unwrap_or_default();
        let mut names: Vec<String> = names
            .split('`')
            .skip(1)
            .step_by(2)
            // Each type also has a name with a capital letter.
            .filter(|name| name.starts_with(char::is_lowercase))
            .map(str::to_owned)
            .collect();
        names.sort_unstable();
        names
    }

    fn sorted(mut names: Vec<&'static str>) -> Vec<&'static str> {
        names.sort_unstable();
        names
    }

    #[test]
    fn typst_knows_the_same_types_and_roles() {
        assert_eq!(expected("a:\n  type: x\n"), sorted(values(&["a", "type"])));
        assert_eq!(
            expected("a:\n  type: book\n  affiliated:\n    role: x\n    names: B\n"),
            sorted(values(&["a", "affiliated", "role"]))
        );
    }

    #[test]
    fn typst_reads_each_field() {
        let work = [
            ("title", "A"),
            (
                "author",
                "{ name: Goethe, given-name: Johann, prefix: von, suffix: Jr., comma-suffix: true, alias: G }",
            ),
            ("date", "2020-01-02"),
            ("parent", "{ type: periodical, title: B }"),
            ("publisher", "{ name: C, location: D }"),
            ("editor", "[E, F]"),
            ("affiliated", "{ role: translator, names: H }"),
            ("edition", "2"),
            ("volume", "1"),
            ("volume-total", "3"),
            ("issue", "4"),
            ("chapter", "5"),
            ("page-range", "6-7"),
            ("page-total", "8"),
            ("serial-number", "{ doi: 10.1/x }"),
            ("url", "{ value: 'https://example.org', date: 2020-01-02 }"),
            ("language", "en"),
            ("genre", "I"),
            ("organization", "J"),
            ("location", "K"),
            ("archive", "L"),
            ("archive-location", "M"),
            ("call-number", "N"),
            ("time-range", "'00:01-00:02'"),
            ("runtime", "'01:00:00'"),
            ("note", "O"),
            ("abstract", "P"),
        ];
        let names: Vec<&str> = WORK.iter().map(|key| key.name).skip(1).collect();
        let used: Vec<&str> = work.iter().map(|(name, _)| *name).collect();
        assert_eq!(used, names);

        for (name, value) in work {
            let library = from_yaml_str(&format!("a:\n  type: book\n  {name}: {value}\n")).unwrap();
            let entry = library.get("a").unwrap();
            assert!(
                entry.has(name) || (name == "parent" && entry.parents().len() == 1),
                "{name}"
            );
        }
    }

    #[test]
    fn a_work_with_a_type_makes_a_bibliography() {
        let is_one = |text: &str| is_bibliography(text, &Format::Yaml.outline(text));

        assert!(is_one("a:\n  title: B\n  type: Book\n"));
        assert!(!is_one("a:\n  type: heading\n"));
        assert!(!is_one("type: book\n"));
        assert!(!is_one(""));
    }

    #[test]
    fn a_wrong_field_has_its_place() {
        assert_eq!(found(""), []);
        assert_eq!(found("# Works\n\n"), []);
        assert_eq!(found("a:\n  type: book\n  title: B\n"), []);
        assert_eq!(
            found("a:\n  type: book\n  tilte: B\n"),
            [(
                "tilte",
                ProblemKind::UnknownKey {
                    name: "tilte".to_owned(),
                    similar: Some("title"),
                }
            )]
        );
        assert_eq!(
            found("a:\n  title: B\n"),
            [(
                "title: B",
                ProblemKind::Invalid("a: no entry type for `a`".to_owned())
            )]
        );
    }

    #[test]
    fn a_wrong_value_has_its_place() {
        let text = "a:\n  type: book\n  title: B\nb:\n  type: book\n  date: soon\n";
        let places: Vec<&str> = found(text).into_iter().map(|(place, _)| place).collect();

        assert_eq!(places, ["soon"]);
    }
}
