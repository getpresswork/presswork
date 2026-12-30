"""The pytest plugin of Presswork."""

import ast
import dataclasses
import json
import os
import re
import tempfile
import textwrap
import time
import traceback
from pathlib import Path
from typing import TYPE_CHECKING, Protocol, cast, final

import pytest

from presswork.engine import Engine, EngineError
from presswork.explain import Explanation, explain, in_words
from presswork.records import Records, Value, moves
from presswork.values import NEAR, Content, Length
from presswork.watch import watched

if TYPE_CHECKING:
    from collections.abc import Callable, Generator, Iterator

    from presswork.facts import Request
    from presswork.layout import Layout
    from presswork.package import Package
    from presswork.watch import Measured

EVENTS = "PRESSWORK_TEST_EVENTS"
ENGINE = pytest.StashKey[Engine]()
DIFFERS = ("presswork", "differs")
EXPLANATION = "What the test measured"
VALUES = "The values of the lines"
CHANGED = "These measurements changed:"
STANDARD_ERROR = 2
# The name of an error of this package does not help a person.
_OWN_ERROR = re.compile(r"\Apresswork\.\w+\.\w+:\s*")
ONLY_FOR_THE_PERSON = 0o700


class Typeset(Protocol):
    """The type of the fixture `typeset`."""

    def __call__(
        self,
        *parts: str | Content,
        file: str | Path | None = None,
        inputs: dict[str, str] | None = None,
        check: bool = True,
    ) -> Layout:
        """Typeset a document and give its pages.

        Args:
            *parts: The parts of the document, each on its own line. Use `+` for parts
                on one line, as in `"See " + ref("ink")`. A string is in the
                language of Typst, and it can have the indent of the test. Its relative
                paths start in the folder of the test. A path that starts with a slash
                starts in the project folder.
            file: The file with the document, and no parts.
            inputs: The values of `sys.inputs`.
            check: Stop the test if the document has an error.
        """
        ...


class Recorded(Protocol):
    """The type of the fixture `recorded`."""

    def __call__(self, name: str, value: Value) -> None:
        """Compare a measurement with the one of an earlier run.

        With the option `--record`, save it. A length can move 0.01 points.
        """
        ...


def pytest_addoption(parser: pytest.Parser) -> None:
    """Add the option that saves the measurements."""
    # This is the first call of pytest, and pytest then opens the empty device.
    replace_empty_device()
    if os.name == "nt":
        share_new_folders()
    parser.getgroup("presswork").addoption(
        "--record",
        action="store_true",
        help="Save the measurements of the tests as the correct ones.",
    )


def replace_empty_device() -> None:
    """Use an empty file, if Python cannot open the empty device.

    Some versions of Windows do not open this device in the sandbox.
    """
    try:
        with Path(os.devnull).open("r+b"):
            pass
    except OSError:
        empty, os.devnull = tempfile.mkstemp(prefix="empty-")
        os.close(empty)


def share_new_folders() -> None:
    """Give each new folder the permissions of the folder around it.

    On Windows, only the person can open a folder with the mode 0o700. The sandbox has
    an identity of its own, so it could not open its own temporary folder.
    """
    make = os.mkdir

    def mkdir(
        path: str | os.PathLike[str], mode: int = 0o777, *, dir_fd: int | None = None
    ) -> None:
        make(path, 0o777 if mode == ONLY_FOR_THE_PERSON else mode, dir_fd=dir_fd)

    os.mkdir = mkdir


def pytest_configure(config: pytest.Config) -> None:
    """Report the tests to the application, if it started them."""
    if os.environ.get(EVENTS):
        _ = config.pluginmanager.register(Events(), "presswork-events")


@pytest.fixture(scope="session")
def presswork_engine(pytestconfig: pytest.Config) -> Iterator[Engine]:
    """Keep one Presswork program open during the tests."""
    engine = Engine.from_environment()
    pytestconfig.stash[ENGINE] = engine
    yield engine
    engine.close()


@pytest.fixture
def typeset(presswork_engine: Engine, request: pytest.FixtureRequest) -> Typeset:
    """Typeset documents."""
    root = request.config.rootpath
    folder = request.path.parent

    def typeset(
        *parts: str | Content,
        file: str | Path | None = None,
        inputs: dict[str, str] | None = None,
        check: bool = True,
    ) -> Layout:
        main = folder / f"{request.path.stem}.typ" if file is None else _path(root, folder, file)
        asked: Request = {
            "root": str(root),
            "main": main.relative_to(root).as_posix(),
            "inputs": inputs or {},
        }
        if file is None:
            asked["text"] = "\n".join(_source(part) for part in parts)
        elif parts:
            message = "Give the parts of a document or a file, and not the two."
            raise TypeError(message)
        return presswork_engine.typeset(asked, check=check)

    return typeset


