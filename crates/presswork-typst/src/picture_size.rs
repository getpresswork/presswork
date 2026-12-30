//! The size of a picture on a page, and the values in the source that give it.

use std::ops::Range;

use typst::World as _;
use typst::foundations::NativeElement as _;
use typst::introspection::Introspector as _;
use typst::layout::{Abs, Frame, FrameItem, Point, Rect, Transform};
use typst::syntax::ast;
use typst::syntax::{LinkedNode, Span, SyntaxKind};
use typst::visualize::ImageElem;

use crate::area::Area;
use crate::ide::Analysis;
use crate::margins::text_area;
use crate::outline::SourceRange;

const FULL: f64 = 100.0;
/// Two lengths on a page are the same if they are this near.
const NEAR: f64 = 0.5;
/// The calls that put a picture in the middle of its line.
const CENTERS: [&str; 2] = ["figure", "align"];

/// A picture whose size a person can change on the page.
#[derive(Debug, Clone, PartialEq)]
pub struct Picture {
    pub area: Area,
    /// The picture stays in the middle when its size changes.
    pub is_centered: bool,
    source: SourceRange,
    /// The call that makes the picture.
    call: String,
    sizes: Vec<Written>,
}

/// New values for the source. The text between them stays as it is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Resized {
    pub source: SourceRange,
    /// The text of the range before the change.
    pub before: String,
    pub edits: Vec<(Range<usize>, String)>,
}

/// A width or a height in the source.
#[derive(Debug, Clone, PartialEq)]
struct Written {
    range: Range<usize>,
    /// The text before the value, if the call has no size yet.
    lead: &'static str,
    amount: f64,
    unit: Unit,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Unit {
    Percent,
    Point,
    Millimeter,
    Centimeter,
    Inch,
    Em,
}

impl Unit {
    fn of(unit: ast::Unit) -> Option<Self> {
        Some(match unit {
            ast::Unit::Percent => Self::Percent,
            ast::Unit::Pt => Self::Point,
            ast::Unit::Mm => Self::Millimeter,
            ast::Unit::Cm => Self::Centimeter,
            ast::Unit::In => Self::Inch,
            ast::Unit::Em => Self::Em,
            _ => return None,
        })
    }

    fn name(self) -> &'static str {
        match self {
            Self::Percent => "%",
            Self::Point => "pt",
            Self::Millimeter => "mm",
            Self::Centimeter => "cm",
            Self::Inch => "in",
            Self::Em => "em",
        }
    }

    /// The parts of one unit that a person can see and that make a short number.
    fn parts(self) -> f64 {
        match self {
            Self::Percent | Self::Point | Self::Millimeter => 1.0,
            Self::Centimeter | Self::Em => 10.0,
            Self::Inch => 20.0,
        }
    }
}

impl Written {
    /// The amount for a picture that is this many times as large.
    fn scaled(&self, ratio: f64) -> f64 {
        let parts = self.unit.parts();
        let amount = (self.amount * ratio * parts).round().max(1.0) / parts;
        if self.unit == Unit::Percent {
            amount.min(self.amount.max(FULL))
        } else {
            amount
        }
    }

    fn text(&self, ratio: f64) -> String {
        format!("{}{}", self.scaled(ratio), self.unit.name())
    }
}

impl Picture {
    /// The width on the page that the source can give and that is the nearest to this one.
    #[must_use]
    pub fn nearest(&self, width: f64) -> f64 {
        let ratio = width / self.area.width;
        self.sizes.first().map_or(self.area.width, |size| {
            self.area.width * size.scaled(ratio) / size.amount
        })
    }

    /// The value in the source for this width on the page, for example `62%`.
    #[must_use]
    pub fn value(&self, width: f64) -> String {
        let ratio = width / self.area.width;
        self.sizes.first().map_or_default(|size| size.text(ratio))
    }

    /// The change of the source for this width on the page.
    #[must_use]
    pub fn resized(&self, width: f64) -> Resized {
        let ratio = width / self.area.width;
        Resized {
            source: self.source.clone(),
            before: self.call.clone(),
            edits: self
                .sizes
                .iter()
                .map(|size| {
                    (
                        size.range.clone(),
                        format!("{}{}", size.lead, size.text(ratio)),
                    )
                })
                .collect(),
        }
    }
}

