// Presswork changed this file. Refer to third-party/typst/README.md.
//! Elements that put their body at a place on a page.
//!
//! A text without pages has no such places. The body stays in the document, in
//! the sequence of the source, with the parts of its position that CSS can give.

use comemo::Track;
use typst_library::diag::SourceResult;
use typst_library::engine::Engine;
use typst_library::foundations::{
    Content, Context, Resolve as _, Smart, StyleChain, dict,
};
use typst_library::layout::{
    AlignElem, Axis, BlockElem, ColumnsElem, Em, GridCell, GridElem, HAlignment, HElem,
    LayoutElem, Length, MoveElem, PadElem, PageElem, Paper, PlaceElem, Rel, RotateElem,
    ScaleElem, SkewElem, Spacing, StackChild, StackElem,
};
use typst_library::pdf::ArtifactElem;
use typst_library::text::SpaceElem;
use typst_library::visualize::{CircleElem, EllipseElem, RectElem, SquareElem};

use crate::property::Display;
use crate::{HtmlElement, HtmlNode, css, tag};

/// The property for the horizontal position of text.
pub const TEXT_ALIGN: &str = "text-align";

/// The body of an element that places it on a page.
pub struct Placed {
    pub body: Content,
    pub css: css::Properties,
}

impl Placed {
    fn new(body: &Content) -> Self {
        Self { body: body.clone(), css: css::Properties::new() }
    }

    /// Gives the body of an element, or `None` if the element has no text or if
    /// it is not an element of a page. The parts of the body are blocks if the
    /// element is not in a line of text.
    pub fn of(
        engine: &mut Engine,
        elem: &Content,
        styles: StyleChain,
        block: bool,
    ) -> SourceResult<Option<Self>> {
        Ok(Some(if let Some(elem) = elem.to_packed::<AlignElem>() {
            let alignment = elem.alignment.get(styles);
            Self {
                // The body can align a part of itself in a different way.
                body: elem.body.clone().aligned(alignment),
                css: text_align(alignment.x()),
            }
        } else if let Some(elem) = elem.to_packed::<PlaceElem>() {
            let alignment = elem.alignment.get(styles).custom();
            Self {
                css: text_align(alignment.and_then(|alignment| alignment.x())),
                ..Self::new(&elem.body)
            }
        } else if let Some(elem) = elem.to_packed::<PadElem>() {
            let mut css = css::Properties::build(());
            for (property, amount) in [
                ("margin-top", elem.top.get(styles)),
                ("margin-right", elem.right.get(styles)),
                ("margin-bottom", elem.bottom.get(styles)),
                ("margin-left", elem.left.get(styles)),
            ] {
                if !amount.is_zero() {
                    css.push(property, amount);
                }
            }
            Self { css: css.finish(), ..Self::new(&elem.body) }
        } else if let Some(elem) = elem.to_packed::<GridElem>() {
            let grid = elem.grid.as_ref().unwrap();
            let cells = grid.entries.iter().filter_map(|entry| entry.as_cell());
            Self {
                body: join(cells.map(|cell| cell.body.clone()), block),
                css: css::Properties::new()
                    .with("column-gap", "1em")
                    .with("display", "grid")
                    .with(
                        "grid-template-columns",
                        format!("repeat({}, auto)", grid.non_gutter_column_count()),
                    ),
            }
        } else if let Some(elem) = elem.to_packed::<GridCell>() {
            let mut css = text_align(
                elem.align.get(styles).custom().and_then(|alignment| alignment.x()),
            );
            let columns = elem.colspan.get(styles).get();
            if columns > 1 {
                css.push("grid-column", format!("span {columns}"));
            }
            let rows = elem.rowspan.get(styles).get();
            if rows > 1 {
                css.push("grid-row", format!("span {rows}"));
            }
            Self { css, ..Self::new(&elem.body) }
        } else if let Some(elem) = elem.to_packed::<StackElem>() {
            let blocks = elem.children.iter().filter_map(|child| match child {
                StackChild::Block(body) => Some(body.clone()),
                StackChild::Spacing(_) => None,
            });
            let mut css = css::Properties::new();
            if elem.dir.get(styles).axis() == Axis::X {
                css.push("column-gap", "1em");
                css.push("display", "flex");
                css.push("flex-wrap", "wrap");
            }
            Self { body: join(blocks, block), css }
        } else if let Some(elem) = elem.to_packed::<LayoutElem>() {
            let size = |size: Smart<Length>, usual| {
                size.custom().map_or(usual, |size| size.resolve(styles))
            };
            let width = size(styles.get(PageElem::width), Paper::A4.width());
            let height = size(styles.get(PageElem::height), Paper::A4.height());
            let context = Context::new(elem.location(), Some(styles));
            let size = dict! { "width" => width, "height" => height };
            Self::new(&elem.func.call(engine, context.track(), [size])?.display())
        } else if let Some(elem) = elem.to_packed::<ColumnsElem>() {
            Self::new(&elem.body)
        } else if let Some(elem) = elem.to_packed::<MoveElem>() {
            Self::new(&elem.body)
        } else if let Some(elem) = elem.to_packed::<RotateElem>() {
            Self::new(&elem.body)
        } else if let Some(elem) = elem.to_packed::<ScaleElem>() {
            Self::new(&elem.body)
        } else if let Some(elem) = elem.to_packed::<SkewElem>() {
            Self::new(&elem.body)
        } else if let Some(elem) = elem.to_packed::<ArtifactElem>() {
            Self::new(&elem.body)
        } else if let Some(body) = shape_body(elem, styles) {
            Self::new(body)
        } else {
            return Ok(None);
        }))
    }
}

