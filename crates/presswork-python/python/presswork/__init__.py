"""Tests of the pages that Presswork makes."""

from importlib import import_module
from typing import TYPE_CHECKING, cast

from presswork import typst
from presswork.engine import TypstError
from presswork.layout import MM, Layout, Line, NotFoundError, Page, Paragraph
from presswork.package import Package

if TYPE_CHECKING:
    from presswork.plugin import Recorded, Typeset, about

_OF_PLUGIN = frozenset({"Recorded", "Typeset", "about"})


def __getattr__(name: str) -> object:
    """Give the names that need pytest. A cover script runs in a project without pytest."""
    if name in _OF_PLUGIN:
        return cast("object", getattr(import_module("presswork.plugin"), name))
    message = f"module {__name__!r} has no attribute {name!r}"
    raise AttributeError(message)


__all__ = [
    "MM",
    "Layout",
    "Line",
    "NotFoundError",
    "Package",
    "Page",
    "Paragraph",
    "Recorded",
    "Typeset",
    "TypstError",
    "about",
    "typst",
]
