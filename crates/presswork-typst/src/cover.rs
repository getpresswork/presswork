use std::fmt::Write as _;
use std::ops::Range;
use std::path::Path;
use std::sync::{Arc, LazyLock};

use presswork_project::is_isbn;
use typst::model::Document as _;
use typst::syntax::ast::{self, AstNode as _};
use typst::syntax::{LinkedNode, SyntaxKind, SyntaxNode, parse};
use typst_layout::PagedDocument;

use crate::clock::today;
use crate::cover_papers;
use crate::fonts::Fonts;
use crate::ide::Analysis;
use crate::paths::quoted;
use crate::render::{PageImage, render_page};
use crate::stack::with_stack;
use crate::world::World;

pub const COVER_FILE: &str = "cover.typ";
pub(crate) const PAGES_INPUT: &str = "pages";
pub(crate) const FRONT_INPUT: (&str, &str) = ("part", "front");
pub(crate) const GUIDES_INPUT: &str = "guides";
const BODY: &str = include_str!("cover.typ");
const HEAD: &str = "// The cover of the book. Presswork made this file, and you can change it.
// At each export, Presswork gives the number of pages of the book to this file.
// So the width of the spine is always correct.
";
const POINTS_PER_INCH: f64 = 72.0;
const MILLIMETERS_PER_INCH: f64 = 25.4;
const UNITS: [(&str, f64); 4] = [
    ("mm", 1.0),
    ("cm", 10.0),
    ("in", MILLIMETERS_PER_INCH),
    ("pt", MILLIMETERS_PER_INCH / POINTS_PER_INCH),
];
const PRICE_DIGITS: usize = 5;

