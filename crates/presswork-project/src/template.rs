type File = (&'static str, &'static str);

pub(crate) const TITLE: &str = "PROJECT TITLE";

const EMPTY: [File; 1] = [("main.typ", "= PROJECT TITLE\n")];
const BOOK: [File; 3] = [
    ("main.typ", include_str!("../templates/book/main.typ")),
    (
        "chapters/one.typ",
        include_str!("../templates/book/chapters/one.typ"),
    ),
    (
        "chapters/two.typ",
        include_str!("../templates/book/chapters/two.typ"),
    ),
];
const ARTICLE: [File; 2] = [
    ("main.typ", include_str!("../templates/article/main.typ")),
    ("works.bib", include_str!("../templates/article/works.bib")),
];
const REPORT: [File; 1] = [("main.typ", include_str!("../templates/report/main.typ"))];

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Template {
    #[default]
    Empty,
    Book,
    Article,
    Report,
}

impl Template {
    pub const ALL: [Self; 4] = [Self::Empty, Self::Book, Self::Article, Self::Report];

    pub(crate) fn files(self) -> &'static [File] {
        match self {
            Self::Empty => &EMPTY,
            Self::Book => &BOOK,
            Self::Article => &ARTICLE,
            Self::Report => &REPORT,
        }
    }
}