impl Analysis {
    /// The pictures of a page whose size is in a file of the project. A picture is not in the
    /// list if its size comes from a variable, or if one call makes more than one picture.
    #[must_use]
    pub fn pictures(&self, page: usize) -> Vec<Picture> {
        let Some(document) = self.document() else {
            return Vec::new();
        };
        let Some(page) = document.pages().get(page) else {
            return Vec::new();
        };
        let mut found = Vec::new();
        find(&page.frame, Transform::identity(), None, &mut found);
        if found.is_empty() {
            return Vec::new();
        }
        let all = document.introspector().query(&ImageElem::ELEM.select());
        let is_alone = |shown: &Shown| {
            all.iter()
                .filter(|image| image.span() == shown.span)
                .count()
                == 1
        };
        found
            .iter()
            .filter(|shown| is_alone(shown))
            .filter_map(|shown| self.picture(text_area(page), shown))
            .collect()
    }

    fn picture(&self, text: Area, shown: &Shown) -> Option<Picture> {
        let source = self.source_range(shown.span)?;
        let file = self.world().source(shown.span.id()?).ok()?;
        let root = LinkedNode::new(file.root());
        let call = root.find(shown.span)?;
        call.cast::<ast::FuncCall<'_>>()?;
        let sizes = sizes(&call, shown, text)?;
        Some(Picture {
            area: shown.area,
            is_centered: is_centered(&call, shown.area, text),
            source,
            call: file.text().get(call.range())?.to_owned(),
            sizes,
        })
    }
}

/// An image in the frame of a page.
struct Shown {
    span: Span,
    /// The part of the image that is not cut off.
    area: Area,
    /// The size on the page for each point of the size in the source.
    scale: f64,
}

fn find(frame: &Frame, transform: Transform, visible: Option<Area>, found: &mut Vec<Shown>) {
    for (position, item) in frame.items() {
        let transform = transform.pre_concat(Transform::translate(position.x, position.y));
        match item {
            FrameItem::Group(group) => {
                let transform = transform.pre_concat(group.transform);
                let visible = match &group.clip {
                    Some(clip) => {
                        let clip = Area::of(clip.bbox(None), transform);
                        Some(visible.map_or(clip, |visible| visible.common(clip)))
                    }
                    None => visible,
                };
                find(&group.frame, transform, visible, found);
            }
            FrameItem::Image(_, size, span) if is_upright(transform) => {
                let area = Area::of(Rect::from_pos_size(Point::zero(), *size), transform);
                let area = visible.map_or(area, |visible| visible.common(area));
                if area.width > NEAR && area.height > NEAR {
                    found.push(Shown {
                        span: *span,
                        area,
                        scale: transform.sx.get(),
                    });
                }
            }
            _ => {}
        }
    }
}

/// A corner of a turned picture does not follow the pointer.
fn is_upright(transform: Transform) -> bool {
    let is_turned = !transform.kx.is_zero() || !transform.ky.is_zero();
    !is_turned && transform.sx.get() > 0.0 && transform.sy.get() > 0.0
}

fn is_near(one: f64, two: f64) -> bool {
    (one - two).abs() < NEAR
}

fn is_centered(call: &LinkedNode<'_>, area: Area, text: Area) -> bool {
    is_near(area.x + area.width / 2.0, text.x + text.width / 2.0)
        && (area.width < text.width - NEAR || is_in_center(call))
}

fn is_in_center(call: &LinkedNode<'_>) -> bool {
    let mut parent = call.parent();
    while let Some(node) = parent {
        if let Some(call) = node.cast::<ast::FuncCall<'_>>()
            && let ast::Expr::Ident(name) = call.callee()
            && CENTERS.contains(&name.as_str())
        {
            return true;
        }
        parent = node.parent();
    }
    false
}

