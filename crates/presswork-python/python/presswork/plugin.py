"""The pytest plugin of Presswork."""

import json
import os
import time
from pathlib import Path
from typing import TYPE_CHECKING, Protocol, cast, final

import pytest

from presswork.engine import Engine
from presswork.records import Records, Value, moves

if TYPE_CHECKING:
    from collections.abc import Iterator

    from presswork.facts import Request
    from presswork.layout import Layout

EVENTS = "PRESSWORK_TEST_EVENTS"
DIFFERS = ("presswork", "differs")
STANDARD_ERROR = 2


class Typeset(Protocol):
    """The type of the fixture `typeset`."""

    def __call__(
        self,
        text: str | None = None,
        *,
        file: str | Path | None = None,
        inputs: dict[str, str] | None = None,
        check: bool = True,
    ) -> Layout:
        """Typeset a document and give its pages.

        Args:
            text: The text of the document. Its relative paths start in the folder of
                the test. A path that starts with a slash starts in the project folder.
            file: The file with the document, and not a text.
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
    parser.getgroup("presswork").addoption(
        "--record",
        action="store_true",
        help="Save the measurements of the tests as the correct ones.",
    )


def pytest_configure(config: pytest.Config) -> None:
    """Tell the application about the tests, if it started them."""
    if os.environ.get(EVENTS):
        _ = config.pluginmanager.register(Events(), "presswork-events")


@pytest.fixture(scope="session")
def presswork_engine() -> Iterator[Engine]:
    """Keep one Presswork program open during the tests."""
    engine = Engine.from_environment()
    yield engine
    engine.close()


@pytest.fixture
def typeset(presswork_engine: Engine, request: pytest.FixtureRequest) -> Typeset:
    """Typeset documents."""
    root = request.config.rootpath
    folder = request.path.parent

    def typeset(
        text: str | None = None,
        *,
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
            asked["text"] = text or ""
        elif text is not None:
            message = "Give the text of a document or a file, and not the two."
            raise TypeError(message)
        return presswork_engine.typeset(asked, check=check)

    return typeset


def _path(root: Path, folder: Path, file: str | Path) -> Path:
    name = Path(file).as_posix()
    path = root / name.lstrip("/") if name.startswith("/") else folder / name
    return Path(os.path.normpath(path))


@pytest.fixture(scope="session")
def book(presswork_engine: Engine, pytestconfig: pytest.Config) -> Layout:
    """Typeset the main file of the project."""
    return presswork_engine.typeset({"root": str(pytestconfig.rootpath)}, check=True)


@pytest.fixture
def recorded(request: pytest.FixtureRequest) -> Recorded:
    """Compare measurements with the ones of an earlier run."""
    records = Records(request.path)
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
            message = f"{name} has no saved measurement. The option --record saves it."
            pytest.fail("\n".join(["MOVED", *found]) if found else message, pytrace=False)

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
        """Tell the names and the places of the tests."""
        root = session.config.rootpath
        tests: list[dict[str, object]] = []
        for item in session.items:
            path, line, _ = item.reportinfo()
            file = Path(os.path.relpath(path, root)).as_posix()
            tests.append({"id": item.nodeid, "file": file, "line": (line or 0) + 1})
        self._write("collected", tests=tests)

    def pytest_collectreport(self, report: pytest.CollectReport) -> None:
        """Tell about a test file that Python cannot read."""
        if report.failed:
            self._write("problem", id=report.nodeid, message=report.longreprtext)

    def pytest_internalerror(self, excrepr: object) -> None:
        """Tell about a fault of pytest or of a plugin."""
        self._write("problem", id="pytest", message=str(excrepr))

    def pytest_runtest_logreport(self, report: pytest.TestReport) -> None:
        """Tell the result of a test."""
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
        )

    def pytest_sessionfinish(self, exitstatus: int) -> None:
        """Tell that all tests are complete."""
        seconds = round(time.monotonic() - self._start, 3)
        self._write("end", status=int(exitstatus), seconds=seconds)


def _failure(report: pytest.TestReport) -> tuple[str, int | None]:
    """Give the reason of a result, and the line of the test that stopped it."""
    reason = report.longrepr
    if isinstance(reason, tuple):
        return reason[2], None
    if reason is None or isinstance(reason, str):
        return report.longreprtext, None
    crash = getattr(reason, "reprcrash", None)
    message = str(getattr(crash, "message", report.longreprtext)).removeprefix("Failed: ")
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
