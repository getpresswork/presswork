"""The elements of Typst as Python classes.

A test of Presswork makes this file from the reference of Typst. The descriptions are from
the documentation of Typst, which has the Apache License 2.0.
"""

from collections.abc import Mapping, Sequence
from datetime import date
from pathlib import PurePath
from typing import ClassVar, Literal

from presswork.values import (
    DEFAULT,
    Alignment,
    Angle,
    Auto,
    Body,
    Code,
    Color,
    Content,
    Direction,
    Element,
    Fraction,
    Function,
    Item,
    Label,
    Length,
    Ratio,
    Relative,
    Rule,
    Selector,
    Value,
    aqua,
    as_body,
    as_items,
    as_label,
    as_pairs,
    auto,
    black,
    blue,
    bottom,
    btt,
    call,
    center,
    cm,
    cmyk,
    code,
    deg,
    eastern,
    em,
    end,
    fr,
    fuchsia,
    function,
    gray,
    green,
    horizon,
    inch,
    label,
    left,
    lime,
    ltr,
    luma,
    markup,
    maroon,
    math,
    mm,
    navy,
    olive,
    orange,
    percent,
    pt,
    purple,
    red,
    rgb,
    right,
    rtl,
    set_rule,
    silver,
    start,
    teal,
    template,
    top,
    ttb,
    white,
    yellow,
)

__all__ = [
    "DEFAULT",
    "Alignment",
    "Angle",
    "Auto",
    "BibliographyStyle",
    "Body",
    "Code",
    "Color",
    "Content",
    "Direction",
    "Element",
    "Fraction",
    "Function",
    "Item",
    "Label",
    "Length",
    "PagePaper",
    "Ratio",
    "Relative",
    "Rule",
    "Selector",
    "Value",
    "align",
    "aqua",
    "auto",
    "bibliography",
    "black",
    "block",
    "blue",
    "bottom",
    "box",
    "btt",
    "center",
    "circle",
    "cite",
    "cm",
    "cmyk",
    "code",
    "colbreak",
    "columns",
    "curve",
    "deg",
    "divider",
    "document",
    "eastern",
    "ellipse",
    "em",
    "emph",
    "end",
    "enum",
    "equation",
    "figure",
    "footnote",
    "fr",
    "fuchsia",
    "function",
    "gray",
    "green",
    "grid",
    "h",
    "heading",
    "hide",
    "highlight",
    "horizon",
    "image",
    "inch",
    "label",
    "left",
    "lime",
    "line",
    "linebreak",
    "link",
    "list",
    "lorem",
    "lower",
    "ltr",
    "luma",
    "markup",
    "maroon",
    "math",
    "metadata",
    "mm",
    "move",
    "navy",
    "olive",
    "orange",
    "outline",
    "overline",
    "pad",
    "page",
    "pagebreak",
    "par",
    "parbreak",
    "percent",
    "place",
    "polygon",
    "pt",
    "purple",
    "quote",
    "raw",
    "rect",
    "red",
    "ref",
    "repeat",
    "rgb",
    "right",
    "rotate",
    "rtl",
    "scale",
    "silver",
    "skew",
    "smallcaps",
    "smartquote",
    "square",
    "stack",
    "start",
    "strike",
    "strong",
    "sub",
    "super",
    "table",
    "teal",
    "template",
    "terms",
    "text",
    "title",
    "top",
    "ttb",
    "underline",
    "upper",
    "v",
    "white",
    "yellow",
]

type BibliographyStyle = Literal[
    "alphanumeric",
    "american-anthropological-association",
    "american-chemical-society",
    "american-geophysical-union",
    "american-institute-of-aeronautics-and-astronautics",
    "american-institute-of-physics",
    "american-medical-association",
    "american-meteorological-society",
    "american-physics-society",
    "american-physiological-society",
    "american-political-science-association",
    "american-psychological-association",
    "apa",
    "american-society-for-microbiology",
    "american-society-of-civil-engineers",
    "american-society-of-mechanical-engineers",
    "american-sociological-association",
    "angewandte-chemie",
    "annual-reviews",
    "annual-reviews-author-date",
    "associacao-brasileira-de-normas-tecnicas",
    "association-for-computing-machinery",
    "biomed-central",
    "bristol-university-press",
    "british-medical-journal",
    "bmj",
    "cell",
    "chicago-author-date",
    "chicago-notes",
    "chicago-fullnotes",
    "chicago-shortened-notes",
    "copernicus",
    "cse-citation-sequence-brackets-8th-edition",
    "council-of-science-editors",
    "cse-name-year",
    "council-of-science-editors-author-date",
    "current-opinion",
    "deutsche-gesellschaft-für-psychologie",
    "deutsche-sprache",
    "elsevier-harvard",
    "elsevier-vancouver",
    "elsevier-with-titles",
    "frontiers",
    "future-medicine",
    "future-science",
    "gb-7714-2005-numeric",
    "gb-7714-2015-author-date",
    "gb-7714-2015-note",
    "gb-7714-2015-numeric",
    "gost-r-705-2008-numeric",
    "harvard-cite-them-right",
    "institute-of-electrical-and-electronics-engineers",
    "ieee",
    "institute-of-physics-numeric",
    "iso-690-author-date",
    "iso-690-numeric",
    "karger",
    "mary-ann-liebert-vancouver",
    "modern-humanities-research-association-notes",
    "modern-humanities-research-association",
    "modern-language-association",
    "mla",
    "modern-language-association-8",
    "mla-8",
    "multidisciplinary-digital-publishing-institute",
    "nature",
    "nlm-citation-sequence",
    "vancouver",
    "nlm-citation-sequence-superscript",
    "vancouver-superscript",
    "pensoft",
    "public-library-of-science",
    "plos",
    "royal-society-of-chemistry",
    "sage-vancouver",
    "sist02",
    "spie",
    "springer-basic",
    "springer-basic-author-date",
    "springer-fachzeitschriften-medizin-psychologie",
    "springer-humanities-author-date",
    "springer-lecture-notes-in-computer-science",
    "springer-mathphys",
    "springer-socpsych-author-date",
    "springer-vancouver",
    "taylor-and-francis-chicago-author-date",
    "taylor-and-francis-national-library-of-medicine",
    "the-institution-of-engineering-and-technology",
    "the-lancet",
    "thieme",
    "trends",
    "turabian-author-date",
    "turabian-fullnote-8",
]

type PagePaper = Literal[
    "a0",
    "a1",
    "a2",
    "a3",
    "a4",
    "a5",
    "a6",
    "a7",
    "a8",
    "a9",
    "a10",
    "a11",
    "iso-b1",
    "iso-b2",
    "iso-b3",
    "iso-b4",
    "iso-b5",
    "iso-b6",
    "iso-b7",
    "iso-b8",
    "iso-c3",
    "iso-c4",
    "iso-c5",
    "iso-c6",
    "iso-c7",
    "iso-c8",
    "din-d3",
    "din-d4",
    "din-d5",
    "din-d6",
    "din-d7",
    "din-d8",
    "sis-g5",
    "sis-e5",
    "ansi-a",
    "ansi-b",
    "ansi-c",
    "ansi-d",
    "ansi-e",
    "arch-a",
    "arch-b",
    "arch-c",
    "arch-d",
    "arch-e1",
    "arch-e",
    "jis-b0",
    "jis-b1",
    "jis-b2",
    "jis-b3",
    "jis-b4",
    "jis-b5",
    "jis-b6",
    "jis-b7",
    "jis-b8",
    "jis-b9",
    "jis-b10",
    "jis-b11",
    "sac-d0",
    "sac-d1",
    "sac-d2",
    "sac-d3",
    "sac-d4",
    "sac-d5",
    "sac-d6",
    "iso-id-1",
    "iso-id-2",
    "iso-id-3",
    "asia-f4",
    "jp-shiroku-ban-4",
    "jp-shiroku-ban-5",
    "jp-shiroku-ban-6",
    "jp-kiku-4",
    "jp-kiku-5",
    "jp-business-card",
    "cn-business-card",
    "eu-business-card",
    "fr-tellière",
    "fr-couronne-écriture",
    "fr-couronne-édition",
    "fr-raisin",
    "fr-carré",
    "fr-jésus",
    "uk-brief",
    "uk-draft",
    "uk-foolscap",
    "uk-quarto",
    "uk-crown",
    "uk-book-a",
    "uk-book-b",
    "us-letter",
    "us-legal",
    "us-tabloid",
    "us-executive",
    "us-foolscap-folio",
    "us-statement",
    "us-ledger",
    "us-oficio",
    "us-gov-letter",
    "us-gov-legal",
    "us-business-card",
    "us-digest",
    "us-trade",
    "newspaper-compact",
    "newspaper-berliner",
    "newspaper-broadsheet",
    "presentation-16-9",
    "presentation-4-3",
]