def _source(part: str | Content) -> str:
    return str(part) if isinstance(part, Content) else textwrap.dedent(part)


def _path(root: Path, folder: Path, file: str | Path) -> Path:
    name = Path(file).as_posix()
    path = root / name.lstrip("/") if name.startswith("/") else folder / name
    return Path(os.path.normpath(path))


@pytest.fixture(scope="session")
def book(presswork_engine: Engine, pytestconfig: pytest.Config) -> Layout:
    """Typeset the main file of the project."""
    return presswork_engine.typeset({"root": str(pytestconfig.rootpath)}, check=True)


@pytest.fixture(scope="session")
def package(presswork_engine: Engine, pytestconfig: pytest.Config) -> Package:
    """Use the functions of the package in the project folder."""
    return presswork_engine.package(str(pytestconfig.rootpath))


def about(length: float | Length, within: float = NEAR) -> object:
    """Compare a measurement with a length, and permit a small difference.

    An example is `line.left == about(mm(20))`.

    Args:
        length: The correct length. A number is in points.
        within: The largest permitted difference in points.
    """
    if isinstance(length, Length):
        length = length.measured()
    return cast("object", pytest.approx(length, abs=within))


@pytest.fixture
def recorded(request: pytest.FixtureRequest) -> Recorded:
    """Compare measurements with the ones of an earlier run."""
    records = Records(request.config.rootpath, request.path)
    node = cast("pytest.Item", request.node)
    test = node.nodeid.split("::", 1)[1]
    is_record = bool(request.config.getoption("--record"))

    def recorded(name: str, value: Value) -> None:
        __tracebackhide__ = True
        # A tuple becomes a list, as in the file.
        now = cast("Value", json.loads(json.dumps(value)))
        known = records.known(test)
        found = moves(name, known[name], now) if name in known else None
        if is_record:
            if found != []:
                records.write(test, name, now)
        elif found != []:
            node.user_properties.append(DIFFERS)
            message = f"{name} has no saved measurement."
            # The application has a button for this.
            if not os.environ.get(EVENTS):
                message += " The option --record saves it."
            pytest.fail("\n".join([CHANGED, *found]) if found else message, pytrace=False)

    return recorded


@final
class Events:
    """Writes a line of JSON for each test, for the application."""

    def __init__(self) -> None:
        """Copy the error output, because pytest captures it during the tests."""
        self._out = os.fdopen(os.dup(STANDARD_ERROR), "w", encoding="utf-8")
        self._start = time.monotonic()

    def _write(self, event: str, **facts: object) -> None:
        _ = self._out.write(json.dumps({"event": event, **facts}) + "\n")
        self._out.flush()

    def pytest_collection_finish(self, session: pytest.Session) -> None:
        """Report the names and the places of the tests."""
        root = session.config.rootpath
        tests: list[dict[str, object]] = []
        for item in session.items:
            path, line, _ = item.reportinfo()
            file = Path(os.path.relpath(path, root)).as_posix()
            tests.append({"id": item.nodeid, "file": file, "line": (line or 0) + 1})
        self._write("collected", tests=tests)

    def pytest_exception_interact(
        self,
        node: pytest.Item | pytest.Collector,
        call: pytest.CallInfo[object],
        report: pytest.CollectReport | pytest.TestReport,
    ) -> None:
        """Report a test file that Python cannot read."""
        if isinstance(report, pytest.CollectReport) and call.excinfo is not None:
            facts = _fault(call.excinfo.value, node.config.rootpath)
            self._write("problem", id=report.nodeid, **facts)

    def pytest_internalerror(self, excrepr: object) -> None:
        """Report a fault of pytest or of a plugin."""
        self._write("problem", id="pytest", message=str(excrepr))

    def pytest_runtest_logstart(self, nodeid: str) -> None:
        """Report which test runs now."""
        self._write("started", id=nodeid)

    @pytest.hookimpl(wrapper=True)
    def pytest_pyfunc_call(self, pyfuncitem: pytest.Function) -> Generator[None, object, object]:
        """Keep what each line of the test measures."""
        values: list[Measured] = []
        function = cast("Callable[..., object]", pyfuncitem.obj)
        try:
            with watched(function, pyfuncitem.path, values):
                return (yield)
        finally:
            pyfuncitem.user_properties.append((VALUES, json.dumps(values)))

    def pytest_runtest_logreport(self, report: pytest.TestReport) -> None:
        """Report the result of a test."""
        if report.when != "call" and report.outcome == "passed":
            return
        message, line = _failure(report)
        self._write(
            "finished",
            id=report.nodeid,
            outcome=report.outcome,
            seconds=round(report.duration, 3),
            message=message,
            line=line,
            differs=DIFFERS in report.user_properties,
            values=_property(report, VALUES) or [],
            **cast("dict[str, object]", _property(report, EXPLANATION) or {}),
        )

    def pytest_sessionfinish(self, exitstatus: int) -> None:
        """Report that all tests are complete."""
        seconds = round(time.monotonic() - self._start, 3)
        self._write("end", status=int(exitstatus), seconds=seconds)