/// Puts the parts of an element together, as blocks or as words in a line.
fn join(parts: impl Iterator<Item = Content>, block: bool) -> Content {
    let mut joined = Vec::new();
    for part in parts {
        if block {
            joined.push(BlockElem::packed(part));
        } else {
            // A cell of a grid is always a block, so a line has only its body.
            let cell = part.to_packed::<GridCell>();
            joined.push(cell.map_or_else(|| part.clone(), |cell| cell.body.clone()));
            joined.push(SpaceElem::shared().clone());
        }
    }
    Content::sequence(joined)
}

/// The text in a shape.
fn shape_body<'a>(elem: &'a Content, styles: StyleChain<'a>) -> Option<&'a Content> {
    if let Some(elem) = elem.to_packed::<RectElem>() {
        elem.body.get_ref(styles).as_ref()
    } else if let Some(elem) = elem.to_packed::<SquareElem>() {
        elem.body.get_ref(styles).as_ref()
    } else if let Some(elem) = elem.to_packed::<EllipseElem>() {
        elem.body.get_ref(styles).as_ref()
    } else if let Some(elem) = elem.to_packed::<CircleElem>() {
        elem.body.get_ref(styles).as_ref()
    } else {
        None
    }
}

/// The CSS for a horizontal alignment.
pub fn text_align(alignment: Option<HAlignment>) -> css::Properties {
    let value = match alignment {
        None => return css::Properties::new(),
        Some(HAlignment::Start) => "start",
        Some(HAlignment::Left) => "left",
        Some(HAlignment::Center) => "center",
        Some(HAlignment::Right) => "right",
        Some(HAlignment::End) => "end",
    };
    css::Properties::new().with(TEXT_ALIGN, value)
}

/// Whether a horizontal space is so wide that it divides two words. A smaller
/// space only moves two letters.
pub fn divides_words(space: &HElem, styles: StyleChain) -> bool {
    match space.amount {
        Spacing::Fr(_) => true,
        Spacing::Rel(Rel { rel, abs }) => {
            rel.get() > 0.0 || abs.resolve(styles) >= Em::new(0.1).resolve(styles)
        }
    }
}

/// Removes the alignment of elements that take the same one from their parent.
pub fn remove_repeated(children: &mut [HtmlNode], css: &css::Properties) {
    let Some(align) = css.iter().find(|property| property.name == TEXT_ALIGN) else {
        return;
    };
    for child in children {
        if let HtmlNode::Element(element) = child
            && element.css.contains(align)
        {
            element.css.remove(TEXT_ALIGN);
        }
    }
}

/// Gives the position to the elements in a block that do not take it from the
/// block, and removes a second statement of the same position.
pub fn align_children(children: &mut [HtmlNode], css: &css::Properties) {
    remove_repeated(children, css);
    let Some(align) = css.iter().find(|property| property.name == TEXT_ALIGN) else {
        return;
    };
    for child in children {
        let (css, is_text) = match child {
            HtmlNode::Element(element) => {
                let display = Display::default_for(element.tag);
                let is_text = element.tag != tag::img && display != Some(Display::Table);
                (&mut element.css, is_text)
            }
            HtmlNode::Frame(frame) => (&mut frame.css, false),
            _ => continue,
        };
        if is_text {
            continue;
        }
        if matches!(&*align.value, "center" | "right" | "end") {
            css.push("margin-left", "auto");
        }
        if align.value == "center" {
            css.push("margin-right", "auto");
        }
    }
}

/// Puts the position on an element if the element is a block and if it does not
/// have a different position.
pub fn takes(element: &HtmlElement, css: &css::Properties) -> bool {
    Display::default_for(element.tag) == Some(Display::Block)
        && css.iter().all(|property| {
            let mut others = element.css.iter();
            others.all(|other| other.name != property.name || other == property)
        })
}