/// The width and the height in the call. A call without them gets a width.
fn sizes(call: &LinkedNode<'_>, shown: &Shown, text: Area) -> Option<Vec<Written>> {
    let arguments = call
        .children()
        .find(|child| child.kind() == SyntaxKind::Args)?;
    let mut sizes = Vec::new();
    let mut automatic = None;
    for argument in arguments.children() {
        let named = match argument.cast::<ast::Arg<'_>>() {
            Some(ast::Arg::Named(named)) => named,
            Some(ast::Arg::Spread(_)) => return None,
            _ => continue,
        };
        let name = named.name();
        if !["width", "height"].contains(&name.as_str()) {
            continue;
        }
        let range = argument.children().next_back()?.range();
        match named.expr() {
            ast::Expr::Numeric(number) => {
                let (amount, unit) = number.get();
                sizes.push(Written {
                    range,
                    lead: "",
                    amount: Some(amount).filter(|amount| *amount > 0.0)?,
                    unit: Unit::of(unit)?,
                });
            }
            ast::Expr::Auto(_) => {
                if name.as_str() == "width" {
                    automatic = Some(range);
                }
            }
            _ => return None,
        }
    }
    if sizes.is_empty() {
        let (range, lead) = match automatic {
            Some(range) => (range, ""),
            None => new_argument(&arguments)?,
        };
        let is_full = is_near(shown.area.width, text.width) && is_near(shown.scale, 1.0);
        let (amount, unit) = if is_full {
            (FULL, Unit::Percent)
        } else {
            (
                Abs::pt(shown.area.width / shown.scale).to_cm(),
                Unit::Centimeter,
            )
        };
        sizes.push(Written {
            range,
            lead,
            amount,
            unit,
        });
    }
    Some(sizes)
}

