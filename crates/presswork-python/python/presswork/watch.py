"""Keep what each line of a test measures.

The application shows these values at the end of the lines. So an author sees the size of a
space before the test has the correct number. Python calls this module before each line of the
test function, and nothing in the test changes.
"""

import ast
import inspect
import sys
from contextlib import contextmanager
from functools import lru_cache
from types import FunctionType
from typing import TYPE_CHECKING, Literal, NotRequired, TypedDict, cast, final

from presswork.explain import measured, result
from presswork.layout import Label, Line, Paragraph

if TYPE_CHECKING:
    from collections.abc import Callable, Generator
    from pathlib import Path
    from types import CodeType, FrameType

    from presswork.explain import Finding, Scope

_TOOLS = (4, 3)
"""Numbers that debuggers and coverage programs do not use."""
_MOST_TIMES = 20_000
_MOST_WORDS = 3
_DIGITS = 1


class Measured(TypedDict):
    """The value of one line. A line in a loop can have different values."""

    line: int
    kind: Literal["number", "words", "page"]
    least: NotRequired[float]
    most: NotRequired[float]
    digits: NotRequired[int]
    unit: NotRequired[Literal["mm", "pt"]]
    words: NotRequired[list[str]]


@final
class _Watch:
    """The values of the lines of one test function."""

    def __init__(self, function: ast.FunctionDef) -> None:
        """Find the lines that can have a value."""
        self.values: dict[int, Measured] = {}
        # Python can start a long statement at any of its lines.
        self._asserts = {
            line: node
            for node in ast.walk(function)
            if isinstance(node, ast.Assert)
            for line in range(node.lineno, _end(node) + 1)
        }
        self._results = [node for node in function.body if isinstance(node, ast.Assign)]
        self._times = dict.fromkeys(self._asserts, 0)
        self._is_complete = False

    def before_line(self, _code: CodeType, line: int) -> object:
        """Measure an assertion immediately before Python examines it."""
        statement = self._asserts.get(line)
        if statement is None:
            return sys.monitoring.DISABLE
        self._times[line] += 1
        end = _end(statement)
        if self._times[line] > _MOST_TIMES:
            # The values of only a part of a loop are not correct.
            _ = self.values.pop(end, None)
            return sys.monitoring.DISABLE
        found = measured(_caller(), statement)
        if found is not None:
            self._keep(end, found)
        return None

    def at_return(self, *_: object) -> None:
        """Measure the names when the test is complete."""
        self.at_end(_caller())

    def at_end(self, frame: FrameType) -> None:
        """Measure the names that the test gave to parts of the document."""
        if self._is_complete:
            return
        self._is_complete = True
        scope = frame.f_locals
        for statement in self._results:
            match statement.targets:
                case [ast.Name(id=name)] if name in scope:
                    self._keep_result(_end(statement), statement.value, name, scope)
                case _:
                    pass

    def _keep_result(self, line: int, node: ast.expr, name: str, scope: Scope) -> None:
        value = scope[name]
        if isinstance(value, Line | Label):
            self.values[line] = {"line": line, "kind": "page", "words": [value.page.label]}
        elif isinstance(value, Paragraph):
            self.values[line] = {"line": line, "kind": "page", "words": [value.pages[0].label]}
        elif (found := result(node, value, scope)) is not None:
            self._keep(line, found)

    def _keep(self, line: int, found: Finding) -> None:
        value, known = found["value"], self.values.get(line)
        if isinstance(value, str):
            words = [] if known is None else known.get("words", [])
            words = words if value in words else [*words, value]
            self.values[line] = {
                "line": line,
                "kind": "page" if found["measure"] == "page" else "words",
                "words": words[: _MOST_WORDS + 1],
            }
            return
        new: Measured = {
            "line": line,
            "kind": "number",
            "least": min(value, value if known is None else known.get("least", value)),
            "most": max(value, value if known is None else known.get("most", value)),
            "digits": 0 if isinstance(value, int) else _DIGITS,
        }
        if (unit := found.get("unit")) is not None:
            new["unit"] = unit
        self.values[line] = new


def _end(node: ast.stmt) -> int:
    return node.end_lineno or node.lineno


def _caller() -> FrameType:
    """Give the frame of the test. The frames of this module are above it."""
    frame = inspect.currentframe()
    while frame is not None and frame.f_code.co_filename == __file__:
        frame = frame.f_back
    if frame is None:
        message = "The test has no frame."
        raise RuntimeError(message)
    return frame


@contextmanager
def watched(function: Callable[..., object], file: Path, values: list[Measured]) -> Generator[None]:
    """Measure the lines of a test function while it runs, and add the values at its end."""
    test = cast("object", inspect.unwrap(function))
    code = test.__code__ if isinstance(test, FunctionType) else None
    node = None if code is None else _function(file, code)
    tool = next((tool for tool in _TOOLS if sys.monitoring.get_tool(tool) is None), None)
    if code is None or node is None or tool is None:
        yield
        return
    watch = _Watch(node)
    events = sys.monitoring.events
    sys.monitoring.use_tool_id(tool, "presswork")
    try:
        _ = sys.monitoring.register_callback(tool, events.LINE, watch.before_line)
        _ = sys.monitoring.register_callback(tool, events.PY_RETURN, watch.at_return)
        sys.monitoring.set_local_events(tool, code, events.LINE | events.PY_RETURN)
        # A line that was off for the last test with this function is on again.
        sys.monitoring.restart_events()
        yield
    except BaseException as error:
        trace = error.__traceback__
        while trace is not None and trace.tb_frame.f_code is not code:
            trace = trace.tb_next
        if trace is not None:
            watch.at_end(trace.tb_frame)
        raise
    finally:
        sys.monitoring.set_local_events(tool, code, 0)
        sys.monitoring.free_tool_id(tool)
        values += [watch.values[line] for line in sorted(watch.values)]


@lru_cache
def _functions(file: Path) -> list[ast.FunctionDef]:
    tree = ast.parse(file.read_text(encoding="utf-8"))
    return [node for node in ast.walk(tree) if isinstance(node, ast.FunctionDef)]


def _function(file: Path, code: CodeType) -> ast.FunctionDef | None:
    """Give the function with this code. Its first line can be a decorator."""
    for node in _functions(file):
        start = min([node.lineno, *(decorator.lineno for decorator in node.decorator_list)])
        if node.name == code.co_name and start == code.co_firstlineno:
            return node
    return None