def _fault(error: BaseException, root: Path) -> dict[str, object]:
    """Give the reason why Python cannot read a file, in one line, and its place."""
    # Pytest writes a long report into an error of its own.
    is_report = isinstance(error, pytest.Collector.CollectError)
    cause = error.__cause__ if is_report and error.__cause__ else error
    if isinstance(cause, SyntaxError) and cause.filename:
        return {"message": cause.msg, "file": _inside(root, cause.filename), "line": cause.lineno}
    reason = str(cause).strip().splitlines()
    words = [] if cause is error and is_report else [type(cause).__name__]
    facts: dict[str, object] = {"message": ": ".join(words + reason[:1])}
    for frame in reversed(traceback.extract_tb(cause.__traceback__)):
        if file := _inside(root, frame.filename):
            return {**facts, "file": file, "line": frame.lineno}
    return facts


def _inside(root: Path, file: str) -> str | None:
    """Give the path of a file of the project from its folder."""
    path = Path(file)
    return path.relative_to(root).as_posix() if path.is_relative_to(root) else None


@pytest.hookimpl(wrapper=True)
def pytest_runtest_makereport(
    item: pytest.Item, call: pytest.CallInfo[None]
) -> Generator[None, pytest.TestReport, pytest.TestReport]:
    """Explain a false assertion about the pages in words."""
    report = yield
    explanation = _explanation(item, call)
    if explanation is not None:
        report.sections.insert(0, (EXPLANATION, in_words(explanation.finding)))
        if os.environ.get(EVENTS):
            shown = {"finding": explanation.finding, "page": _picture(item.config, explanation)}
            report.user_properties.append((EXPLANATION, json.dumps(shown)))
    return report


def _picture(config: pytest.Config, explanation: Explanation) -> dict[str, object] | None:
    """Draw the page that the test measured, for the application."""
    engine, page = config.stash.get(ENGINE, None), explanation.page
    if engine is None or page is None:
        return None
    try:
        picture = engine.picture(page)
    except EngineError:
        return None
    marks = [dataclasses.asdict(mark) for mark in explanation.marks]
    size = {"width": page.width, "height": page.height}
    return {**size, "marks": marks, "picture": picture} if picture else None


def _explanation(item: pytest.Item, call: pytest.CallInfo[None]) -> Explanation | None:
    """Read the assertion that stopped a test again."""
    if call.excinfo is None or not call.excinfo.errisinstance(AssertionError):
        return None
    places = [entry for entry in call.excinfo.traceback if Path(entry.path) == item.path]
    if not places:
        return None
    line = places[-1].lineno + 1
    source = item.path.read_text(encoding="utf-8")
    for node in ast.walk(ast.parse(source)):
        if isinstance(node, ast.Assert) and node.lineno <= line <= (node.end_lineno or 0):
            return explain(places[-1].frame.raw, node)
    return None


def _property(report: pytest.TestReport, name: str) -> object:
    for other, value in report.user_properties:
        if other == name:
            return cast("object", json.loads(str(value)))
    return None


def _failure(report: pytest.TestReport) -> tuple[str, int | None]:
    """Give the reason of a result, and the line of the test that stopped it."""
    reason = report.longrepr
    if isinstance(reason, tuple):
        return reason[2], None
    if reason is None or isinstance(reason, str):
        return report.longreprtext, None
    crash = getattr(reason, "reprcrash", None)
    message = str(getattr(crash, "message", report.longreprtext))
    message = _OWN_ERROR.sub("", message)
    message = message.removeprefix("Failed: ").removeprefix("AssertionError: ")
    entries = cast(
        "list[object]", getattr(getattr(reason, "reprtraceback", None), "reprentries", [])
    )
    places = [getattr(entry, "reprfileloc", None) for entry in entries]
    file = report.nodeid.split("::", 1)[0]
    lines = [
        cast("int", getattr(place, "lineno", 0))
        for place in places
        if Path(str(getattr(place, "path", ""))).as_posix().endswith(file)
    ]
    return message, lines[-1] if lines else None