class align(Element):
    """Aligns content horizontally and vertically."""

    typst_name: ClassVar[str] = "align"

    def __init__(self, alignment: Alignment | Code, body: Body) -> None:
        """Make the element.

        Args:
            alignment: The alignment along both axes.
            body: The content to align.
        """
        Element.__init__(self, call("align", [alignment, as_body(body)], {}))

    @classmethod
    def set(cls, alignment: Alignment | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("align", [alignment], {})


class bibliography(Element):
    """A bibliography / reference listing."""

    typst_name: ClassVar[str] = "bibliography"

    def __init__(
        self,
        sources: PurePath | str | bytes | Sequence[Value] | Code,
        *,
        title: Body | Auto | None = DEFAULT,
        full: bool | Code = DEFAULT,
        style: BibliographyStyle | PurePath | str | bytes | Code = DEFAULT,
        target: Label | Auto | type[Element] | Code = DEFAULT,
        group: str | Auto | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            sources: One or multiple paths to or raw bytes for Hayagriva `.yaml` and/or BibLaTeX
                `.bib` files.
            title: The title of the bibliography. The default is `auto`.
            full: Whether to include all works from the given bibliography files, even those that
                weren't cited in the document. The default is `false`.
            style: The bibliography style. The default is `"ieee"`.
            target: Defines which citations to include in the bibliography. The default is `auto`.
            group: Conceptually groups this bibliography with other bibliographies for numbering
                purposes. Bibliographies in the same group will assign consecutive citation numbers.
                The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "bibliography",
                [sources],
                {
                    "title": as_body(title),
                    "full": full,
                    "style": style,
                    "target": target,
                    "group": group,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        title: Body | Auto | None = DEFAULT,
        full: bool | Code = DEFAULT,
        style: BibliographyStyle | PurePath | str | bytes | Code = DEFAULT,
        target: Label | Auto | type[Element] | Code = DEFAULT,
        group: str | Auto | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "bibliography",
            [],
            {
                "title": as_body(title),
                "full": full,
                "style": style,
                "target": target,
                "group": group,
            },
        )


class block(Element):
    """A block-level container."""

    typst_name: ClassVar[str] = "block"

    def __init__(
        self,
        body: Body | None = DEFAULT,
        *,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        breakable: bool | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        spacing: Length | Ratio | Relative | Fraction | Auto | Code = DEFAULT,
        above: Length | Ratio | Relative | Fraction | Auto | Code = DEFAULT,
        below: Length | Ratio | Relative | Fraction | Auto | Code = DEFAULT,
        clip: bool | Code = DEFAULT,
        sticky: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The contents of the block. The default is `none`.
            width: The block's width. The default is `auto`.
            height: The block's height. When the height is larger than the remaining space on a page
                and `breakable` is `true`, the block will continue on the next page with the
                remaining height. The default is `auto`.
            breakable: Whether the block can be broken and continue on the next page. The default is
                `true`.
            fill: The block's background color. See the rectangle's documentation for more details.
                The default is `none`.
            stroke: The block's border color. See the rectangle's documentation for more details.
                The default is `(:)`.
            radius: How much to round the block's corners. See the rectangle's documentation for
                more details. The default is `(:)`.
            inset: How much to pad the block's content. See the box's documentation for more
                details. The default is `(:)`.
            outset: How much to expand the block's size without affecting the layout. See the box's
                documentation for more details. The default is `(:)`.
            spacing: The spacing around the block. When `auto`, inherits the paragraph `spacing`.
                The default is `1.2em`.
            above: The spacing between this block and its predecessor. The default is `auto`.
            below: The spacing between this block and its successor. The default is `auto`.
            clip: Whether to clip the content inside the block. The default is `false`.
            sticky: Whether this block must stick to the following one, with no break in between.
                The default is `false`.
        """
        Element.__init__(
            self,
            call(
                "block",
                [as_body(body)],
                {
                    "width": width,
                    "height": height,
                    "breakable": breakable,
                    "fill": fill,
                    "stroke": stroke,
                    "radius": radius,
                    "inset": inset,
                    "outset": outset,
                    "spacing": spacing,
                    "above": above,
                    "below": below,
                    "clip": clip,
                    "sticky": sticky,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        breakable: bool | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        spacing: Length | Ratio | Relative | Fraction | Auto | Code = DEFAULT,
        above: Length | Ratio | Relative | Fraction | Auto | Code = DEFAULT,
        below: Length | Ratio | Relative | Fraction | Auto | Code = DEFAULT,
        clip: bool | Code = DEFAULT,
        sticky: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "block",
            [],
            {
                "width": width,
                "height": height,
                "breakable": breakable,
                "fill": fill,
                "stroke": stroke,
                "radius": radius,
                "inset": inset,
                "outset": outset,
                "spacing": spacing,
                "above": above,
                "below": below,
                "clip": clip,
                "sticky": sticky,
            },
        )


class box(Element):
    """An inline-level container that sizes content."""

    typst_name: ClassVar[str] = "box"

    def __init__(
        self,
        body: Body | None = DEFAULT,
        *,
        width: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        height: Length | Ratio | Relative | Auto | Code = DEFAULT,
        baseline: Alignment
        | Auto
        | Length
        | Ratio
        | Relative
        | Mapping[str, Value]
        | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        clip: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The contents of the box. The default is `none`.
            width: The width of the box. The default is `auto`.
            height: The height of the box. The default is `auto`.
            baseline: The vertical position of the box's baseline. This is used to align the box
                with the text surrounding it in a paragraph, as the baseline is meant to go right
                below text by default. The default is `(at: auto, shift: 0% + 0pt)`.
            fill: The box's background color. See the rectangle's documentation for more details.
                The default is `none`.
            stroke: The box's border color. See the rectangle's documentation for more details. The
                default is `(:)`.
            radius: How much to round the box's corners. See the rectangle's documentation for more
                details. The default is `(:)`.
            inset: How much to pad the box's content. The default is `(:)`.
            outset: How much to expand the box's size without affecting the layout. The default is
                `(:)`.
            clip: Whether to clip the content inside the box. The default is `false`.
        """
        Element.__init__(
            self,
            call(
                "box",
                [as_body(body)],
                {
                    "width": width,
                    "height": height,
                    "baseline": baseline,
                    "fill": fill,
                    "stroke": stroke,
                    "radius": radius,
                    "inset": inset,
                    "outset": outset,
                    "clip": clip,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        width: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        height: Length | Ratio | Relative | Auto | Code = DEFAULT,
        baseline: Alignment
        | Auto
        | Length
        | Ratio
        | Relative
        | Mapping[str, Value]
        | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        clip: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "box",
            [],
            {
                "width": width,
                "height": height,
                "baseline": baseline,
                "fill": fill,
                "stroke": stroke,
                "radius": radius,
                "inset": inset,
                "outset": outset,
                "clip": clip,
            },
        )


class circle(Element):
    """A circle with optional content."""

    typst_name: ClassVar[str] = "circle"

    def __init__(
        self,
        body: Body | None = DEFAULT,
        *,
        radius: Length | Code = DEFAULT,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to place into the circle. The circle expands to fit this content,
                keeping the 1-1 aspect ratio. The default is `none`.
            radius: The circle's radius. This is mutually exclusive with `width` and `height`. The
                default is `0pt`.
            width: The circle's width. This is mutually exclusive with `radius` and `height`. The
                default is `auto`.
            height: The circle's height. This is mutually exclusive with `radius` and `width`. The
                default is `auto`.
            fill: How to fill the circle. See the rectangle's documentation for more details. The
                default is `none`.
            stroke: How to stroke the circle. See the rectangle's documentation for more details.
                The default is `auto`.
            inset: How much to pad the circle's content. See the box's documentation for more
                details. The default is `0% + 5pt`.
            outset: How much to expand the circle's size without affecting the layout. See the box's
                documentation for more details. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "circle",
                [as_body(body)],
                {
                    "radius": radius,
                    "width": width,
                    "height": height,
                    "fill": fill,
                    "stroke": stroke,
                    "inset": inset,
                    "outset": outset,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        radius: Length | Code = DEFAULT,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "circle",
            [],
            {
                "radius": radius,
                "width": width,
                "height": height,
                "fill": fill,
                "stroke": stroke,
                "inset": inset,
                "outset": outset,
            },
        )


class cite(Element):
    """Cite a work from the bibliography."""

    typst_name: ClassVar[str] = "cite"

    def __init__(
        self,
        key: str | Label | Code,
        *,
        supplement: Body | None = DEFAULT,
        form: Literal["normal", "prose", "full", "author", "year"] | Code | None = DEFAULT,
        style: BibliographyStyle | PurePath | str | bytes | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            key: The citation key that identifies the entry in the bibliography that shall be cited,
                as a label.
            supplement: A supplement for the citation such as page or chapter number. The default is
                `none`.
            form: The kind of citation to produce. Different forms are useful in different
                scenarios: A normal citation is useful as a source at the end of a sentence, while a
                "prose" citation is more suitable for inclusion in the flow of text. The default is
                `"normal"`.
            style: The citation style. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "cite",
                [as_label(key)],
                {"supplement": as_body(supplement), "form": form, "style": style},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        supplement: Body | None = DEFAULT,
        form: Literal["normal", "prose", "full", "author", "year"] | Code | None = DEFAULT,
        style: BibliographyStyle | PurePath | str | bytes | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "cite", [], {"supplement": as_body(supplement), "form": form, "style": style}
        )


class colbreak(Element):
    """Forces a column break."""

    typst_name: ClassVar[str] = "colbreak"

    def __init__(self, *, weak: bool | Code = DEFAULT) -> None:
        """Make the element.

        Args:
            weak: If `true`, the column break is skipped if the current column is already empty. The
                default is `false`.
        """
        Element.__init__(self, call("colbreak", [], {"weak": weak}))

    @classmethod
    def set(cls, *, weak: bool | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("colbreak", [], {"weak": weak})


class columns(Element):
    """Separates a region into multiple equally sized columns."""

    typst_name: ClassVar[str] = "columns"

    def __init__(
        self, count: int | Code, body: Body, *, gutter: Length | Ratio | Relative | Code = DEFAULT
    ) -> None:
        """Make the element.

        Args:
            count: The number of columns.
            body: The content that should be layouted into the columns.
            gutter: The size of the gutter space between each column. The default is `4% + 0pt`.
        """
        Element.__init__(self, call("columns", [count, as_body(body)], {"gutter": gutter}))

    @classmethod
    def set(
        cls, count: int | Code = DEFAULT, *, gutter: Length | Ratio | Relative | Code = DEFAULT
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("columns", [count], {"gutter": gutter})


class curve(Element):
    """A curve consisting of movements, lines, and Bézier segments."""

    typst_name: ClassVar[str] = "curve"

    class move(Element):
        """Starts a new curve component."""

        typst_name: ClassVar[str] = "curve.move"

        def __init__(
            self, start: Sequence[Value] | Code, *, relative: bool | Code = DEFAULT
        ) -> None:
            """Make the element.

            Args:
                start: The starting point for the new component.
                relative: Whether the coordinates are relative to the previous point. The default is
                    `false`.
            """
            Element.__init__(self, call("curve.move", [start], {"relative": relative}))

        @classmethod
        def set(cls, *, relative: bool | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("curve.move", [], {"relative": relative})

    class line(Element):
        """Adds a straight line from the current point to a following one."""

        typst_name: ClassVar[str] = "curve.line"

        def __init__(self, end: Sequence[Value] | Code, *, relative: bool | Code = DEFAULT) -> None:
            """Make the element.

            Args:
                end: The point at which the line shall end.
                relative: Whether the coordinates are relative to the previous point. The default is
                    `false`.
            """
            Element.__init__(self, call("curve.line", [end], {"relative": relative}))

        @classmethod
        def set(cls, *, relative: bool | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("curve.line", [], {"relative": relative})

    class quad(Element):
        """Curve Quadratic Segment.

        Adds a quadratic Bézier curve segment from the last point to `end`, using `control` as the
        control point.
        """

        typst_name: ClassVar[str] = "curve.quad"

        def __init__(
            self,
            control: Sequence[Value] | Auto | Code | None,
            end: Sequence[Value] | Code,
            *,
            relative: bool | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                control: The control point of the quadratic Bézier curve.
                end: The point at which the segment shall end.
                relative: Whether the `control` and `end` coordinates are relative to the previous
                    point. The default is `false`.
            """
            Element.__init__(self, call("curve.quad", [control, end], {"relative": relative}))

        @classmethod
        def set(cls, *, relative: bool | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("curve.quad", [], {"relative": relative})

    class cubic(Element):
        """Curve Cubic Segment.

        Adds a cubic Bézier curve segment from the last point to `end`, using `control-start` and
        `control-end` as the control points.
        """

        typst_name: ClassVar[str] = "curve.cubic"

        def __init__(
            self,
            control_start: Sequence[Value] | Auto | Code | None,
            control_end: Sequence[Value] | Code | None,
            end: Sequence[Value] | Code,
            *,
            relative: bool | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                control_start: The control point going out from the start of the curve segment.
                control_end: The control point going into the end point of the curve segment.
                end: The point at which the curve segment shall end.
                relative: Whether the `control-start`, `control-end`, and `end` coordinates are
                    relative to the previous point. The default is `false`.
            """
            Element.__init__(
                self, call("curve.cubic", [control_start, control_end, end], {"relative": relative})
            )

        @classmethod
        def set(cls, *, relative: bool | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("curve.cubic", [], {"relative": relative})

    class close(Element):
        """Curve Close.

        Closes the curve by adding a segment from the last point to the start of the curve (or the
        last preceding `curve.move` point).
        """

        typst_name: ClassVar[str] = "curve.close"

        def __init__(self, *, mode: Literal["smooth", "straight"] | Code = DEFAULT) -> None:
            """Make the element.

            Args:
                mode: How to close the curve. The default is `"smooth"`.
            """
            Element.__init__(self, call("curve.close", [], {"mode": mode}))

        @classmethod
        def set(cls, *, mode: Literal["smooth", "straight"] | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("curve.close", [], {"mode": mode})

    def __init__(
        self,
        *components: Item,
        fill: Color | Code | None = DEFAULT,
        fill_rule: Literal["non-zero", "even-odd"] | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *components: The components of the curve, in the form of moves, line and Bézier segment,
                and closes.
            fill: How to fill the curve. The default is `none`.
            fill_rule: The drawing rule used to fill the curve. The default is `"non-zero"`.
            stroke: How to stroke the curve. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "curve",
                [*as_items("curve", components)],
                {"fill": fill, "fill-rule": fill_rule, "stroke": stroke},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        fill: Color | Code | None = DEFAULT,
        fill_rule: Literal["non-zero", "even-odd"] | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("curve", [], {"fill": fill, "fill-rule": fill_rule, "stroke": stroke})


class divider(Element):
    """A thematic break that separates sections of content."""

    typst_name: ClassVar[str] = "divider"

    def __init__(self) -> None:
        """Make the element."""
        Element.__init__(self, call("divider", [], {}))


class document(Element):
    """Manages metadata and is used to add a document file to a bundle."""

    typst_name: ClassVar[str] = "document"

    def __init__(
        self,
        path: str | Code,
        body: Body,
        *,
        format: Literal["pdf", "png", "svg", "html"] | Auto | Code = DEFAULT,
        title: Body | None = DEFAULT,
        author: str | Sequence[Value] | Code = DEFAULT,
        description: Body | None = DEFAULT,
        keywords: str | Sequence[Value] | Code = DEFAULT,
        date: date | Auto | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            path: The path in the bundle at which the exported document will be placed.
            body: The content that makes up the document.
            format: Which format to export in. The default is `auto`.
            title: The document's title. This is rendered as the title of the PDF viewer window or
                the browser tab of the page. The default is `none`.
            author: The document's authors. The default is `()`.
            description: The document's description. The default is `none`.
            keywords: The document's keywords. The default is `()`.
            date: The document's creation date. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "document",
                [path, as_body(body)],
                {
                    "format": format,
                    "title": as_body(title),
                    "author": author,
                    "description": as_body(description),
                    "keywords": keywords,
                    "date": date,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        format: Literal["pdf", "png", "svg", "html"] | Auto | Code = DEFAULT,
        title: Body | None = DEFAULT,
        author: str | Sequence[Value] | Code = DEFAULT,
        description: Body | None = DEFAULT,
        keywords: str | Sequence[Value] | Code = DEFAULT,
        date: date | Auto | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "document",
            [],
            {
                "format": format,
                "title": as_body(title),
                "author": author,
                "description": as_body(description),
                "keywords": keywords,
                "date": date,
            },
        )


class ellipse(Element):
    """An ellipse with optional content."""

    typst_name: ClassVar[str] = "ellipse"

    def __init__(
        self,
        body: Body | None = DEFAULT,
        *,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to place into the ellipse. The default is `none`.
            width: The ellipse's width, relative to its parent container. The default is `auto`.
            height: The ellipse's height, relative to its parent container. The default is `auto`.
            fill: How to fill the ellipse. See the rectangle's documentation for more details. The
                default is `none`.
            stroke: How to stroke the ellipse. See the rectangle's documentation for more details.
                The default is `auto`.
            inset: How much to pad the ellipse's content. See the box's documentation for more
                details. The default is `0% + 5pt`.
            outset: How much to expand the ellipse's size without affecting the layout. See the
                box's documentation for more details. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "ellipse",
                [as_body(body)],
                {
                    "width": width,
                    "height": height,
                    "fill": fill,
                    "stroke": stroke,
                    "inset": inset,
                    "outset": outset,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "ellipse",
            [],
            {
                "width": width,
                "height": height,
                "fill": fill,
                "stroke": stroke,
                "inset": inset,
                "outset": outset,
            },
        )


class emph(Element):
    """Emphasizes content by toggling italics."""

    typst_name: ClassVar[str] = "emph"

    def __init__(self, body: Body) -> None:
        """Make the element.

        Args:
            body: The content to emphasize.
        """
        Element.__init__(self, call("emph", [as_body(body)], {}))


class enum(Element):
    """A numbered list."""

    typst_name: ClassVar[str] = "enum"

    class item(Element):
        """An enumeration item."""

        typst_name: ClassVar[str] = "enum.item"

        def __init__(self, number: int | Auto | Code, body: Body) -> None:
            """Make the element.

            Args:
                number: The item's number.
                body: The item's body.
            """
            Element.__init__(self, call("enum.item", [number, as_body(body)], {}))

        @classmethod
        def set(cls, number: int | Auto | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("enum.item", [number], {})

    def __init__(
        self,
        *children: Item,
        tight: bool | Code = DEFAULT,
        numbering: str | Code = DEFAULT,
        start: int | Auto | Code = DEFAULT,
        full: bool | Code = DEFAULT,
        reversed: bool | Code = DEFAULT,
        indent: Length | Code = DEFAULT,
        body_indent: Length | Code = DEFAULT,
        spacing: Length | Auto | Code = DEFAULT,
        number_align: Alignment | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *children: The numbered list's items.
            tight: Defines the default spacing of the enumeration. If it is `false`, the items are
                spaced apart with paragraph spacing. If it is `true`, they use paragraph leading
                instead. This makes the list more compact, which can look better if the items are
                short. The default is `true`.
            numbering: How to number the enumeration. Accepts a numbering pattern or function. The
                default is `"1."`.
            start: Which number to start the enumeration with. The default is `auto`.
            full: Whether to display the full numbering, including the numbers of all parent
                enumerations. The default is `false`.
            reversed: Whether to reverse the numbering for this enumeration. The default is `false`.
            indent: The indentation of each item. The default is `0pt`.
            body_indent: The space between the numbering and the body of each item. The default is
                `0.5em`.
            spacing: The spacing between the items of the enumeration. The default is `auto`.
            number_align: The alignment that enum numbers should have. The default is `end`.
        """
        Element.__init__(
            self,
            call(
                "enum",
                [*as_items("enum", children)],
                {
                    "tight": tight,
                    "numbering": numbering,
                    "start": start,
                    "full": full,
                    "reversed": reversed,
                    "indent": indent,
                    "body-indent": body_indent,
                    "spacing": spacing,
                    "number-align": number_align,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        tight: bool | Code = DEFAULT,
        numbering: str | Code = DEFAULT,
        start: int | Auto | Code = DEFAULT,
        full: bool | Code = DEFAULT,
        reversed: bool | Code = DEFAULT,
        indent: Length | Code = DEFAULT,
        body_indent: Length | Code = DEFAULT,
        spacing: Length | Auto | Code = DEFAULT,
        number_align: Alignment | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "enum",
            [],
            {
                "tight": tight,
                "numbering": numbering,
                "start": start,
                "full": full,
                "reversed": reversed,
                "indent": indent,
                "body-indent": body_indent,
                "spacing": spacing,
                "number-align": number_align,
            },
        )


class equation(Element):
    """A mathematical equation."""

    typst_name: ClassVar[str] = "math.equation"

    def __init__(
        self,
        body: Body,
        *,
        block: bool | Code = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        number_align: Alignment | Code = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        alt: str | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The contents of the equation.
            block: Whether the equation is displayed as a separate block. The default is `false`.
            numbering: How to number block-level equations. Accepts a numbering pattern or function
                taking a single number. The default is `none`.
            number_align: The alignment of the equation numbering. The default is `end + horizon`.
            supplement: A supplement for the equation. The default is `auto`.
            alt: An alternative description of the mathematical equation. The default is `none`.
        """
        Element.__init__(
            self,
            call(
                "math.equation",
                [as_body(body)],
                {
                    "block": block,
                    "numbering": numbering,
                    "number-align": number_align,
                    "supplement": as_body(supplement),
                    "alt": alt,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        block: bool | Code = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        number_align: Alignment | Code = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        alt: str | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "math.equation",
            [],
            {
                "block": block,
                "numbering": numbering,
                "number-align": number_align,
                "supplement": as_body(supplement),
                "alt": alt,
            },
        )


class figure(Element):
    """A figure with an optional caption."""

    typst_name: ClassVar[str] = "figure"

    class caption(Element):
        """The caption of a figure.

        This element can be used in set and show rules to customize the appearance of captions for
        all figures or figures of a specific kind.
        """

        typst_name: ClassVar[str] = "figure.caption"

        def __init__(
            self,
            body: Body,
            *,
            position: Alignment | Code = DEFAULT,
            separator: Body | Auto = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                body: The caption's body.
                position: The caption's position in the figure. Either `top` or `bottom`. The
                    default is `bottom`.
                separator: The separator which will appear between the number and body. The default
                    is `auto`.
            """
            Element.__init__(
                self,
                call(
                    "figure.caption",
                    [as_body(body)],
                    {"position": position, "separator": as_body(separator)},
                ),
            )

        @classmethod
        def set(
            cls, *, position: Alignment | Code = DEFAULT, separator: Body | Auto = DEFAULT
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "figure.caption", [], {"position": position, "separator": as_body(separator)}
            )

    def __init__(
        self,
        body: Body,
        *,
        alt: str | Code | None = DEFAULT,
        placement: Alignment | Auto | Code | None = DEFAULT,
        scope: Literal["column", "parent"] | Code = DEFAULT,
        caption: Body | None = DEFAULT,
        kind: str | Auto | type[Element] | Code = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        gap: Length | Code = DEFAULT,
        outlined: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content of the figure. Often, an image.
            alt: An alternative description of the figure. The default is `none`.
            placement: The figure's placement on the page. The default is `none`.
            scope: Relative to which containing scope the figure is placed. The default is
                `"column"`.
            caption: The figure's caption. The default is `none`.
            kind: The kind of figure this is. The default is `auto`.
            supplement: The figure's supplement. The default is `auto`.
            numbering: How to number the figure. Accepts a numbering pattern or function taking a
                single number. The default is `"1"`.
            gap: The vertical gap between the body and caption. The default is `0.65em`.
            outlined: Whether the figure should appear in an outline of figures. The default is
                `true`.
        """
        Element.__init__(
            self,
            call(
                "figure",
                [as_body(body)],
                {
                    "alt": alt,
                    "placement": placement,
                    "scope": scope,
                    "caption": as_body(caption),
                    "kind": kind,
                    "supplement": as_body(supplement),
                    "numbering": numbering,
                    "gap": gap,
                    "outlined": outlined,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        alt: str | Code | None = DEFAULT,
        placement: Alignment | Auto | Code | None = DEFAULT,
        scope: Literal["column", "parent"] | Code = DEFAULT,
        caption: Body | None = DEFAULT,
        kind: str | Auto | type[Element] | Code = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        gap: Length | Code = DEFAULT,
        outlined: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "figure",
            [],
            {
                "alt": alt,
                "placement": placement,
                "scope": scope,
                "caption": as_body(caption),
                "kind": kind,
                "supplement": as_body(supplement),
                "numbering": numbering,
                "gap": gap,
                "outlined": outlined,
            },
        )


class footnote(Element):
    """A footnote."""

    typst_name: ClassVar[str] = "footnote"

    class entry(Element):
        """An entry in a footnote list."""

        typst_name: ClassVar[str] = "footnote.entry"

        def __init__(
            self,
            note: Body,
            *,
            separator: Body = DEFAULT,
            clearance: Length | Code = DEFAULT,
            gap: Length | Code = DEFAULT,
            indent: Length | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                note: The footnote for this entry. Its location can be used to determine the
                    footnote counter state.
                separator: The separator between the document body and the footnote listing. The
                    default is `line(length: 30% + 0pt, stroke: 0.05em)`.
                clearance: The amount of clearance between the document body and the separator. The
                    default is `1em`.
                gap: The gap between footnote entries. The default is `0.5em`.
                indent: The indent of each footnote entry. The default is `1em`.
            """
            Element.__init__(
                self,
                call(
                    "footnote.entry",
                    [as_body(note)],
                    {
                        "separator": as_body(separator),
                        "clearance": clearance,
                        "gap": gap,
                        "indent": indent,
                    },
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            separator: Body = DEFAULT,
            clearance: Length | Code = DEFAULT,
            gap: Length | Code = DEFAULT,
            indent: Length | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "footnote.entry",
                [],
                {
                    "separator": as_body(separator),
                    "clearance": clearance,
                    "gap": gap,
                    "indent": indent,
                },
            )

    def __init__(self, body: Body | Label, *, numbering: str | Code = DEFAULT) -> None:
        """Make the element.

        Args:
            body: The content to put into the footnote. Can also be the label of another footnote
                this one should point to.
            numbering: How to number footnotes. Accepts a numbering pattern or function taking a
                single number. The default is `"1"`.
        """
        Element.__init__(self, call("footnote", [as_body(body)], {"numbering": numbering}))

    @classmethod
    def set(cls, *, numbering: str | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("footnote", [], {"numbering": numbering})


class grid(Element):
    """Arranges content in a grid."""

    typst_name: ClassVar[str] = "grid"

    class cell(Element):
        """A cell in the grid.

        You can use this function in the argument list of a grid to override grid style properties
        for an individual cell or manually positioning it within the grid. You can also use this
        function in show rules to apply certain styles to multiple cells at once.
        """

        typst_name: ClassVar[str] = "grid.cell"

        def __init__(
            self,
            body: Body,
            *,
            x: int | Auto | Code = DEFAULT,
            y: int | Auto | Code = DEFAULT,
            colspan: int | Code = DEFAULT,
            rowspan: int | Code = DEFAULT,
            inset: Length | Ratio | Relative | Mapping[str, Value] | Auto | Code = DEFAULT,
            align: Alignment | Auto | Code = DEFAULT,
            fill: Color | Auto | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            breakable: bool | Auto | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                body: The cell's body.
                x: The cell's column (zero-indexed). This field may be used in show rules to style a
                    cell depending on its column. The default is `auto`.
                y: The cell's row (zero-indexed). This field may be used in show rules to style a
                    cell depending on its row. The default is `auto`.
                colspan: The amount of columns spanned by this cell. The default is `1`.
                rowspan: The amount of rows spanned by this cell. The default is `1`.
                inset: The cell's inset override. The default is `auto`.
                align: The cell's alignment override. The default is `auto`.
                fill: The cell's fill override. The default is `auto`.
                stroke: The cell's stroke override. The default is `(:)`.
                breakable: Whether rows spanned by this cell can be placed in different pages. When
                    equal to `auto`, a cell spanning only fixed-size rows is unbreakable, while a
                    cell spanning at least one `auto`-sized row is breakable. The default is `auto`.
            """
            Element.__init__(
                self,
                call(
                    "grid.cell",
                    [as_body(body)],
                    {
                        "x": x,
                        "y": y,
                        "colspan": colspan,
                        "rowspan": rowspan,
                        "inset": inset,
                        "align": align,
                        "fill": fill,
                        "stroke": stroke,
                        "breakable": breakable,
                    },
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            x: int | Auto | Code = DEFAULT,
            y: int | Auto | Code = DEFAULT,
            colspan: int | Code = DEFAULT,
            rowspan: int | Code = DEFAULT,
            inset: Length | Ratio | Relative | Mapping[str, Value] | Auto | Code = DEFAULT,
            align: Alignment | Auto | Code = DEFAULT,
            fill: Color | Auto | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            breakable: bool | Auto | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "grid.cell",
                [],
                {
                    "x": x,
                    "y": y,
                    "colspan": colspan,
                    "rowspan": rowspan,
                    "inset": inset,
                    "align": align,
                    "fill": fill,
                    "stroke": stroke,
                    "breakable": breakable,
                },
            )

    class hline(Element):
        """A horizontal line in the grid."""

        typst_name: ClassVar[str] = "grid.hline"

        def __init__(
            self,
            *,
            y: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                y: The row above which the horizontal line is placed (zero-indexed). If the
                    `position` field is set to `bottom`, the line is placed below the row with the
                    given index instead (see position for details). The default is `auto`.
                start: The column at which the horizontal line starts (zero-indexed, inclusive). The
                    default is `0`.
                end: The column before which the horizontal line ends (zero-indexed, exclusive).
                    Therefore, the horizontal line will be drawn up to and across column `end - 1`.
                    The default is `none`.
                stroke: The line's stroke. The default is `1pt + black`.
                position: The position at which the line is placed, given its row (`y`) - either
                    `top` to draw above it or `bottom` to draw below it. The default is `top`.
            """
            Element.__init__(
                self,
                call(
                    "grid.hline",
                    [],
                    {"y": y, "start": start, "end": end, "stroke": stroke, "position": position},
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            y: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "grid.hline",
                [],
                {"y": y, "start": start, "end": end, "stroke": stroke, "position": position},
            )

    class vline(Element):
        """A vertical line in the grid."""

        typst_name: ClassVar[str] = "grid.vline"

        def __init__(
            self,
            *,
            x: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                x: The column before which the vertical line is placed (zero-indexed). If the
                    `position` field is set to `end`, the line is placed after the column with the
                    given index instead (see position for details). The default is `auto`.
                start: The row at which the vertical line starts (zero-indexed, inclusive). The
                    default is `0`.
                end: The row on top of which the vertical line ends (zero-indexed, exclusive).
                    Therefore, the vertical line will be drawn up to and across row `end - 1`. The
                    default is `none`.
                stroke: The line's stroke. The default is `1pt + black`.
                position: The position at which the line is placed, given its column (`x`) – either
                    `start` to draw before it or `end` to draw after it. The default is `start`.
            """
            Element.__init__(
                self,
                call(
                    "grid.vline",
                    [],
                    {"x": x, "start": start, "end": end, "stroke": stroke, "position": position},
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            x: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "grid.vline",
                [],
                {"x": x, "start": start, "end": end, "stroke": stroke, "position": position},
            )

    class header(Element):
        """A repeatable grid header."""

        typst_name: ClassVar[str] = "grid.header"

        def __init__(
            self, *children: Item, repeat: bool | Code = DEFAULT, level: int | Code = DEFAULT
        ) -> None:
            """Make the element.

            Args:
                *children: The cells and lines within the header.
                repeat: Whether this header should be repeated across pages. The default is `true`.
                level: The level of the header. Must not be zero. The default is `1`.
            """
            Element.__init__(
                self,
                call(
                    "grid.header",
                    [*as_items("grid.header", children)],
                    {"repeat": repeat, "level": level},
                ),
            )

        @classmethod
        def set(cls, *, repeat: bool | Code = DEFAULT, level: int | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("grid.header", [], {"repeat": repeat, "level": level})

    class footer(Element):
        """A repeatable grid footer."""

        typst_name: ClassVar[str] = "grid.footer"

        def __init__(self, *children: Item, repeat: bool | Code = DEFAULT) -> None:
            """Make the element.

            Args:
                *children: The cells and lines within the footer.
                repeat: Whether this footer should be repeated across pages. The default is `true`.
            """
            Element.__init__(
                self, call("grid.footer", [*as_items("grid.footer", children)], {"repeat": repeat})
            )

        @classmethod
        def set(cls, *, repeat: bool | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("grid.footer", [], {"repeat": repeat})

    def __init__(
        self,
        *children: Item,
        columns: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        rows: Auto | Length | Ratio | Relative | Fraction | int | Sequence[Value] | Code = DEFAULT,
        gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        column_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        row_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Sequence[Value] | Code = DEFAULT,
        align: Alignment | Auto | Sequence[Value] | Code = DEFAULT,
        fill: Color | Sequence[Value] | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Sequence[Value] | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *children: The contents of the grid cells, plus any extra grid lines specified with the
                hline and vline elements.
            columns: The column sizes. The default is `()`.
            rows: The row sizes. The default is `()`.
            gutter: The gaps between rows and columns. This is a shorthand to set `column-gutter`
                and `row-gutter` to the same value. The default is `()`.
            column_gutter: The gaps between columns. The default is `()`.
            row_gutter: The gaps between rows. The default is `()`.
            inset: How much to pad the cells' content. The default is `(:)`.
            align: How to align the cells' content. The default is `auto`.
            fill: How to fill the cells. The default is `none`.
            stroke: How to stroke the cells. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "grid",
                [*as_items("grid", children)],
                {
                    "columns": columns,
                    "rows": rows,
                    "gutter": gutter,
                    "column-gutter": column_gutter,
                    "row-gutter": row_gutter,
                    "inset": inset,
                    "align": align,
                    "fill": fill,
                    "stroke": stroke,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        columns: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        rows: Auto | Length | Ratio | Relative | Fraction | int | Sequence[Value] | Code = DEFAULT,
        gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        column_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        row_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Sequence[Value] | Code = DEFAULT,
        align: Alignment | Auto | Sequence[Value] | Code = DEFAULT,
        fill: Color | Sequence[Value] | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Sequence[Value] | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "grid",
            [],
            {
                "columns": columns,
                "rows": rows,
                "gutter": gutter,
                "column-gutter": column_gutter,
                "row-gutter": row_gutter,
                "inset": inset,
                "align": align,
                "fill": fill,
                "stroke": stroke,
            },
        )


class h(Element):
    """Inserts horizontal spacing into a paragraph."""

    typst_name: ClassVar[str] = "h"

    def __init__(
        self, amount: Length | Ratio | Relative | Fraction | Code, *, weak: bool | Code = DEFAULT
    ) -> None:
        """Make the element.

        Args:
            amount: How much spacing to insert.
            weak: If `true`, the spacing collapses at the start or end of a paragraph. Moreover,
                from multiple adjacent weak spacings all but the largest one collapse. The default
                is `false`.
        """
        Element.__init__(self, call("h", [amount], {"weak": weak}))

    @classmethod
    def set(cls, *, weak: bool | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("h", [], {"weak": weak})


class heading(Element):
    """A section heading."""

    typst_name: ClassVar[str] = "heading"

    def __init__(
        self,
        body: Body,
        *,
        level: int | Auto | Code = DEFAULT,
        depth: int | Code = DEFAULT,
        offset: int | Code = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        outlined: bool | Code = DEFAULT,
        bookmarked: bool | Auto | Code = DEFAULT,
        hanging_indent: Length | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The heading's title.
            level: The absolute nesting depth of the heading, starting from one. If set to `auto`,
                it is computed from `offset + depth`. The default is `auto`.
            depth: The relative nesting depth of the heading, starting from one. This is combined
                with `offset` to compute the actual `level`. The default is `1`.
            offset: The starting offset of each heading's `level`, used to turn its relative `depth`
                into its absolute `level`. The default is `0`.
            numbering: How to number the heading. Accepts a numbering pattern or function taking
                multiple numbers. The default is `none`.
            supplement: A supplement for the heading. The default is `auto`.
            outlined: Whether the heading should appear in the outline. The default is `true`.
            bookmarked: Whether the heading should appear as a bookmark in the exported PDF's
                outline. Doesn't affect other export formats, such as PNG. The default is `auto`.
            hanging_indent: The indent all but the first line of a heading should have. The default
                is `auto`.
        """
        Element.__init__(
            self,
            call(
                "heading",
                [as_body(body)],
                {
                    "level": level,
                    "depth": depth,
                    "offset": offset,
                    "numbering": numbering,
                    "supplement": as_body(supplement),
                    "outlined": outlined,
                    "bookmarked": bookmarked,
                    "hanging-indent": hanging_indent,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        level: int | Auto | Code = DEFAULT,
        depth: int | Code = DEFAULT,
        offset: int | Code = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        outlined: bool | Code = DEFAULT,
        bookmarked: bool | Auto | Code = DEFAULT,
        hanging_indent: Length | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "heading",
            [],
            {
                "level": level,
                "depth": depth,
                "offset": offset,
                "numbering": numbering,
                "supplement": as_body(supplement),
                "outlined": outlined,
                "bookmarked": bookmarked,
                "hanging-indent": hanging_indent,
            },
        )


class hide(Element):
    """Hides content without affecting layout."""

    typst_name: ClassVar[str] = "hide"

    def __init__(self, body: Body) -> None:
        """Make the element.

        Args:
            body: The content to hide.
        """
        Element.__init__(self, call("hide", [as_body(body)], {}))


class highlight(Element):
    """Highlights text with a background color."""

    typst_name: ClassVar[str] = "highlight"

    def __init__(
        self,
        body: Body,
        *,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        top_edge: Literal["ascender", "cap-height", "x-height", "baseline", "bounds"]
        | Length
        | Code = DEFAULT,
        bottom_edge: Literal["baseline", "descender", "bounds"] | Length | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content that should be highlighted.
            fill: The color to highlight the text with. The default is `rgb("#fffd11a1")`.
            stroke: The highlight's border color. See the rectangle's documentation for more
                details. The default is `(:)`.
            top_edge: The top end of the background rectangle. The default is `"ascender"`.
            bottom_edge: The bottom end of the background rectangle. The default is `"descender"`.
            extent: The amount by which to extend the background to the sides beyond (or within if
                negative) the content. The default is `0pt`.
            radius: How much to round the highlight's corners. See the rectangle's documentation for
                more details. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "highlight",
                [as_body(body)],
                {
                    "fill": fill,
                    "stroke": stroke,
                    "top-edge": top_edge,
                    "bottom-edge": bottom_edge,
                    "extent": extent,
                    "radius": radius,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        top_edge: Literal["ascender", "cap-height", "x-height", "baseline", "bounds"]
        | Length
        | Code = DEFAULT,
        bottom_edge: Literal["baseline", "descender", "bounds"] | Length | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "highlight",
            [],
            {
                "fill": fill,
                "stroke": stroke,
                "top-edge": top_edge,
                "bottom-edge": bottom_edge,
                "extent": extent,
                "radius": radius,
            },
        )


class image(Element):
    """A raster or vector graphic."""

    typst_name: ClassVar[str] = "image"

    def __init__(
        self,
        source: PurePath | str | bytes | Code,
        *,
        format: Literal["png", "jpg", "gif", "webp", "svg", "pdf"]
        | Mapping[str, Value]
        | Auto
        | Code = DEFAULT,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        alt: str | Code | None = DEFAULT,
        page: int | Code = DEFAULT,
        fit: Literal["cover", "contain", "stretch"] | Code = DEFAULT,
        scaling: Literal["smooth", "pixelated"] | Auto | Code = DEFAULT,
        icc: PurePath | str | bytes | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            source: A path to an image file or raw bytes making up an image in one of the supported
                formats.
            format: The image's format. The default is `auto`.
            width: The width of the image. The default is `auto`.
            height: The height of the image. The default is `auto`.
            alt: An alternative description of the image. The default is `none`.
            page: The page number that should be embedded as an image. This attribute only has an
                effect for PDF files. The default is `1`.
            fit: How the image should adjust itself to a given area (the area is defined by the
                `width` and `height` fields). Note that `fit` doesn't visually change anything if
                the area's aspect ratio is the same as the image's one. The default is `"cover"`.
            scaling: A hint to viewers how they should scale the image. The default is `auto`.
            icc: An ICC profile for the image. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "image",
                [source],
                {
                    "format": format,
                    "width": width,
                    "height": height,
                    "alt": alt,
                    "page": page,
                    "fit": fit,
                    "scaling": scaling,
                    "icc": icc,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        format: Literal["png", "jpg", "gif", "webp", "svg", "pdf"]
        | Mapping[str, Value]
        | Auto
        | Code = DEFAULT,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        alt: str | Code | None = DEFAULT,
        page: int | Code = DEFAULT,
        fit: Literal["cover", "contain", "stretch"] | Code = DEFAULT,
        scaling: Literal["smooth", "pixelated"] | Auto | Code = DEFAULT,
        icc: PurePath | str | bytes | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "image",
            [],
            {
                "format": format,
                "width": width,
                "height": height,
                "alt": alt,
                "page": page,
                "fit": fit,
                "scaling": scaling,
                "icc": icc,
            },
        )


class line(Element):
    """A line from one point to another."""

    typst_name: ClassVar[str] = "line"

    def __init__(
        self,
        *,
        start: Sequence[Value] | Code = DEFAULT,
        end: Sequence[Value] | Code | None = DEFAULT,
        length: Length | Ratio | Relative | Code = DEFAULT,
        angle: Angle | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            start: The start point of the line. The default is `(0% + 0pt, 0% + 0pt)`.
            end: The point where the line ends. The default is `none`.
            length: The line's length. This is only respected if `end` is `none`. The default is `0%
                + 30pt`.
            angle: The angle at which the line points away from the origin. This is only respected
                if `end` is `none`. The default is `0deg`.
            stroke: How to stroke the line. The default is `1pt + black`.
        """
        Element.__init__(
            self,
            call(
                "line",
                [],
                {"start": start, "end": end, "length": length, "angle": angle, "stroke": stroke},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        start: Sequence[Value] | Code = DEFAULT,
        end: Sequence[Value] | Code | None = DEFAULT,
        length: Length | Ratio | Relative | Code = DEFAULT,
        angle: Angle | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "line",
            [],
            {"start": start, "end": end, "length": length, "angle": angle, "stroke": stroke},
        )


class linebreak(Element):
    """Inserts a line break."""

    typst_name: ClassVar[str] = "linebreak"

    def __init__(self, *, justify: bool | Code = DEFAULT) -> None:
        """Make the element.

        Args:
            justify: Whether to justify the line before the break. The default is `false`.
        """
        Element.__init__(self, call("linebreak", [], {"justify": justify}))

    @classmethod
    def set(cls, *, justify: bool | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("linebreak", [], {"justify": justify})


class link(Element):
    """Links to a URL or a location in the document."""

    typst_name: ClassVar[str] = "link"

    def __init__(self, dest: str | Mapping[str, Value] | Label | Code, body: Body) -> None:
        """Make the element.

        Args:
            dest: The destination the link points to.
            body: The content that should become a link.
        """
        Element.__init__(self, call("link", [dest, as_body(body)], {}))


class list(Element):
    """A bullet list."""

    typst_name: ClassVar[str] = "list"

    class item(Element):
        """A bullet list item."""

        typst_name: ClassVar[str] = "list.item"

        def __init__(self, body: Body) -> None:
            """Make the element.

            Args:
                body: The item's body.
            """
            Element.__init__(self, call("list.item", [as_body(body)], {}))

    def __init__(
        self,
        *children: Item,
        tight: bool | Code = DEFAULT,
        marker: Body | Sequence[Value] = DEFAULT,
        indent: Length | Code = DEFAULT,
        body_indent: Length | Code = DEFAULT,
        spacing: Length | Auto | Code = DEFAULT,
        marker_align: Alignment | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *children: The bullet list's children.
            tight: Defines the default spacing of the list. If it is `false`, the items are spaced
                apart with paragraph spacing. If it is `true`, they use paragraph leading instead.
                This makes the list more compact, which can look better if the items are short. The
                default is `true`.
            marker: The marker which introduces each item. The default is `([•], [‣], [–])`.
            indent: The indent of each item. The default is `0pt`.
            body_indent: The spacing between the marker and the body of each item. The default is
                `0.5em`.
            spacing: The spacing between the items of the list. The default is `auto`.
            marker_align: Alignment to use for list markers. The default is `end`.
        """
        Element.__init__(
            self,
            call(
                "list",
                [*as_items("list", children)],
                {
                    "tight": tight,
                    "marker": as_body(marker),
                    "indent": indent,
                    "body-indent": body_indent,
                    "spacing": spacing,
                    "marker-align": marker_align,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        tight: bool | Code = DEFAULT,
        marker: Body | Sequence[Value] = DEFAULT,
        indent: Length | Code = DEFAULT,
        body_indent: Length | Code = DEFAULT,
        spacing: Length | Auto | Code = DEFAULT,
        marker_align: Alignment | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "list",
            [],
            {
                "tight": tight,
                "marker": as_body(marker),
                "indent": indent,
                "body-indent": body_indent,
                "spacing": spacing,
                "marker-align": marker_align,
            },
        )


class lorem(Content):
    """Creates blind text."""

    def __init__(self, words: int | Code) -> None:
        """Make the element.

        Args:
            words: The length of the blind text in words.
        """
        Content.__init__(self, call("lorem", [words], {}))


class lower(Content):
    """Converts a string or content to lowercase."""

    def __init__(self, text: Body) -> None:
        """Make the element.

        Args:
            text: The text to convert to lowercase.
        """
        Content.__init__(self, call("lower", [as_body(text)], {}))


class metadata(Element):
    """Exposes a value to the query system without producing visible content."""

    typst_name: ClassVar[str] = "metadata"

    def __init__(self, value: Value) -> None:
        """Make the element.

        Args:
            value: The value to embed into the document.
        """
        Element.__init__(self, call("metadata", [value], {}))


class move(Element):
    """Moves content without affecting layout."""

    typst_name: ClassVar[str] = "move"

    def __init__(
        self,
        body: Body,
        *,
        dx: Length | Ratio | Relative | Code = DEFAULT,
        dy: Length | Ratio | Relative | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to move.
            dx: The horizontal displacement of the content. The default is `0% + 0pt`.
            dy: The vertical displacement of the content. The default is `0% + 0pt`.
        """
        Element.__init__(self, call("move", [as_body(body)], {"dx": dx, "dy": dy}))

    @classmethod
    def set(
        cls,
        *,
        dx: Length | Ratio | Relative | Code = DEFAULT,
        dy: Length | Ratio | Relative | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("move", [], {"dx": dx, "dy": dy})


class outline(Element):
    """A table of contents, figures, or other elements."""

    typst_name: ClassVar[str] = "outline"

    class entry(Element):
        """Represents an entry line in an outline."""

        typst_name: ClassVar[str] = "outline.entry"

        def __init__(
            self, level: int | Code, element: Body, *, fill: Body | None = DEFAULT
        ) -> None:
            """Make the element.

            Args:
                level: The nesting level of this outline entry. Starts at `1` for top-level entries.
                element: The element this entry refers to. Its location will be available through
                    the `location` method on the content and can be linked to.
                fill: Content to fill the space between the title and the page number. Can be set to
                    `none` to disable filling. The default is `repeat(body: [.], gap: 0.15em)`.
            """
            Element.__init__(
                self, call("outline.entry", [level, as_body(element)], {"fill": as_body(fill)})
            )

        @classmethod
        def set(cls, *, fill: Body | None = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("outline.entry", [], {"fill": as_body(fill)})

    def __init__(
        self,
        *,
        title: Body | Auto | None = DEFAULT,
        target: Label | type[Element] | Code = DEFAULT,
        depth: int | Code | None = DEFAULT,
        indent: Length | Ratio | Relative | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            title: The title of the outline. The default is `auto`.
            target: The type of element to include in the outline. The default is `heading`.
            depth: The maximum level up to which elements are included in the outline. When this
                argument is `none`, all elements are included. The default is `none`.
            indent: How to indent the outline's entries. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "outline",
                [],
                {"title": as_body(title), "target": target, "depth": depth, "indent": indent},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        title: Body | Auto | None = DEFAULT,
        target: Label | type[Element] | Code = DEFAULT,
        depth: int | Code | None = DEFAULT,
        indent: Length | Ratio | Relative | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "outline",
            [],
            {"title": as_body(title), "target": target, "depth": depth, "indent": indent},
        )


class overline(Element):
    """Adds a line over text."""

    typst_name: ClassVar[str] = "overline"

    def __init__(
        self,
        body: Body,
        *,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code = DEFAULT,
        offset: Length | Auto | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        evade: bool | Code = DEFAULT,
        background: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to add a line over.
            stroke: How to stroke the line. The default is `auto`.
            offset: The position of the line relative to the baseline. Read from the font tables if
                `auto`. The default is `auto`.
            extent: The amount by which to extend the line beyond (or within if negative) the
                content. The default is `0pt`.
            evade: Whether the line skips sections in which it would collide with the glyphs. The
                default is `true`.
            background: Whether the line is placed behind the content it overlines. The default is
                `false`.
        """
        Element.__init__(
            self,
            call(
                "overline",
                [as_body(body)],
                {
                    "stroke": stroke,
                    "offset": offset,
                    "extent": extent,
                    "evade": evade,
                    "background": background,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code = DEFAULT,
        offset: Length | Auto | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        evade: bool | Code = DEFAULT,
        background: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "overline",
            [],
            {
                "stroke": stroke,
                "offset": offset,
                "extent": extent,
                "evade": evade,
                "background": background,
            },
        )


class pad(Element):
    """Adds spacing around content."""

    typst_name: ClassVar[str] = "pad"

    def __init__(
        self,
        body: Body,
        *,
        left: Length | Ratio | Relative | Code = DEFAULT,
        top: Length | Ratio | Relative | Code = DEFAULT,
        right: Length | Ratio | Relative | Code = DEFAULT,
        bottom: Length | Ratio | Relative | Code = DEFAULT,
        x: Length | Ratio | Relative | Code = DEFAULT,
        y: Length | Ratio | Relative | Code = DEFAULT,
        rest: Length | Ratio | Relative | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to pad at the sides.
            left: The padding at the left side. The default is `0% + 0pt`.
            top: The padding at the top side. The default is `0% + 0pt`.
            right: The padding at the right side. The default is `0% + 0pt`.
            bottom: The padding at the bottom side. The default is `0% + 0pt`.
            x: A shorthand to set `left` and `right` to the same value. The default is `0% + 0pt`.
            y: A shorthand to set `top` and `bottom` to the same value. The default is `0% + 0pt`.
            rest: A shorthand to set all four sides to the same value. The default is `0% + 0pt`.
        """
        Element.__init__(
            self,
            call(
                "pad",
                [as_body(body)],
                {
                    "left": left,
                    "top": top,
                    "right": right,
                    "bottom": bottom,
                    "x": x,
                    "y": y,
                    "rest": rest,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        left: Length | Ratio | Relative | Code = DEFAULT,
        top: Length | Ratio | Relative | Code = DEFAULT,
        right: Length | Ratio | Relative | Code = DEFAULT,
        bottom: Length | Ratio | Relative | Code = DEFAULT,
        x: Length | Ratio | Relative | Code = DEFAULT,
        y: Length | Ratio | Relative | Code = DEFAULT,
        rest: Length | Ratio | Relative | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "pad",
            [],
            {
                "left": left,
                "top": top,
                "right": right,
                "bottom": bottom,
                "x": x,
                "y": y,
                "rest": rest,
            },
        )


class page(Element):
    """Layouts its child onto one or multiple pages."""

    typst_name: ClassVar[str] = "page"

    def __init__(
        self,
        body: Body = DEFAULT,
        *,
        paper: PagePaper | Code = DEFAULT,
        width: Length | Auto | Code = DEFAULT,
        height: Length | Auto | Code = DEFAULT,
        flipped: bool | Code = DEFAULT,
        margin: Length | Ratio | Relative | Auto | Mapping[str, Value] | Code = DEFAULT,
        bleed: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        binding: Alignment | Auto | Code = DEFAULT,
        columns: int | Code = DEFAULT,
        fill: Color | Auto | Code | None = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        number_align: Alignment | Code = DEFAULT,
        header: Body | Auto | None = DEFAULT,
        header_ascent: Length | Ratio | Relative | Code = DEFAULT,
        footer: Body | Auto | None = DEFAULT,
        footer_descent: Length | Ratio | Relative | Code = DEFAULT,
        background: Body | None = DEFAULT,
        foreground: Body | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The contents of the page(s). The default is `[]`.
            paper: A standard paper size to set width and height. The default is `"a4"`.
            width: The width of the final page, after any trims have been applied. The default is
                `595.28pt`.
            height: The height of the final page area, after any trims have been applied. The
                default is `841.89pt`.
            flipped: Whether the page is flipped into landscape orientation. The default is `false`.
            margin: The page's margins. The default is `auto`.
            bleed: The page's bleed margin. The default is `(:)`.
            binding: On which side the pages will be bound. The default is `auto`.
            columns: How many columns the page has. The default is `1`.
            fill: The page's background fill. The default is `auto`.
            numbering: How to number the pages. You can refer to the Page Setup Guide for
                customizing page numbers. The default is `none`.
            supplement: A supplement for the pages. The default is `auto`.
            number_align: The alignment of the page numbering. The default is `center + bottom`.
            header: The page's header. Fills the top margin of each page. The default is `auto`.
            header_ascent: The amount the header is raised into the top margin. Ratios are relative
                to the height of the top margin. The default is `30% + 0pt`.
            footer: The page's footer. Fills the bottom margin of each page. The default is `auto`.
            footer_descent: The amount the footer is lowered into the bottom margin. Ratios are
                relative to the height of the bottom margin. The default is `30% + 0pt`.
            background: Content in the page's background. The default is `none`.
            foreground: Content in the page's foreground. The default is `none`.
        """
        Element.__init__(
            self,
            call(
                "page",
                [as_body(body)],
                {
                    "paper": paper,
                    "width": width,
                    "height": height,
                    "flipped": flipped,
                    "margin": margin,
                    "bleed": bleed,
                    "binding": binding,
                    "columns": columns,
                    "fill": fill,
                    "numbering": numbering,
                    "supplement": as_body(supplement),
                    "number-align": number_align,
                    "header": as_body(header),
                    "header-ascent": header_ascent,
                    "footer": as_body(footer),
                    "footer-descent": footer_descent,
                    "background": as_body(background),
                    "foreground": as_body(foreground),
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        paper: PagePaper | Code = DEFAULT,
        width: Length | Auto | Code = DEFAULT,
        height: Length | Auto | Code = DEFAULT,
        flipped: bool | Code = DEFAULT,
        margin: Length | Ratio | Relative | Auto | Mapping[str, Value] | Code = DEFAULT,
        bleed: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        binding: Alignment | Auto | Code = DEFAULT,
        columns: int | Code = DEFAULT,
        fill: Color | Auto | Code | None = DEFAULT,
        numbering: str | Code | None = DEFAULT,
        supplement: Body | Auto | None = DEFAULT,
        number_align: Alignment | Code = DEFAULT,
        header: Body | Auto | None = DEFAULT,
        header_ascent: Length | Ratio | Relative | Code = DEFAULT,
        footer: Body | Auto | None = DEFAULT,
        footer_descent: Length | Ratio | Relative | Code = DEFAULT,
        background: Body | None = DEFAULT,
        foreground: Body | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "page",
            [],
            {
                "paper": paper,
                "width": width,
                "height": height,
                "flipped": flipped,
                "margin": margin,
                "bleed": bleed,
                "binding": binding,
                "columns": columns,
                "fill": fill,
                "numbering": numbering,
                "supplement": as_body(supplement),
                "number-align": number_align,
                "header": as_body(header),
                "header-ascent": header_ascent,
                "footer": as_body(footer),
                "footer-descent": footer_descent,
                "background": as_body(background),
                "foreground": as_body(foreground),
            },
        )


class pagebreak(Element):
    """A manual page break."""

    typst_name: ClassVar[str] = "pagebreak"

    def __init__(
        self, *, weak: bool | Code = DEFAULT, to: Literal["even", "odd"] | Code | None = DEFAULT
    ) -> None:
        """Make the element.

        Args:
            weak: If `true`, the page break is skipped if the current page is already empty. The
                default is `false`.
            to: If given, ensures that the next page will be an even/odd page, with an empty page in
                between if necessary. The default is `none`.
        """
        Element.__init__(self, call("pagebreak", [], {"weak": weak, "to": to}))

    @classmethod
    def set(
        cls, *, weak: bool | Code = DEFAULT, to: Literal["even", "odd"] | Code | None = DEFAULT
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("pagebreak", [], {"weak": weak, "to": to})


class par(Element):
    """A logical subdivison of textual content."""

    typst_name: ClassVar[str] = "par"

    class line(Element):
        """A paragraph line."""

        typst_name: ClassVar[str] = "par.line"

        def __init__(
            self,
            *,
            numbering: str | Code | None = DEFAULT,
            number_align: Alignment | Auto | Code = DEFAULT,
            number_margin: Alignment | Code = DEFAULT,
            number_clearance: Length | Auto | Code = DEFAULT,
            numbering_scope: Literal["document", "page"] | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                numbering: How to number each line. Accepts a numbering pattern or function taking a
                    single number. The default is `none`.
                number_align: The alignment of line numbers associated with each line. The default
                    is `auto`.
                number_margin: The margin at which line numbers appear. The default is `start`.
                number_clearance: The distance between line numbers and text. The default is `auto`.
                numbering_scope: Controls when to reset line numbering. The default is `"document"`.
            """
            Element.__init__(
                self,
                call(
                    "par.line",
                    [],
                    {
                        "numbering": numbering,
                        "number-align": number_align,
                        "number-margin": number_margin,
                        "number-clearance": number_clearance,
                        "numbering-scope": numbering_scope,
                    },
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            numbering: str | Code | None = DEFAULT,
            number_align: Alignment | Auto | Code = DEFAULT,
            number_margin: Alignment | Code = DEFAULT,
            number_clearance: Length | Auto | Code = DEFAULT,
            numbering_scope: Literal["document", "page"] | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "par.line",
                [],
                {
                    "numbering": numbering,
                    "number-align": number_align,
                    "number-margin": number_margin,
                    "number-clearance": number_clearance,
                    "numbering-scope": numbering_scope,
                },
            )

    def __init__(
        self,
        body: Body,
        *,
        leading: Length | Code = DEFAULT,
        spacing: Length | Code = DEFAULT,
        justify: bool | Code = DEFAULT,
        justification_limits: Mapping[str, Value] | Code = DEFAULT,
        linebreaks: Literal["simple", "optimized"] | Auto | Code = DEFAULT,
        first_line_indent: Length | Mapping[str, Value] | Code = DEFAULT,
        hanging_indent: Length | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The contents of the paragraph.
            leading: The spacing between lines. The default is `0.65em`.
            spacing: The spacing between paragraphs. The default is `1.2em`.
            justify: Whether to justify text in its line. The default is `false`.
            justification_limits: How much the spacing between words and characters may be adjusted
                during justification. The default is `( spacing: (min: 66.67% + 0pt, max: 150% +
                0pt), tracking: (min: 0pt, max: 0pt), )`.
            linebreaks: How to determine line breaks. The default is `auto`.
            first_line_indent: The indent the first line of a paragraph should have. The default is
                `(amount: 0pt, all: false)`.
            hanging_indent: The indent that all but the first line of a paragraph should have. The
                default is `0pt`.
        """
        Element.__init__(
            self,
            call(
                "par",
                [as_body(body)],
                {
                    "leading": leading,
                    "spacing": spacing,
                    "justify": justify,
                    "justification-limits": justification_limits,
                    "linebreaks": linebreaks,
                    "first-line-indent": first_line_indent,
                    "hanging-indent": hanging_indent,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        leading: Length | Code = DEFAULT,
        spacing: Length | Code = DEFAULT,
        justify: bool | Code = DEFAULT,
        justification_limits: Mapping[str, Value] | Code = DEFAULT,
        linebreaks: Literal["simple", "optimized"] | Auto | Code = DEFAULT,
        first_line_indent: Length | Mapping[str, Value] | Code = DEFAULT,
        hanging_indent: Length | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "par",
            [],
            {
                "leading": leading,
                "spacing": spacing,
                "justify": justify,
                "justification-limits": justification_limits,
                "linebreaks": linebreaks,
                "first-line-indent": first_line_indent,
                "hanging-indent": hanging_indent,
            },
        )


class parbreak(Element):
    """A paragraph break."""

    typst_name: ClassVar[str] = "parbreak"

    def __init__(self) -> None:
        """Make the element."""
        Element.__init__(self, call("parbreak", [], {}))


class place(Element):
    """Places content relatively to its parent container."""

    typst_name: ClassVar[str] = "place"

    class flush(Element):
        """Flush.

        Asks the layout algorithm to place pending floating elements before continuing with the
        content.
        """

        typst_name: ClassVar[str] = "place.flush"

        def __init__(self) -> None:
            """Make the element."""
            Element.__init__(self, call("place.flush", [], {}))

    def __init__(
        self,
        alignment: Alignment | Auto | Code,
        body: Body,
        *,
        scope: Literal["column", "parent"] | Code = DEFAULT,
        float: bool | Code = DEFAULT,
        clearance: Length | Code = DEFAULT,
        dx: Length | Ratio | Relative | Code = DEFAULT,
        dy: Length | Ratio | Relative | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            alignment: Relative to which position in the parent container to place the content.
            body: The content to place.
            scope: Relative to which containing scope something is placed. The default is
                `"column"`.
            float: Whether the placed element has floating layout. The default is `false`.
            clearance: The spacing between the placed element and other elements in a floating
                layout. The default is `1.5em`.
            dx: The horizontal displacement of the placed content. The default is `0% + 0pt`.
            dy: The vertical displacement of the placed content. The default is `0% + 0pt`.
        """
        Element.__init__(
            self,
            call(
                "place",
                [alignment, as_body(body)],
                {"scope": scope, "float": float, "clearance": clearance, "dx": dx, "dy": dy},
            ),
        )

    @classmethod
    def set(
        cls,
        alignment: Alignment | Auto | Code = DEFAULT,
        *,
        scope: Literal["column", "parent"] | Code = DEFAULT,
        float: bool | Code = DEFAULT,
        clearance: Length | Code = DEFAULT,
        dx: Length | Ratio | Relative | Code = DEFAULT,
        dy: Length | Ratio | Relative | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "place",
            [alignment],
            {"scope": scope, "float": float, "clearance": clearance, "dx": dx, "dy": dy},
        )


class polygon(Element):
    """A closed polygon."""

    typst_name: ClassVar[str] = "polygon"

    class regular(Content):
        """A regular polygon, defined by its size and number of vertices."""

        def __init__(
            self,
            *,
            fill: Color | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
            size: Length | Code = DEFAULT,
            vertices: int | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                fill: How to fill the polygon. See the general polygon's documentation for more
                    details.
                stroke: How to stroke the polygon. See the general polygon's documentation for more
                    details.
                size: The diameter of the circumcircle of the regular polygon. The default is `1em`.
                vertices: The number of vertices in the polygon. The default is `3`.
            """
            Content.__init__(
                self,
                call(
                    "polygon.regular",
                    [],
                    {"fill": fill, "stroke": stroke, "size": size, "vertices": vertices},
                ),
            )

    def __init__(
        self,
        *vertices: Sequence[Value] | Code,
        fill: Color | Code | None = DEFAULT,
        fill_rule: Literal["non-zero", "even-odd"] | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *vertices: The vertices of the polygon. Each point is specified as an array of two
                relative lengths.
            fill: How to fill the polygon. The default is `none`.
            fill_rule: The drawing rule used to fill the polygon. The default is `"non-zero"`.
            stroke: How to stroke the polygon. The default is `auto`.
        """
        Element.__init__(
            self,
            call("polygon", [*vertices], {"fill": fill, "fill-rule": fill_rule, "stroke": stroke}),
        )

    @classmethod
    def set(
        cls,
        *,
        fill: Color | Code | None = DEFAULT,
        fill_rule: Literal["non-zero", "even-odd"] | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("polygon", [], {"fill": fill, "fill-rule": fill_rule, "stroke": stroke})


class quote(Element):
    """Displays a quote alongside an optional attribution."""

    typst_name: ClassVar[str] = "quote"

    def __init__(
        self,
        body: Body,
        *,
        block: bool | Code = DEFAULT,
        quotes: bool | Auto | Code = DEFAULT,
        attribution: Body | Label | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The quote.
            block: Whether this is a block quote. The default is `false`.
            quotes: Whether double quotes should be added around this quote. The default is `auto`.
            attribution: The attribution of this quote, usually the author or source. Can be a label
                pointing to a bibliography entry or any content. By default only displayed for block
                quotes, but can be changed using a `show` rule. The default is `none`.
        """
        Element.__init__(
            self,
            call(
                "quote",
                [as_body(body)],
                {"block": block, "quotes": quotes, "attribution": as_body(attribution)},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        block: bool | Code = DEFAULT,
        quotes: bool | Auto | Code = DEFAULT,
        attribution: Body | Label | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "quote", [], {"block": block, "quotes": quotes, "attribution": as_body(attribution)}
        )


class raw(Element):
    """Raw text with optional syntax highlighting."""

    typst_name: ClassVar[str] = "raw"

    class line(Element):
        """A highlighted line of raw text."""

        typst_name: ClassVar[str] = "raw.line"

        def __init__(
            self, number: int | Code, count: int | Code, text: str | Code, body: Body
        ) -> None:
            """Make the element.

            Args:
                number: The line number of the raw line inside of the raw block, starts at 1.
                count: The total number of lines in the raw block.
                text: The line of raw text.
                body: The highlighted raw text.
            """
            Element.__init__(self, call("raw.line", [number, count, text, as_body(body)], {}))

    def __init__(
        self,
        text: str | Code,
        *,
        block: bool | Code = DEFAULT,
        lang: str | Code | None = DEFAULT,
        align: Alignment | Code = DEFAULT,
        syntaxes: PurePath | str | bytes | Sequence[Value] | Code = DEFAULT,
        theme: PurePath | str | bytes | Auto | Code | None = DEFAULT,
        tab_size: int | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            text: The raw text.
            block: Whether the raw text is displayed as a separate block. The default is `false`.
            lang: The language to interpret the raw text as for syntax highlighting. The default is
                `none`.
            align: The horizontal alignment that each line in a raw block should have. This option
                is ignored if this is not a raw block (if specified `block: false` or single
                backticks were used in markup mode). The default is `start`.
            syntaxes: Additional syntax definitions to load. The syntax definitions should be in the
                `sublime-syntax` file format. The default is `()`.
            theme: The theme to use for syntax highlighting. Themes should be in the `tmTheme` file
                format. The default is `auto`.
            tab_size: The size for a tab stop in spaces. A tab is replaced with enough spaces to
                align with the next multiple of the size. The default is `2`.
        """
        Element.__init__(
            self,
            call(
                "raw",
                [text],
                {
                    "block": block,
                    "lang": lang,
                    "align": align,
                    "syntaxes": syntaxes,
                    "theme": theme,
                    "tab-size": tab_size,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        block: bool | Code = DEFAULT,
        lang: str | Code | None = DEFAULT,
        align: Alignment | Code = DEFAULT,
        syntaxes: PurePath | str | bytes | Sequence[Value] | Code = DEFAULT,
        theme: PurePath | str | bytes | Auto | Code | None = DEFAULT,
        tab_size: int | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "raw",
            [],
            {
                "block": block,
                "lang": lang,
                "align": align,
                "syntaxes": syntaxes,
                "theme": theme,
                "tab-size": tab_size,
            },
        )


class rect(Element):
    """A rectangle with optional content."""

    typst_name: ClassVar[str] = "rect"

    def __init__(
        self,
        body: Body | None = DEFAULT,
        *,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to place into the rectangle. The default is `none`.
            width: The rectangle's width, relative to its parent container. The default is `auto`.
            height: The rectangle's height, relative to its parent container. The default is `auto`.
            fill: How to fill the rectangle. The default is `none`.
            stroke: How to stroke the rectangle. This can be. The default is `auto`.
            radius: How much to round the rectangle's corners, relative to the minimum of the width
                and height divided by two. This can be. The default is `(:)`.
            inset: How much to pad the rectangle's content. See the box's documentation for more
                details. The default is `0% + 5pt`.
            outset: How much to expand the rectangle's size without affecting the layout. See the
                box's documentation for more details. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "rect",
                [as_body(body)],
                {
                    "width": width,
                    "height": height,
                    "fill": fill,
                    "stroke": stroke,
                    "radius": radius,
                    "inset": inset,
                    "outset": outset,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "rect",
            [],
            {
                "width": width,
                "height": height,
                "fill": fill,
                "stroke": stroke,
                "radius": radius,
                "inset": inset,
                "outset": outset,
            },
        )


class ref(Element):
    """A reference to a label or bibliography."""

    typst_name: ClassVar[str] = "ref"

    def __init__(
        self,
        target: str | Label | Code,
        *,
        supplement: Body | Auto | None = DEFAULT,
        form: Literal["normal", "page"] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            target: The target label that should be referenced.
            supplement: A supplement for the reference. The default is `auto`.
            form: The kind of reference to produce. The default is `"normal"`.
        """
        Element.__init__(
            self, call("ref", [as_label(target)], {"supplement": as_body(supplement), "form": form})
        )

    @classmethod
    def set(
        cls,
        *,
        supplement: Body | Auto | None = DEFAULT,
        form: Literal["normal", "page"] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("ref", [], {"supplement": as_body(supplement), "form": form})


class repeat(Element):
    """Repeats content to the available space."""

    typst_name: ClassVar[str] = "repeat"

    def __init__(
        self, body: Body, *, gap: Length | Code = DEFAULT, justify: bool | Code = DEFAULT
    ) -> None:
        """Make the element.

        Args:
            body: The content to repeat.
            gap: The gap between each instance of the body. The default is `0pt`.
            justify: Whether to increase the gap between instances to completely fill the available
                space. The default is `true`.
        """
        Element.__init__(self, call("repeat", [as_body(body)], {"gap": gap, "justify": justify}))

    @classmethod
    def set(cls, *, gap: Length | Code = DEFAULT, justify: bool | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("repeat", [], {"gap": gap, "justify": justify})


class rotate(Element):
    """Rotates content without affecting layout."""

    typst_name: ClassVar[str] = "rotate"

    def __init__(
        self,
        angle: Angle | Code,
        body: Body,
        *,
        origin: Alignment | Code = DEFAULT,
        reflow: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            angle: The amount of rotation.
            body: The content to rotate.
            origin: The origin of the rotation. The default is `center + horizon`.
            reflow: Whether the rotation impacts the layout. The default is `false`.
        """
        Element.__init__(
            self, call("rotate", [angle, as_body(body)], {"origin": origin, "reflow": reflow})
        )

    @classmethod
    def set(
        cls,
        angle: Angle | Code = DEFAULT,
        *,
        origin: Alignment | Code = DEFAULT,
        reflow: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("rotate", [angle], {"origin": origin, "reflow": reflow})


class scale(Element):
    """Scales content without affecting layout."""

    typst_name: ClassVar[str] = "scale"

    def __init__(
        self,
        factor: Ratio | Length | Auto | Code,
        body: Body,
        *,
        x: Ratio | Length | Auto | Code = DEFAULT,
        y: Ratio | Length | Auto | Code = DEFAULT,
        origin: Alignment | Code = DEFAULT,
        reflow: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            factor: The scaling factor for both axes, as a positional argument. This is just an
                optional shorthand notation for setting `x` and `y` to the same value.
            body: The content to scale.
            x: The horizontal scaling factor. The default is `100%`.
            y: The vertical scaling factor. The default is `100%`.
            origin: The origin of the transformation. The default is `center + horizon`.
            reflow: Whether the scaling impacts the layout. The default is `false`.
        """
        Element.__init__(
            self,
            call(
                "scale",
                [factor, as_body(body)],
                {"x": x, "y": y, "origin": origin, "reflow": reflow},
            ),
        )

    @classmethod
    def set(
        cls,
        factor: Ratio | Length | Auto | Code = DEFAULT,
        *,
        x: Ratio | Length | Auto | Code = DEFAULT,
        y: Ratio | Length | Auto | Code = DEFAULT,
        origin: Alignment | Code = DEFAULT,
        reflow: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("scale", [factor], {"x": x, "y": y, "origin": origin, "reflow": reflow})


class skew(Element):
    """Skews content."""

    typst_name: ClassVar[str] = "skew"

    def __init__(
        self,
        body: Body,
        *,
        ax: Angle | Code = DEFAULT,
        ay: Angle | Code = DEFAULT,
        origin: Alignment | Code = DEFAULT,
        reflow: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to skew.
            ax: The horizontal skewing angle. The default is `0deg`.
            ay: The vertical skewing angle. The default is `0deg`.
            origin: The origin of the skew transformation. The default is `center + horizon`.
            reflow: Whether the skew transformation impacts the layout. The default is `false`.
        """
        Element.__init__(
            self,
            call("skew", [as_body(body)], {"ax": ax, "ay": ay, "origin": origin, "reflow": reflow}),
        )

    @classmethod
    def set(
        cls,
        *,
        ax: Angle | Code = DEFAULT,
        ay: Angle | Code = DEFAULT,
        origin: Alignment | Code = DEFAULT,
        reflow: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("skew", [], {"ax": ax, "ay": ay, "origin": origin, "reflow": reflow})


class smallcaps(Element):
    """Displays text in small capitals."""

    typst_name: ClassVar[str] = "smallcaps"

    def __init__(self, body: Body, *, all: bool | Code = DEFAULT) -> None:
        """Make the element.

        Args:
            body: The content to display in small capitals.
            all: Whether to turn uppercase letters into small capitals as well. The default is
                `false`.
        """
        Element.__init__(self, call("smallcaps", [as_body(body)], {"all": all}))

    @classmethod
    def set(cls, *, all: bool | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("smallcaps", [], {"all": all})


class smartquote(Element):
    """A language-aware quote that reacts to its context."""

    typst_name: ClassVar[str] = "smartquote"

    def __init__(
        self,
        *,
        double: bool | Code = DEFAULT,
        enabled: bool | Code = DEFAULT,
        alternative: bool | Code = DEFAULT,
        quotes: Mapping[str, Value] | Sequence[Value] | str | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            double: Whether this should be a double quote. The default is `true`.
            enabled: Whether smart quotes are enabled. The default is `true`.
            alternative: Whether to use alternative quotes. The default is `false`.
            quotes: The quotes to use. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "smartquote",
                [],
                {
                    "double": double,
                    "enabled": enabled,
                    "alternative": alternative,
                    "quotes": quotes,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        double: bool | Code = DEFAULT,
        enabled: bool | Code = DEFAULT,
        alternative: bool | Code = DEFAULT,
        quotes: Mapping[str, Value] | Sequence[Value] | str | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "smartquote",
            [],
            {"double": double, "enabled": enabled, "alternative": alternative, "quotes": quotes},
        )


class square(Element):
    """A square with optional content."""

    typst_name: ClassVar[str] = "square"

    def __init__(
        self,
        body: Body | None = DEFAULT,
        *,
        size: Length | Auto | Code = DEFAULT,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to place into the square. The square expands to fit this content,
                keeping the 1-1 aspect ratio. The default is `none`.
            size: The square's side length. This is mutually exclusive with `width` and `height`.
                The default is `auto`.
            width: The square's width. This is mutually exclusive with `size` and `height`. The
                default is `auto`.
            height: The square's height. This is mutually exclusive with `size` and `width`. The
                default is `auto`.
            fill: How to fill the square. See the rectangle's documentation for more details. The
                default is `none`.
            stroke: How to stroke the square. See the rectangle's documentation for more details.
                The default is `auto`.
            radius: How much to round the square's corners. See the rectangle's documentation for
                more details. The default is `(:)`.
            inset: How much to pad the square's content. See the box's documentation for more
                details. The default is `0% + 5pt`.
            outset: How much to expand the square's size without affecting the layout. See the box's
                documentation for more details. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "square",
                [as_body(body)],
                {
                    "size": size,
                    "width": width,
                    "height": height,
                    "fill": fill,
                    "stroke": stroke,
                    "radius": radius,
                    "inset": inset,
                    "outset": outset,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        size: Length | Auto | Code = DEFAULT,
        width: Length | Ratio | Relative | Auto | Code = DEFAULT,
        height: Auto | Length | Ratio | Relative | Fraction | Code = DEFAULT,
        fill: Color | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code | None = DEFAULT,
        radius: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
        outset: Length | Ratio | Relative | Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "square",
            [],
            {
                "size": size,
                "width": width,
                "height": height,
                "fill": fill,
                "stroke": stroke,
                "radius": radius,
                "inset": inset,
                "outset": outset,
            },
        )


class stack(Element):
    """Arranges content and spacing horizontally or vertically."""

    typst_name: ClassVar[str] = "stack"

    def __init__(
        self,
        *children: Length | Ratio | Relative | Fraction | Item,
        dir: Direction | Code = DEFAULT,
        spacing: Length | Ratio | Relative | Fraction | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *children: The children to stack along the axis.
            dir: The direction along which the items are stacked. Possible values are. The default
                is `ttb`.
            spacing: Spacing to insert between items where no explicit spacing was provided. The
                default is `none`.
        """
        Element.__init__(
            self, call("stack", [*as_items("stack", children)], {"dir": dir, "spacing": spacing})
        )

    @classmethod
    def set(
        cls,
        *,
        dir: Direction | Code = DEFAULT,
        spacing: Length | Ratio | Relative | Fraction | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("stack", [], {"dir": dir, "spacing": spacing})


class strike(Element):
    """Strikes through text."""

    typst_name: ClassVar[str] = "strike"

    def __init__(
        self,
        body: Body,
        *,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code = DEFAULT,
        offset: Length | Auto | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        background: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to strike through.
            stroke: How to stroke the line. The default is `auto`.
            offset: The position of the line relative to the baseline. Read from the font tables if
                `auto`. The default is `auto`.
            extent: The amount by which to extend the line beyond (or within if negative) the
                content. The default is `0pt`.
            background: Whether the line is placed behind the content. The default is `false`.
        """
        Element.__init__(
            self,
            call(
                "strike",
                [as_body(body)],
                {"stroke": stroke, "offset": offset, "extent": extent, "background": background},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code = DEFAULT,
        offset: Length | Auto | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        background: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "strike",
            [],
            {"stroke": stroke, "offset": offset, "extent": extent, "background": background},
        )


class strong(Element):
    """Strongly emphasizes content by increasing the font weight."""

    typst_name: ClassVar[str] = "strong"

    def __init__(self, body: Body, *, delta: int | Code = DEFAULT) -> None:
        """Make the element.

        Args:
            body: The content to strongly emphasize.
            delta: The delta to apply on the font weight. The default is `300`.
        """
        Element.__init__(self, call("strong", [as_body(body)], {"delta": delta}))

    @classmethod
    def set(cls, *, delta: int | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("strong", [], {"delta": delta})


class sub(Element):
    """Renders text in subscript."""

    typst_name: ClassVar[str] = "sub"

    def __init__(
        self,
        body: Body,
        *,
        typographic: bool | Code = DEFAULT,
        baseline: Length | Auto | Code = DEFAULT,
        size: Length | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The text to display in subscript.
            typographic: Whether to use subscript glyphs from the font if available. The default is
                `true`.
            baseline: The downward baseline shift for synthesized subscripts. The default is `auto`.
            size: The font size for synthesized subscripts. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "sub",
                [as_body(body)],
                {"typographic": typographic, "baseline": baseline, "size": size},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        typographic: bool | Code = DEFAULT,
        baseline: Length | Auto | Code = DEFAULT,
        size: Length | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("sub", [], {"typographic": typographic, "baseline": baseline, "size": size})


class super(Element):
    """Renders text in superscript."""

    typst_name: ClassVar[str] = "super"

    def __init__(
        self,
        body: Body,
        *,
        typographic: bool | Code = DEFAULT,
        baseline: Length | Auto | Code = DEFAULT,
        size: Length | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The text to display in superscript.
            typographic: Whether to use superscript glyphs from the font if available. The default
                is `true`.
            baseline: The downward baseline shift for synthesized superscripts. The default is
                `auto`.
            size: The font size for synthesized superscripts. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "super",
                [as_body(body)],
                {"typographic": typographic, "baseline": baseline, "size": size},
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        typographic: bool | Code = DEFAULT,
        baseline: Length | Auto | Code = DEFAULT,
        size: Length | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "super", [], {"typographic": typographic, "baseline": baseline, "size": size}
        )


class table(Element):
    """A table of items."""

    typst_name: ClassVar[str] = "table"

    class cell(Element):
        """A cell in the table.

        Use this to position a cell manually or to apply styling. To do the latter, you can either
        use the function to override the properties for a particular cell, or use it in show rules
        to apply certain styles to multiple cells at once.
        """

        typst_name: ClassVar[str] = "table.cell"

        def __init__(
            self,
            body: Body,
            *,
            x: int | Auto | Code = DEFAULT,
            y: int | Auto | Code = DEFAULT,
            colspan: int | Code = DEFAULT,
            rowspan: int | Code = DEFAULT,
            inset: Length | Ratio | Relative | Mapping[str, Value] | Auto | Code = DEFAULT,
            align: Alignment | Auto | Code = DEFAULT,
            fill: Color | Auto | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            breakable: bool | Auto | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                body: The cell's body.
                x: The cell's column (zero-indexed). Functions identically to the `x` field in cell.
                    The default is `auto`.
                y: The cell's row (zero-indexed). Functions identically to the `y` field in cell.
                    The default is `auto`.
                colspan: The amount of columns spanned by this cell. The default is `1`.
                rowspan: The amount of rows spanned by this cell. The default is `1`.
                inset: The cell's inset override. The default is `auto`.
                align: The cell's alignment override. The default is `auto`.
                fill: The cell's fill override. The default is `auto`.
                stroke: The cell's stroke override. The default is `(:)`.
                breakable: Whether rows spanned by this cell can be placed in different pages. When
                    equal to `auto`, a cell spanning only fixed-size rows is unbreakable, while a
                    cell spanning at least one `auto`-sized row is breakable. The default is `auto`.
            """
            Element.__init__(
                self,
                call(
                    "table.cell",
                    [as_body(body)],
                    {
                        "x": x,
                        "y": y,
                        "colspan": colspan,
                        "rowspan": rowspan,
                        "inset": inset,
                        "align": align,
                        "fill": fill,
                        "stroke": stroke,
                        "breakable": breakable,
                    },
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            x: int | Auto | Code = DEFAULT,
            y: int | Auto | Code = DEFAULT,
            colspan: int | Code = DEFAULT,
            rowspan: int | Code = DEFAULT,
            inset: Length | Ratio | Relative | Mapping[str, Value] | Auto | Code = DEFAULT,
            align: Alignment | Auto | Code = DEFAULT,
            fill: Color | Auto | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            breakable: bool | Auto | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "table.cell",
                [],
                {
                    "x": x,
                    "y": y,
                    "colspan": colspan,
                    "rowspan": rowspan,
                    "inset": inset,
                    "align": align,
                    "fill": fill,
                    "stroke": stroke,
                    "breakable": breakable,
                },
            )

    class hline(Element):
        """A horizontal line in the table."""

        typst_name: ClassVar[str] = "table.hline"

        def __init__(
            self,
            *,
            y: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                y: The row above which the horizontal line is placed (zero-indexed). Functions
                    identically to the `y` field in `grid.hline`. The default is `auto`.
                start: The column at which the horizontal line starts (zero-indexed, inclusive). The
                    default is `0`.
                end: The column before which the horizontal line ends (zero-indexed, exclusive). The
                    default is `none`.
                stroke: The line's stroke. The default is `1pt + black`.
                position: The position at which the line is placed, given its row (`y`) - either
                    `top` to draw above it or `bottom` to draw below it. The default is `top`.
            """
            Element.__init__(
                self,
                call(
                    "table.hline",
                    [],
                    {"y": y, "start": start, "end": end, "stroke": stroke, "position": position},
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            y: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "table.hline",
                [],
                {"y": y, "start": start, "end": end, "stroke": stroke, "position": position},
            )

    class vline(Element):
        """A vertical line in the table.

        See the docs for vline for more information regarding how to use this element's fields.
        """

        typst_name: ClassVar[str] = "table.vline"

        def __init__(
            self,
            *,
            x: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> None:
            """Make the element.

            Args:
                x: The column before which the vertical line is placed (zero-indexed). Functions
                    identically to the `x` field in vline. The default is `auto`.
                start: The row at which the vertical line starts (zero-indexed, inclusive). The
                    default is `0`.
                end: The row on top of which the vertical line ends (zero-indexed, exclusive). The
                    default is `none`.
                stroke: The line's stroke. The default is `1pt + black`.
                position: The position at which the line is placed, given its column (`x`) - either
                    `start` to draw before it or `end` to draw after it. The default is `start`.
            """
            Element.__init__(
                self,
                call(
                    "table.vline",
                    [],
                    {"x": x, "start": start, "end": end, "stroke": stroke, "position": position},
                ),
            )

        @classmethod
        def set(
            cls,
            *,
            x: int | Auto | Code = DEFAULT,
            start: int | Code = DEFAULT,
            end: int | Code | None = DEFAULT,
            stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
            position: Alignment | Code = DEFAULT,
        ) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule(
                "table.vline",
                [],
                {"x": x, "start": start, "end": end, "stroke": stroke, "position": position},
            )

    class header(Element):
        """A repeatable table header."""

        typst_name: ClassVar[str] = "table.header"

        def __init__(
            self, *children: Item, repeat: bool | Code = DEFAULT, level: int | Code = DEFAULT
        ) -> None:
            """Make the element.

            Args:
                *children: The cells and lines within the header.
                repeat: Whether this header should be repeated across pages. The default is `true`.
                level: The level of the header. Must not be zero. The default is `1`.
            """
            Element.__init__(
                self,
                call(
                    "table.header",
                    [*as_items("table.header", children)],
                    {"repeat": repeat, "level": level},
                ),
            )

        @classmethod
        def set(cls, *, repeat: bool | Code = DEFAULT, level: int | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("table.header", [], {"repeat": repeat, "level": level})

    class footer(Element):
        """A repeatable table footer."""

        typst_name: ClassVar[str] = "table.footer"

        def __init__(self, *children: Item, repeat: bool | Code = DEFAULT) -> None:
            """Make the element.

            Args:
                *children: The cells and lines within the footer.
                repeat: Whether this footer should be repeated across pages. The default is `true`.
            """
            Element.__init__(
                self,
                call("table.footer", [*as_items("table.footer", children)], {"repeat": repeat}),
            )

        @classmethod
        def set(cls, *, repeat: bool | Code = DEFAULT) -> Rule:
            """Change the defaults for the content that follows."""
            return set_rule("table.footer", [], {"repeat": repeat})

    def __init__(
        self,
        *children: Item,
        columns: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        rows: Auto | Length | Ratio | Relative | Fraction | int | Sequence[Value] | Code = DEFAULT,
        gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        column_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        row_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Sequence[Value] | Code = DEFAULT,
        align: Alignment | Auto | Sequence[Value] | Code = DEFAULT,
        fill: Color | Sequence[Value] | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Sequence[Value] | Code | None = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *children: The contents of the table cells, plus any extra table lines specified with
                the hline and vline elements.
            columns: The column sizes. See the grid documentation for more information on track
                sizing. The default is `()`.
            rows: The row sizes. See the grid documentation for more information on track sizing.
                The default is `()`.
            gutter: The gaps between rows and columns. This is a shorthand for setting
                `column-gutter` and `row-gutter` to the same value. See the grid documentation for
                more information on gutters. The default is `()`.
            column_gutter: The gaps between columns. Takes precedence over `gutter`. See the grid
                documentation for more information on gutters. The default is `()`.
            row_gutter: The gaps between rows. Takes precedence over `gutter`. See the grid
                documentation for more information on gutters. The default is `()`.
            inset: How much to pad the cells' content. The default is `0% + 5pt`.
            align: How to align the cells' content. The default is `auto`.
            fill: How to fill the cells. The default is `none`.
            stroke: How to stroke the cells. The default is `1pt + black`.
        """
        Element.__init__(
            self,
            call(
                "table",
                [*as_items("table", children)],
                {
                    "columns": columns,
                    "rows": rows,
                    "gutter": gutter,
                    "column-gutter": column_gutter,
                    "row-gutter": row_gutter,
                    "inset": inset,
                    "align": align,
                    "fill": fill,
                    "stroke": stroke,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        columns: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        rows: Auto | Length | Ratio | Relative | Fraction | int | Sequence[Value] | Code = DEFAULT,
        gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        column_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        row_gutter: Auto
        | Length
        | Ratio
        | Relative
        | Fraction
        | int
        | Sequence[Value]
        | Code = DEFAULT,
        inset: Length | Ratio | Relative | Mapping[str, Value] | Sequence[Value] | Code = DEFAULT,
        align: Alignment | Auto | Sequence[Value] | Code = DEFAULT,
        fill: Color | Sequence[Value] | Code | None = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Sequence[Value] | Code | None = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "table",
            [],
            {
                "columns": columns,
                "rows": rows,
                "gutter": gutter,
                "column-gutter": column_gutter,
                "row-gutter": row_gutter,
                "inset": inset,
                "align": align,
                "fill": fill,
                "stroke": stroke,
            },
        )


class terms(Element):
    """A list of terms and their descriptions."""

    typst_name: ClassVar[str] = "terms"

    class item(Element):
        """A term list item."""

        typst_name: ClassVar[str] = "terms.item"

        def __init__(self, term: Body, description: Body) -> None:
            """Make the element.

            Args:
                term: The term described by the list item.
                description: The description of the term.
            """
            Element.__init__(self, call("terms.item", [as_body(term), as_body(description)], {}))

    def __init__(
        self,
        *children: tuple[Body, Body] | Item,
        tight: bool | Code = DEFAULT,
        separator: Body = DEFAULT,
        indent: Length | Code = DEFAULT,
        hanging_indent: Length | Code = DEFAULT,
        spacing: Length | Auto | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            *children: The term list's children.
            tight: Defines the default spacing of the term list. If it is `false`, the items are
                spaced apart with paragraph spacing. If it is `true`, they use paragraph leading
                instead. This makes the list more compact, which can look better if the items are
                short. The default is `true`.
            separator: The separator between the item and the description. The default is `h(amount:
                0.6em, weak: true)`.
            indent: The indentation of each item. The default is `0pt`.
            hanging_indent: The hanging indent of the description. The default is `2em`.
            spacing: The spacing between the items of the term list. The default is `auto`.
        """
        Element.__init__(
            self,
            call(
                "terms",
                [*as_pairs(children)],
                {
                    "tight": tight,
                    "separator": as_body(separator),
                    "indent": indent,
                    "hanging-indent": hanging_indent,
                    "spacing": spacing,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        tight: bool | Code = DEFAULT,
        separator: Body = DEFAULT,
        indent: Length | Code = DEFAULT,
        hanging_indent: Length | Code = DEFAULT,
        spacing: Length | Auto | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "terms",
            [],
            {
                "tight": tight,
                "separator": as_body(separator),
                "indent": indent,
                "hanging-indent": hanging_indent,
                "spacing": spacing,
            },
        )


class text(Element):
    """Customizes the look and layout of text in a variety of ways."""

    typst_name: ClassVar[str] = "text"

    def __init__(
        self,
        body: Body = DEFAULT,
        *,
        font: str | Mapping[str, Value] | Sequence[Value] | Code = DEFAULT,
        fallback: bool | Code = DEFAULT,
        style: Literal["normal", "italic", "oblique"] | Code = DEFAULT,
        weight: Literal[
            "thin",
            "extralight",
            "light",
            "regular",
            "medium",
            "semibold",
            "bold",
            "extrabold",
            "black",
        ]
        | int
        | Code = DEFAULT,
        stretch: Ratio | Code = DEFAULT,
        size: Length | Code = DEFAULT,
        fill: Color | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        tracking: Length | Code = DEFAULT,
        spacing: Length | Ratio | Relative | Code = DEFAULT,
        cjk_latin_spacing: Auto | Code | None = DEFAULT,
        baseline: Length | Code = DEFAULT,
        overhang: bool | Code = DEFAULT,
        top_edge: Literal["ascender", "cap-height", "x-height", "baseline", "bounds"]
        | Length
        | Code = DEFAULT,
        bottom_edge: Literal["baseline", "descender", "bounds"] | Length | Code = DEFAULT,
        lang: str | Code = DEFAULT,
        region: str | Code | None = DEFAULT,
        script: str | Auto | Code = DEFAULT,
        dir: Direction | Auto | Code = DEFAULT,
        hyphenate: bool | Auto | Code = DEFAULT,
        costs: Mapping[str, Value] | Code = DEFAULT,
        kerning: bool | Code = DEFAULT,
        alternates: bool | int | Code = DEFAULT,
        stylistic_set: int | Sequence[Value] | Code | None = DEFAULT,
        ligatures: bool | Code = DEFAULT,
        discretionary_ligatures: bool | Code = DEFAULT,
        historical_ligatures: bool | Code = DEFAULT,
        number_type: Literal["lining", "old-style"] | Auto | Code = DEFAULT,
        number_width: Literal["proportional", "tabular"] | Auto | Code = DEFAULT,
        slashed_zero: bool | Code = DEFAULT,
        fractions: bool | Code = DEFAULT,
        features: Sequence[Value] | Mapping[str, Value] | Code = DEFAULT,
        variations: Mapping[str, Value] | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: Content in which all text is styled according to the other arguments. The default
                is `[]`.
            font: A font family descriptor or priority list of font family descriptors. The default
                is `"libertinus serif"`.
            fallback: Whether to allow last resort font fallback when the primary font list contains
                no match. This lets Typst search through all available fonts for the most similar
                one that has the necessary glyphs. The default is `true`.
            style: The desired font style. The default is `"normal"`.
            weight: The desired thickness of the font's glyphs. Accepts an integer between `100` and
                `900` or one of the predefined weight names. When the desired weight is not
                available, Typst selects the font from the family that is closest in weight. The
                default is `"regular"`.
            stretch: The desired width of the glyphs. Accepts a ratio between `50%` and `200%`. When
                the desired width is not available, Typst selects the font from the family that is
                closest in stretch. This will only stretch the text if a condensed or expanded
                version of the font is available. The default is `100%`.
            size: The size of the glyphs. This value forms the basis of the `em` unit: `1em` is
                equivalent to the font size. The default is `11pt`.
            fill: The glyph fill paint. The default is `luma(0%)`.
            stroke: How to stroke the text. The default is `none`.
            tracking: The amount of space that should be added between characters. The default is
                `0pt`.
            spacing: The amount of space between words. The default is `100% + 0pt`.
            cjk_latin_spacing: Whether to automatically insert spacing between CJK and Latin
                characters. The default is `auto`.
            baseline: An amount to shift the text baseline by. The default is `0pt`.
            overhang: Whether certain glyphs can hang over into the margin in justified text. This
                can make justification visually more pleasing. The default is `true`.
            top_edge: The top end of the conceptual frame around the text used for layout and
                positioning. This affects the size of containers that hold text. The default is
                `"cap-height"`.
            bottom_edge: The bottom end of the conceptual frame around the text used for layout and
                positioning. This affects the size of containers that hold text. The default is
                `"baseline"`.
            lang: An ISO 639-1/2/3 language code. The default is `"en"`.
            region: An ISO 3166-1 alpha-2 region code. The default is `none`.
            script: The OpenType writing script. The default is `auto`.
            dir: The dominant direction for text and inline objects. Possible values are. The
                default is `auto`.
            hyphenate: Whether to hyphenate text to improve line breaking. When `auto`, text will be
                hyphenated if and only if justification is enabled. The default is `auto`.
            costs: The "cost" of various choices when laying out text. A higher cost means the
                layout engine will make the choice less often. Costs are specified as a ratio of the
                default cost, so `50%` will make text layout twice as eager to make a given choice,
                while `200%` will make it half as eager. The default is `( hyphenation: 100%, runt:
                100%, widow: 100%, orphan: 100%, )`.
            kerning: Whether to apply kerning. The default is `true`.
            alternates: Whether to apply stylistic alternates. The default is `0`.
            stylistic_set: Which stylistic sets to apply. Font designers can categorize alternative
                glyphs forms into stylistic sets. As this value is highly font-specific, you need to
                consult your font to know which sets are available. The default is `()`.
            ligatures: Whether standard ligatures are active. The default is `true`.
            discretionary_ligatures: Whether ligatures that should be used sparingly are active.
                Setting this to `true` enables the OpenType `dlig` font feature. The default is
                `false`.
            historical_ligatures: Whether historical ligatures are active. Setting this to `true`
                enables the OpenType `hlig` font feature. The default is `false`.
            number_type: Which kind of numbers / figures to select. When set to `auto`, the default
                numbers for the font are used. The default is `auto`.
            number_width: The width of numbers / figures. When set to `auto`, the default numbers
                for the font are used. The default is `auto`.
            slashed_zero: Whether to have a slash through the zero glyph. Setting this to `true`
                enables the OpenType `zero` font feature. The default is `false`.
            fractions: Whether to turn numbers into fractions. Setting this to `true` enables the
                OpenType `frac` font feature. The default is `false`.
            features: Raw OpenType features to apply. The default is `(:)`.
            variations: Raw OpenType font variations to apply. The default is `(:)`.
        """
        Element.__init__(
            self,
            call(
                "text",
                [as_body(body)],
                {
                    "font": font,
                    "fallback": fallback,
                    "style": style,
                    "weight": weight,
                    "stretch": stretch,
                    "size": size,
                    "fill": fill,
                    "stroke": stroke,
                    "tracking": tracking,
                    "spacing": spacing,
                    "cjk-latin-spacing": cjk_latin_spacing,
                    "baseline": baseline,
                    "overhang": overhang,
                    "top-edge": top_edge,
                    "bottom-edge": bottom_edge,
                    "lang": lang,
                    "region": region,
                    "script": script,
                    "dir": dir,
                    "hyphenate": hyphenate,
                    "costs": costs,
                    "kerning": kerning,
                    "alternates": alternates,
                    "stylistic-set": stylistic_set,
                    "ligatures": ligatures,
                    "discretionary-ligatures": discretionary_ligatures,
                    "historical-ligatures": historical_ligatures,
                    "number-type": number_type,
                    "number-width": number_width,
                    "slashed-zero": slashed_zero,
                    "fractions": fractions,
                    "features": features,
                    "variations": variations,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        font: str | Mapping[str, Value] | Sequence[Value] | Code = DEFAULT,
        fallback: bool | Code = DEFAULT,
        style: Literal["normal", "italic", "oblique"] | Code = DEFAULT,
        weight: Literal[
            "thin",
            "extralight",
            "light",
            "regular",
            "medium",
            "semibold",
            "bold",
            "extrabold",
            "black",
        ]
        | int
        | Code = DEFAULT,
        stretch: Ratio | Code = DEFAULT,
        size: Length | Code = DEFAULT,
        fill: Color | Code = DEFAULT,
        stroke: Length | Color | Mapping[str, Value] | Code | None = DEFAULT,
        tracking: Length | Code = DEFAULT,
        spacing: Length | Ratio | Relative | Code = DEFAULT,
        cjk_latin_spacing: Auto | Code | None = DEFAULT,
        baseline: Length | Code = DEFAULT,
        overhang: bool | Code = DEFAULT,
        top_edge: Literal["ascender", "cap-height", "x-height", "baseline", "bounds"]
        | Length
        | Code = DEFAULT,
        bottom_edge: Literal["baseline", "descender", "bounds"] | Length | Code = DEFAULT,
        lang: str | Code = DEFAULT,
        region: str | Code | None = DEFAULT,
        script: str | Auto | Code = DEFAULT,
        dir: Direction | Auto | Code = DEFAULT,
        hyphenate: bool | Auto | Code = DEFAULT,
        costs: Mapping[str, Value] | Code = DEFAULT,
        kerning: bool | Code = DEFAULT,
        alternates: bool | int | Code = DEFAULT,
        stylistic_set: int | Sequence[Value] | Code | None = DEFAULT,
        ligatures: bool | Code = DEFAULT,
        discretionary_ligatures: bool | Code = DEFAULT,
        historical_ligatures: bool | Code = DEFAULT,
        number_type: Literal["lining", "old-style"] | Auto | Code = DEFAULT,
        number_width: Literal["proportional", "tabular"] | Auto | Code = DEFAULT,
        slashed_zero: bool | Code = DEFAULT,
        fractions: bool | Code = DEFAULT,
        features: Sequence[Value] | Mapping[str, Value] | Code = DEFAULT,
        variations: Mapping[str, Value] | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "text",
            [],
            {
                "font": font,
                "fallback": fallback,
                "style": style,
                "weight": weight,
                "stretch": stretch,
                "size": size,
                "fill": fill,
                "stroke": stroke,
                "tracking": tracking,
                "spacing": spacing,
                "cjk-latin-spacing": cjk_latin_spacing,
                "baseline": baseline,
                "overhang": overhang,
                "top-edge": top_edge,
                "bottom-edge": bottom_edge,
                "lang": lang,
                "region": region,
                "script": script,
                "dir": dir,
                "hyphenate": hyphenate,
                "costs": costs,
                "kerning": kerning,
                "alternates": alternates,
                "stylistic-set": stylistic_set,
                "ligatures": ligatures,
                "discretionary-ligatures": discretionary_ligatures,
                "historical-ligatures": historical_ligatures,
                "number-type": number_type,
                "number-width": number_width,
                "slashed-zero": slashed_zero,
                "fractions": fractions,
                "features": features,
                "variations": variations,
            },
        )


class title(Element):
    """A document title."""

    typst_name: ClassVar[str] = "title"

    def __init__(self, body: Body | Auto = DEFAULT) -> None:
        """Make the element.

        Args:
            body: The content of the title. The default is `auto`.
        """
        Element.__init__(self, call("title", [as_body(body)], {}))


class underline(Element):
    """Underlines text."""

    typst_name: ClassVar[str] = "underline"

    def __init__(
        self,
        body: Body,
        *,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code = DEFAULT,
        offset: Length | Auto | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        evade: bool | Code = DEFAULT,
        background: bool | Code = DEFAULT,
    ) -> None:
        """Make the element.

        Args:
            body: The content to underline.
            stroke: How to stroke the line. The default is `auto`.
            offset: The position of the line relative to the baseline, read from the font tables if
                `auto`. The default is `auto`.
            extent: The amount by which to extend the line beyond (or within if negative) the
                content. The default is `0pt`.
            evade: Whether the line skips sections in which it would collide with the glyphs. The
                default is `true`.
            background: Whether the line is placed behind the content it underlines. The default is
                `false`.
        """
        Element.__init__(
            self,
            call(
                "underline",
                [as_body(body)],
                {
                    "stroke": stroke,
                    "offset": offset,
                    "extent": extent,
                    "evade": evade,
                    "background": background,
                },
            ),
        )

    @classmethod
    def set(
        cls,
        *,
        stroke: Length | Color | Mapping[str, Value] | Auto | Code = DEFAULT,
        offset: Length | Auto | Code = DEFAULT,
        extent: Length | Code = DEFAULT,
        evade: bool | Code = DEFAULT,
        background: bool | Code = DEFAULT,
    ) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule(
            "underline",
            [],
            {
                "stroke": stroke,
                "offset": offset,
                "extent": extent,
                "evade": evade,
                "background": background,
            },
        )


class upper(Content):
    """Converts a string or content to uppercase."""

    def __init__(self, text: Body) -> None:
        """Make the element.

        Args:
            text: The text to convert to uppercase.
        """
        Content.__init__(self, call("upper", [as_body(text)], {}))


class v(Element):
    """Inserts vertical spacing into a flow of blocks."""

    typst_name: ClassVar[str] = "v"

    def __init__(
        self, amount: Length | Ratio | Relative | Fraction | Code, *, weak: bool | Code = DEFAULT
    ) -> None:
        """Make the element.

        Args:
            amount: How much spacing to insert.
            weak: If `true`, the spacing collapses at the start or end of a flow. Moreover, from
                multiple adjacent weak spacings all but the largest one collapse. Weak spacings will
                always collapse adjacent paragraph spacing, even if the paragraph spacing is larger.
                The default is `false`.
        """
        Element.__init__(self, call("v", [amount], {"weak": weak}))

    @classmethod
    def set(cls, *, weak: bool | Code = DEFAULT) -> Rule:
        """Change the defaults for the content that follows."""
        return set_rule("v", [], {"weak": weak})