static FONTS: LazyLock<Arc<Fonts>> = LazyLock::new(|| Arc::new(Fonts::embedded()));

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CoverField {
    Title,
    Subtitle,
    Author,
    Blurb,
    Isbn,
    Price,
    Width,
    Height,
    Bleed,
    Sheet,
    Extra,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cover {
    pub title: String,
    pub subtitle: String,
    pub author: String,
    pub blurb: String,
    pub isbn: String,
    pub price: String,
    pub width: String,
    pub height: String,
    pub bleed: String,
    pub sheet: String,
    pub extra: String,
    /// A paper of a printer that has a table of spine widths. It replaces `sheet` and `extra`.
    pub paper: String,
    pub background: String,
    pub ink: String,
    pub pages: usize,
}

impl Default for Cover {
    fn default() -> Self {
        Self {
            title: String::new(),
            subtitle: String::new(),
            author: String::new(),
            blurb: String::new(),
            isbn: String::new(),
            price: String::new(),
            width: "148mm".to_owned(),
            height: "210mm".to_owned(),
            bleed: "3mm".to_owned(),
            sheet: "0.11mm".to_owned(),
            extra: "0mm".to_owned(),
            paper: String::new(),
            background: "cmyk(85%, 60%, 35%, 30%)".to_owned(),
            ink: "cmyk(0%, 0%, 0%, 0%)".to_owned(),
            pages: 200,
        }
    }
}

impl Cover {
    #[must_use]
    pub fn read(text: &str) -> Option<Self> {
        let bindings = bindings(text);
        let code = |name: &str| {
            bindings
                .iter()
                .find(|binding| binding.name == name)
                .map(|binding| (&binding.value, &text[binding.range.clone()]))
        };
        let string = |name: &str| code(name).and_then(|(value, _)| string_of(value));
        let (trim, _) = code("trim")?;
        let (pages, _) = code("pages")?;
        Some(Self {
            title: string("title")?,
            subtitle: string("subtitle").unwrap_or_default(),
            author: string("author").unwrap_or_default(),
            blurb: code("blurb").map_or_else(String::new, |(_, code)| {
                let inner = code
                    .strip_prefix('[')
                    .and_then(|code| code.strip_suffix(']'))
                    .unwrap_or(code);
                inner.trim().to_owned()
            }),
            isbn: string("isbn").unwrap_or_default(),
            price: string("price").unwrap_or_default(),
            width: entry(trim, "width")?,
            height: entry(trim, "height")?,
            bleed: code("bleed")?.1.to_owned(),
            sheet: code("sheet")?.1.to_owned(),
            extra: code("extra").map_or_else(|| "0mm".to_owned(), |(_, code)| code.to_owned()),
            paper: string("paper").unwrap_or_default(),
            background: code("background").map_or_else(String::new, |(_, code)| code.to_owned()),
            ink: code("ink").map_or_else(String::new, |(_, code)| code.to_owned()),
            pages: count(pages)?,
        })
    }

    #[must_use]
    pub fn source(&self) -> String {
        let mut text = HEAD.to_owned();
        for (name, value) in self.values() {
            if matches!(name, "title" | "trim" | "background") {
                text.push('\n');
            }
            let _ = writeln!(text, "#let {name} = {value}");
        }
        text.push_str("#let font = \"Libertinus Serif\"\n\n");
        text.push_str(&cover_papers::code());
        text.push_str(BODY);
        text
    }

    #[must_use]
    pub fn write(&self, text: &str) -> String {
        let values = self.values();
        let mut changed = if self.paper.is_empty() || has_paper(text) {
            text.to_owned()
        } else {
            // A file of an older version gets the list of papers.
            let code = format!("#let paper = \"\"\n{}", cover_papers::code());
            text.replacen(cover_papers::OLD_SPINE, &code, 1)
        };
        let text = changed.clone();
        let text = text.as_str();
        for binding in bindings(text).into_iter().rev() {
            if let Some((_, value)) = values
                .iter()
                .find(|(name, value)| *name == binding.name && !value.is_empty())
            {
                changed.replace_range(binding.range, value);
            }
        }
        changed
    }

    /// Finds out if this cover file can use a paper that has a table of spine widths.
    #[must_use]
    pub fn takes_papers(text: &str) -> bool {
        has_paper(text) || text.contains(cover_papers::OLD_SPINE)
    }

    fn values(&self) -> [(&'static str, String); 14] {
        [
            ("title", quoted(&self.title)),
            ("subtitle", quoted(&self.subtitle)),
            ("author", quoted(&self.author)),
            ("isbn", quoted(self.isbn.trim())),
            ("price", quoted(self.price.trim())),
            ("blurb", format!("[\n{}\n]", self.blurb.trim())),
            (
                "trim",
                format!(
                    "(width: {}, height: {})",
                    self.width.trim(),
                    self.height.trim()
                ),
            ),
            ("bleed", self.bleed.trim().to_owned()),
            ("sheet", self.sheet.trim().to_owned()),
            ("extra", self.extra.trim().to_owned()),
            ("paper", quoted(self.paper.trim())),
            (
                "pages",
                format!(
                    "int(sys.inputs.at(\"{PAGES_INPUT}\", default: \"{}\"))",
                    self.pages
                ),
            ),
            ("background", self.background.clone()),
            ("ink", self.ink.clone()),
        ]
    }

    #[must_use]
    pub fn problems(&self) -> Vec<CoverField> {
        let is_long = |text: &str| millimeters(text).is_some_and(|length| length > 0.0);
        let mut problems = Vec::new();
        if self.title.trim().is_empty() {
            problems.push(CoverField::Title);
        }
        if !is_content(&self.blurb) {
            problems.push(CoverField::Blurb);
        }
        if !self.isbn.trim().is_empty() && !is_isbn(&self.isbn) {
            problems.push(CoverField::Isbn);
        }
        let price = self.price.trim();
        let is_price =
            price.len() == PRICE_DIGITS && price.bytes().all(|byte| byte.is_ascii_digit());
        if !price.is_empty() && !is_price {
            problems.push(CoverField::Price);
        }
        if !is_long(&self.width) {
            problems.push(CoverField::Width);
        }
        if !is_long(&self.height) {
            problems.push(CoverField::Height);
        }
        if millimeters(&self.bleed).is_none() {
            problems.push(CoverField::Bleed);
        }
        if !is_long(&self.sheet) {
            problems.push(CoverField::Sheet);
        }
        if millimeters(&self.extra).is_none() {
            problems.push(CoverField::Extra);
        }
        problems
    }

    #[must_use]
    pub fn spine_millimeters(&self) -> Option<f64> {
        if cover_papers::is_paper(self.paper.trim()) {
            let inches = cover_papers::spine_inches(self.paper.trim(), self.pages)?;
            return Some(inches * MILLIMETERS_PER_INCH);
        }
        let sheets = u32::try_from(self.pages.div_ceil(2)).ok()?;
        Some(f64::from(sheets) * millimeters(&self.sheet)? + millimeters(&self.extra)?)
    }
}

impl Analysis {
    #[must_use]
    pub fn cover(&self) -> Cover {
        let mut cover = Cover::default();
        let Some(document) = self.document() else {
            return cover;
        };
        let info = document.info();
        cover.title = info
            .title
            .as_ref()
            .map_or_else(String::new, ToString::to_string);
        cover.author = info
            .author
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        cover.pages = document.pages().len();
        if let Some(page) = document.pages().first() {
            cover.width = measure(page.frame.width().to_mm());
            cover.height = measure(page.frame.height().to_mm());
        }
        cover
    }
}

fn measure(millimeters: f64) -> String {
    let text = format!("{millimeters:.1}");
    format!("{}mm", text.strip_suffix(".0").unwrap_or(&text))
}

#[must_use]
pub fn cover_picture(
    root: &Path,
    file: &Path,
    text: &str,
    pages: usize,
    pixel_per_pt: f32,
) -> Option<PageImage> {
    let mut world =
        World::open(Arc::clone(&FONTS), today(), root.to_path_buf(), file).with_inputs(&[
            (PAGES_INPUT, pages.to_string()),
            (GUIDES_INPUT, "yes".to_owned()),
        ]);
    world.set_main_text(text);
    let compiled = with_stack(|| typst::compile::<PagedDocument>(&world));
    let document = compiled.output.ok()?;
    render_page(&document, 0, pixel_per_pt, false)
}

fn has_paper(text: &str) -> bool {
    bindings(text).iter().any(|binding| binding.name == "paper")
}

fn millimeters(text: &str) -> Option<f64> {
    let text = text.trim();
    let (number, size) = UNITS
        .iter()
        .find_map(|(unit, size)| Some((text.strip_suffix(unit)?, size)))?;
    let is_plain = number
        .bytes()
        .all(|byte| byte.is_ascii_digit() || byte == b'.');
    number
        .parse::<f64>()
        .ok()
        .filter(|_| is_plain)
        .map(|number| number * size)
}

pub(crate) fn is_content(text: &str) -> bool {
    let code = format!("#[\n{text}\n]");
    let root = parse(&code);
    let mut children = root.children().skip(1);
    let is_block = children
        .next()
        .is_some_and(|node| node.kind() == SyntaxKind::ContentBlock);
    is_block && children.next().is_none() && root.errors_and_warnings().0.is_empty()
}

struct Binding {
    name: String,
    range: Range<usize>,
    value: SyntaxNode,
}

fn bindings(text: &str) -> Vec<Binding> {
    let root = parse(text);
    LinkedNode::new(&root)
        .children()
        .filter_map(|node| {
            let binding = node.cast::<ast::LetBinding<'_>>()?;
            let ast::LetBindingKind::Normal(ast::Pattern::Normal(ast::Expr::Ident(name))) =
                binding.kind()
            else {
                return None;
            };
            let value = binding.init()?.to_untyped().clone();
            let range = node.children().next_back()?.range();
            Some(Binding {
                name: name.get().to_string(),
                range,
                value,
            })
        })
        .collect()
}

fn string_of(value: &SyntaxNode) -> Option<String> {
    value
        .cast::<ast::Str<'_>>()
        .map(|text| text.get().to_string())
}

fn entry(value: &SyntaxNode, name: &str) -> Option<String> {
    let dict = value.cast::<ast::Dict<'_>>()?;
    dict.items().find_map(|item| match item {
        ast::DictItem::Named(named) if named.name().as_str() == name => {
            Some(named.expr().to_untyped().full_text().to_string())
        }
        _ => None,
    })
}

fn count(value: &SyntaxNode) -> Option<usize> {
    if let Some(number) = value.cast::<ast::Int<'_>>() {
        return usize::try_from(number.get()).ok();
    }
    if let Some(named) = value.cast::<ast::Named<'_>>()
        && named.name().as_str() == "default"
    {
        return string_of(named.expr().to_untyped())?.parse().ok();
    }
    value.children().find_map(count)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cover() -> Cover {
        Cover {
            title: "Paper \"and\" Ink".to_owned(),
            subtitle: "A Small Handbook".to_owned(),
            author: "Ann Field".to_owned(),
            blurb: "Good books start with *good* paper.".to_owned(),
            isbn: "978-0-306-40615-7".to_owned(),
            ..Cover::default()
        }
    }

    fn picture(text: &str, pages: usize) -> PageImage {
        cover_picture(Path::new("."), Path::new(COVER_FILE), text, pages, 1.0).unwrap()
    }

    #[test]
    fn a_new_cover_reads_back_with_the_same_values() {
        assert_eq!(Cover::read(&cover().source()), Some(cover()));
    }

    #[test]
    fn a_change_keeps_the_design_of_the_user() {
        let text = cover()
            .source()
            .replace("cmyk(85%, 60%, 35%, 30%)", "luma(20%)")
            + "\n#place(center)[A sticker]\n";
        let next = Cover {
            title: "Ink".to_owned(),
            blurb: String::new(),
            sheet: "0.1144mm".to_owned(),
            pages: 96,
            ..Cover::read(&text).unwrap()
        };

        let changed = next.write(&text);

        assert_eq!(Cover::read(&changed), Some(next));
        assert!(changed.contains("#let background = luma(20%)"));
        assert!(changed.ends_with("[A sticker]\n"));
    }

    #[test]
    fn a_paper_with_a_table_gives_the_spine_of_the_printer() {
        let next = Cover {
            paper: "ingramspark white 50".to_owned(),
            pages: 144,
            ..cover()
        };
        let text = next.source();

        assert_eq!(Cover::read(&text).as_ref(), Some(&next));
        // The calculator of the printer gives 0.308 inch for 144 pages.
        let spine = next.spine_millimeters().unwrap();
        assert!((spine - 0.308 * MILLIMETERS_PER_INCH).abs() < 1e-9);
        let typed = Cover {
            paper: String::new(),
            sheet: "0in".to_owned(),
            extra: "0.308in".to_owned(),
            ..next
        };
        assert_eq!(
            picture(&text, 144).width,
            picture(&typed.source(), 144).width
        );
        assert!(picture(&text, 144).width < picture(&text, 400).width);
    }

    #[test]
    fn a_cover_of_an_older_version_gets_the_papers() {
        let old = cover()
            .source()
            .replace(&cover_papers::code(), cover_papers::OLD_SPINE);
        let old = old.replace("#let paper = \"\"\n", "") + "\n#place(center)[A sticker]\n";
        assert!(!has_paper(&old) && Cover::takes_papers(&old));
        let next = Cover {
            paper: "ingramspark creme".to_owned(),
            ..Cover::read(&old).unwrap()
        };

        let changed = next.write(&old);

        assert_eq!(Cover::read(&changed), Some(next));
        assert!(changed.ends_with("[A sticker]\n"));
        assert!(picture(&changed, 200).width > picture(&old, 200).width);
    }

    #[test]
    fn a_cover_with_a_changed_spine_keeps_it() {
        let old = cover().source().replace(
            &cover_papers::code(),
            "#let sheets = calc.ceil(pages / 2)\n#let spine = 12mm\n",
        );
        let old = old.replace("#let paper = \"\"\n", "");
        let next = Cover {
            paper: "ingramspark creme".to_owned(),
            ..Cover::read(&old).unwrap()
        };

        assert!(!Cover::takes_papers(&old));
        assert_eq!(next.write(&old), old);
    }

    #[test]
    fn a_book_that_the_printer_does_not_make_has_no_spine() {
        let next = Cover {
            paper: "ingramspark creme".to_owned(),
            pages: 1100,
            ..cover()
        };

        assert_eq!(next.spine_millimeters(), None);
        assert!(
            cover_picture(
                Path::new("."),
                Path::new(COVER_FILE),
                &next.source(),
                1100,
                1.0
            )
            .is_none()
        );
    }

    #[test]
    fn a_different_file_is_not_a_cover() {
        assert_eq!(Cover::read("#let title = \"Ink\"\n= Ink"), None);
        assert_eq!(Cover::read(""), None);
    }

    #[test]
    fn a_page_count_can_be_a_plain_number() {
        let text = cover()
            .source()
            .replace("int(sys.inputs.at(\"pages\", default: \"200\"))", "320");

        assert_eq!(Cover::read(&text).unwrap().pages, 320);
    }

    #[test]
    fn the_spine_grows_with_the_pages_of_the_book() {
        let text = cover().source();
        let thin = picture(&text, 100);
        let thick = picture(&text, 500);

        assert_eq!(thin.height, thick.height);
        let more = f64::from(thick.width - thin.width);
        let wanted = 200.0 * 0.11 / MILLIMETERS_PER_INCH * POINTS_PER_INCH;
        assert!((more - wanted).abs() <= 1.0, "{more}");
    }

    #[test]
    fn a_page_without_a_partner_needs_a_full_sheet() {
        let spine = |pages| Cover { pages, ..cover() }.spine_millimeters().unwrap();

        assert!((spine(200) - 11.0).abs() < 1e-9);
        assert!((spine(199) - spine(200)).abs() < 1e-9);
        assert!(spine(201) > spine(200));
        let printer = Cover {
            pages: 444,
            sheet: "0.0045045in".to_owned(),
            extra: "0.06in".to_owned(),
            ..cover()
        };
        let inches = printer.spine_millimeters().unwrap() / MILLIMETERS_PER_INCH;
        assert!((inches - 1.06).abs() < 1e-4, "{inches}");
    }

    #[test]
    fn the_bars_agree_with_known_barcodes() {
        let text = cover().source()
            + "
#assert.eq(_isbn-bars(\"5901234123457\"), \"10100010110100111011001100100110111101001110101010110011011011001000010101110010011101000100101\")
#assert.eq(_price-bars(\"54495\"), \"010110110001010100011010011101010001011010111001\")
";

        let draws = |text: &str| {
            cover_picture(Path::new("."), Path::new(COVER_FILE), text, 200, 0.5).is_some()
        };
        assert!(draws(&text));
        assert!(!draws(&text.replace("59012", "49012")));
    }

    #[test]
    fn a_book_gives_the_first_values_of_its_cover() {
        let world = std::sync::Mutex::new(World::new(Arc::new(Fonts::embedded()), today()));
        let text = "#set document(title: \"Paper\", author: (\"Ann\", \"Bob\"))
#set page(width: 6in, height: 9in)
One.
#pagebreak()
Two.";
        let cover = crate::job::analyze(&world, text).analysis.unwrap().cover();

        assert_eq!(
            (cover.title.as_str(), cover.author.as_str()),
            ("Paper", "Ann, Bob")
        );
        assert_eq!(
            (cover.width.as_str(), cover.height.as_str()),
            ("152.4mm", "228.6mm")
        );
        assert_eq!(cover.pages, 2);
    }

    #[test]
    fn a_cover_with_a_price_code_compiles() {
        let priced = Cover {
            price: "51999".to_owned(),
            ..cover()
        };

        assert_ne!(
            picture(&priced.source(), 200).rgba,
            picture(&cover().source(), 200).rgba
        );
    }

    #[test]
    fn a_cover_needs_a_title_and_correct_measures() {
        assert_eq!(cover().problems(), []);
        let wrong = Cover {
            title: " ".to_owned(),
            blurb: "A bracket ]".to_owned(),
            isbn: "978-0-306-40615-8".to_owned(),
            price: "1999".to_owned(),
            width: "wide".to_owned(),
            height: "0mm".to_owned(),
            bleed: "-".to_owned(),
            sheet: String::new(),
            extra: "thick".to_owned(),
            ..cover()
        };

        assert_eq!(
            wrong.problems(),
            [
                CoverField::Title,
                CoverField::Blurb,
                CoverField::Isbn,
                CoverField::Price,
                CoverField::Width,
                CoverField::Height,
                CoverField::Bleed,
                CoverField::Sheet,
                CoverField::Extra,
            ]
        );
    }

    #[test]
    fn a_measure_keeps_all_its_digits() {
        assert_eq!(millimeters("0.1144mm"), Some(0.1144));
        assert_eq!(millimeters(" 0.004504in "), Some(0.004_504 * 25.4));
        assert_eq!(millimeters("72pt"), Some(25.4));
        assert_eq!(millimeters("2cm"), Some(20.0));
        for wrong in ["", "mm", "-1mm", "1 mm", "1e3mm", "infmm", "3em"] {
            assert_eq!(millimeters(wrong), None, "{wrong}");
        }
    }
}