/// The place for one more argument, and the text before it.
fn new_argument(arguments: &LinkedNode<'_>) -> Option<(Range<usize>, &'static str)> {
    let mut last = None;
    for child in arguments.children() {
        match child.kind() {
            SyntaxKind::RightParen => {
                let (end, has_comma) = last?;
                let lead = if has_comma { " width: " } else { ", width: " };
                return Some((end..end, lead));
            }
            kind if kind.is_trivia() => {}
            kind => last = Some((child.range().end, kind == SyntaxKind::Comma)),
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use std::path::Path;
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::fonts::Fonts;
    use crate::job::analyze;
    use crate::world::World;

    /// A page with a text area of 200 points.
    const PAGE: &str = "#set page(width: 240pt, height: 400pt, margin: 20pt)\n";
    /// A picture of 40 by 20 points.
    const PLATE: &str = "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"40pt\" \
                         height=\"20pt\"><rect width=\"40\" height=\"20\"/></svg>";

    struct Book {
        folder: tempfile::TempDir,
        text: String,
    }

    impl Book {
        fn new(text: &str) -> Self {
            let folder = tempfile::tempdir().unwrap();
            std::fs::write(folder.path().join("plate.svg"), PLATE).unwrap();
            Self {
                folder,
                text: format!("{PAGE}{text}"),
            }
        }

        fn analysis(&self) -> Analysis {
            let world = World::open(
                Arc::new(Fonts::embedded()),
                None,
                self.folder.path().to_path_buf(),
                Path::new("main.typ"),
            );
            let output = analyze(&Mutex::new(world), &self.text);
            assert!(output.has_pages(), "{:?}", output.diagnostics);
            output.analysis.unwrap()
        }

        fn picture(&self) -> Picture {
            let mut pictures = self.analysis().pictures(0);
            assert_eq!(pictures.len(), 1);
            pictures.remove(0)
        }

        /// The source after a person pulled the picture to this width.
        fn pulled(&self, width: f64) -> String {
            let resized = self.picture().resized(width);
            let SourceRange::Main(range) = resized.source else {
                panic!("the picture is in the main file");
            };
            assert_eq!(&self.text[range], resized.before);
            let mut text = self.text.clone();
            for (range, value) in resized.edits.into_iter().rev() {
                text.replace_range(range, &value);
            }
            text[PAGE.len()..].to_owned()
        }
    }

    #[test]
    fn a_new_width_keeps_the_unit_of_the_source() {
        for (written, width, expected) in [
            ("50%", 124.0, "62%"),
            ("100pt", 123.6, "124pt"),
            ("5cm", 100.0, "3.5cm"),
            ("50mm", 100.0, "35mm"),
            ("2in", 100.0, "1.4in"),
            ("10em", 55.0, "5em"),
        ] {
            let book = Book::new(&format!("#image(\"plate.svg\", width: {written})"));
            assert_eq!(
                book.pulled(width),
                format!("#image(\"plate.svg\", width: {expected})"),
                "{written}"
            );
        }
    }

    #[test]
    fn a_picture_without_a_size_gets_a_width() {
        for (call, expected) in [
            ("image(\"plate.svg\")", "image(\"plate.svg\", width: 2.8cm)"),
            (
                "image(\"plate.svg\", )",
                "image(\"plate.svg\", width: 2.8cm )",
            ),
            (
                "image(\n  \"plate.svg\",\n)",
                "image(\n  \"plate.svg\", width: 2.8cm\n)",
            ),
            (
                "image(\"plate.svg\", width: auto)",
                "image(\"plate.svg\", width: 2.8cm)",
            ),
        ] {
            assert_eq!(
                Book::new(&format!("#{call}")).pulled(80.0),
                format!("#{expected}")
            );
        }
    }

    #[test]
    fn a_picture_that_fills_the_text_area_gets_a_part_of_it() {
        let book = Book::new("#set image(width: 100%)\n#image(\"plate.svg\")");

        assert_eq!(
            book.pulled(150.0),
            "#set image(width: 100%)\n#image(\"plate.svg\", width: 75%)"
        );
    }

    #[test]
    fn a_height_and_a_width_change_together() {
        let high = Book::new("#image(\"plate.svg\", height: 40pt)");
        assert_eq!(high.pulled(40.0), "#image(\"plate.svg\", height: 20pt)");

        let cut = Book::new("#image(\"plate.svg\", width: 40pt, height: 40pt, fit: \"cover\")");
        let picture = cut.picture();
        assert!(is_near(picture.area.width, 40.0), "{:?}", picture.area);
        assert_eq!(
            cut.pulled(80.0),
            "#image(\"plate.svg\", width: 80pt, height: 80pt, fit: \"cover\")"
        );
    }

    #[test]
    fn a_part_of_the_text_area_is_not_more_than_all_of_it() {
        let book = Book::new("#image(\"plate.svg\", width: 50%)");
        let picture = book.picture();

        assert_eq!(picture.value(900.0), "100%");
        assert!(is_near(picture.nearest(900.0), 200.0));
        assert!(is_near(picture.nearest(124.4), 124.0));
        assert_eq!(picture.value(0.0), "1%");
    }

    #[test]
    fn a_figure_stays_in_the_middle_and_a_plain_picture_does_not() {
        let image = "image(\"plate.svg\", width: 100%)";
        for (text, is_centered) in [
            (format!("#figure({image})"), true),
            (format!("#align(center, {image})"), true),
            (format!("#{image}"), false),
            (
                "#align(center, image(\"plate.svg\", width: 50%))".to_owned(),
                true,
            ),
            ("#image(\"plate.svg\", width: 50%)".to_owned(), false),
        ] {
            assert_eq!(
                Book::new(&text).picture().is_centered,
                is_centered,
                "{text}"
            );
        }
    }

    #[test]
    fn a_size_that_is_not_in_the_call_stays_as_it_is() {
        for text in [
            "#let size = 50%\n#image(\"plate.svg\", width: size)",
            "#let all = (width: 50%)\n#image(\"plate.svg\", ..all)",
            "#let plate = image(\"plate.svg\", width: 50%)\n#plate #plate",
            "#rotate(20deg, image(\"plate.svg\", width: 50%))",
        ] {
            assert_eq!(Book::new(text).analysis().pictures(0), [], "{text}");
        }
    }

    #[test]
    fn a_picture_in_a_scaled_box_follows_the_pointer() {
        let book = Book::new("#scale(50%, reflow: true, image(\"plate.svg\", width: 100pt))");

        assert!(is_near(book.picture().area.width, 50.0));
        assert_eq!(
            book.pulled(75.0),
            "#scale(50%, reflow: true, image(\"plate.svg\", width: 150pt))"
        );
    }

    #[test]
    fn a_picture_of_a_chapter_names_its_file() {
        let book = Book::new("#include \"one.typ\"");
        std::fs::write(
            book.folder.path().join("one.typ"),
            "#image(\"plate.svg\", width: 50%)",
        )
        .unwrap();

        let resized = book.picture().resized(50.0);

        let SourceRange::File(file, _) = resized.source else {
            panic!("the picture is in the chapter");
        };
        assert_eq!(file, Path::new("one.typ"));
        assert_eq!(resized.edits[0].1, "25%");
    }
}
