"""The fixtures and the events, with a program that repeats each request."""

import json
import os
import sys
import tempfile
from pathlib import Path
from typing import cast

import pytest

from presswork.plugin import replace_empty_device, share_new_folders

ENGINE = """
import json, sys

for line in sys.stdin:
    request = json.loads(line)
    text = request.get("text", "")
    if text == "problem":
        print(json.dumps({"problem": "no manifest"}), flush=True)
        continue
    if request.get("package"):
        package = {"spec": "@preview/ink:1.0.0", "items": [{"name": "letter", "params": []}]}
        print(json.dumps({"package": package}), flush=True)
        continue
    place = {"file": "a.typ", "line": 2, "column": 2}
    error = {"severity": "error", "text": "unknown", "hints": [], "place": place}
    error |= {"source": "#error", "length": 5}
    messages = [error] if text == "#error" else []
    pages = {"messages": messages, "problems": [], "pages": [], "labels": []}
    print(json.dumps(pages), flush=True)
    print(line, file=open("requests.txt", "a"), end="")
"""


@pytest.fixture(autouse=True)
def search_path(monkeypatch: pytest.MonkeyPatch) -> None:
    """Let the other Python find the package."""
    monkeypatch.setenv("PYTHONPATH", str(Path(__file__).parents[1]))


@pytest.fixture
def project(pytester: pytest.Pytester, monkeypatch: pytest.MonkeyPatch) -> pytest.Pytester:
    """Make a project with a Presswork program."""
    program = pytester.makepyfile(engine=ENGINE)
    monkeypatch.setenv("PRESSWORK_ENGINE", json.dumps([sys.executable, str(program)]))
    return pytester


def run(project: pytest.Pytester, *options: str) -> pytest.RunResult:
    """Run the tests of the project in a different Python."""
    return project.runpytest_subprocess("-p", "presswork.plugin", *options)


def requests(project: pytest.Pytester) -> list[dict[str, object]]:
    """Read the requests to the Presswork program."""
    lines = (project.path / "requests.txt").read_text(encoding="utf-8").splitlines()
    return [cast("dict[str, object]", json.loads(line)) for line in lines]


def test_a_document_starts_in_the_folder_of_its_test(project: pytest.Pytester) -> None:
    folder = project.mkdir("tests")
    _ = (folder / "test_a.py").write_text(
        """
def test_a(typeset, book):
    typeset('Ink', inputs={'a': '1'})
    typeset(file='notes.typ')
    typeset(file='/main.typ')
""",
        encoding="utf-8",
    )

    run(project).assert_outcomes(passed=1)

    root = str(project.path)
    assert requests(project) == [
        {"root": root},
        {"root": root, "main": "tests/test_a.typ", "inputs": {"a": "1"}, "text": "Ink"},
        {"root": root, "main": "tests/notes.typ", "inputs": {}},
        {"root": root, "main": "main.typ", "inputs": {}},
    ]


def test_a_document_can_have_parts_from_python(project: pytest.Pytester) -> None:
    _ = project.makepyfile(
        """
        from presswork import typst

        def test_a(typeset, package):
            typeset(
                typst.page.set(width=typst.mm(100)),
                '''
                #let a = 1
                  two
                ''',
                package.letter(),
            )
        """
    )

    run(project).assert_outcomes(passed=1)

    letter = '#{ import "@preview/ink:1.0.0": letter; letter() };'
    assert requests(project)[0]["text"] == (
        f"#set page(width: 100mm);\n\n#let a = 1\n  two\n\n{letter}"
    )


def test_an_error_of_typst_stops_the_test(project: pytest.Pytester) -> None:
    _ = project.makepyfile(
        """
        def test_a(typeset):
            assert typeset('#error', check=False).errors
            typeset('#error')
        """
    )

    result = run(project)

    result.assert_outcomes(failed=1)
    result.stdout.fnmatch_lines(["E *a.typ:2: error: unknown", "E * #error", "E * ^^^^^"])


def test_a_problem_with_the_project_stops_the_test(project: pytest.Pytester) -> None:
    _ = project.makepyfile("def test_a(typeset):\n    typeset('problem')\n")

    run(project).stdout.fnmatch_lines(["*EngineError: no manifest"])


def test_a_measurement_needs_a_record_and_then_stays(project: pytest.Pytester) -> None:
    source = "def test_a(recorded):\n    recorded('gap', {gap})\n"
    test = project.makepyfile(source.format(gap=12.0))

    run(project).stdout.fnmatch_lines(["gap has no saved measurement.*"])
    run(project, "--record").assert_outcomes(passed=1)
    run(project).assert_outcomes(passed=1)
    _ = test.write_text(source.format(gap=14.5), encoding="utf-8")

    run(project).stdout.fnmatch_lines(["MOVED", "gap: 12.00 -> 14.50 (+2.50)"])


def test_the_application_gets_an_event_for_each_test(
    project: pytest.Pytester, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("PRESSWORK_TEST_EVENTS", "1")
    _ = project.makepyfile(
        """
        import pytest

        def test_a():
            pass

        def test_b():
            size = 1
            assert size == 2

        def test_c():
            pytest.skip('later')
        """
    )

    lines = run(project).stderr.lines
    events = [cast("dict[str, object]", json.loads(line)) for line in lines if line.startswith("{")]

    assert [event["event"] for event in events] == ["collected", *["finished"] * 3, "end"]
    file = "test_the_application_gets_an_event_for_each_test.py"
    assert events[0]["tests"] == [
        {"id": f"{file}::test_a", "file": file, "line": 3},
        {"id": f"{file}::test_b", "file": file, "line": 6},
        {"id": f"{file}::test_c", "file": file, "line": 10},
    ]
    results = [(event["outcome"], event["line"]) for event in events[1:4]]
    assert results == [("passed", None), ("failed", 8), ("skipped", None)]
    assert str(events[2]["message"]).startswith("assert 1 == 2")
    assert events[3]["message"] == "Skipped: later"
    assert [event["differs"] for event in events[1:4]] == [False, False, False]


def test_the_application_knows_that_a_measurement_differs(
    project: pytest.Pytester, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("PRESSWORK_TEST_EVENTS", "1")
    _ = project.makepyfile("def test_a(recorded):\n    recorded('gap', 12)\n")

    lines = run(project).stderr.lines
    events = [cast("dict[str, object]", json.loads(line)) for line in lines if line.startswith("{")]

    assert events[1]["differs"] is True
    message = "gap has no saved measurement. The option --record saves it."
    assert events[1]["message"] == message


def test_a_file_that_python_cannot_read_is_a_problem(
    project: pytest.Pytester, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.setenv("PRESSWORK_TEST_EVENTS", "1")
    _ = project.makepyfile("def test_a(:\n")

    run(project).stderr.fnmatch_lines(['{"event": "problem"*SyntaxError*'])


def test_a_run_without_presswork_tells_how_to_start(
    pytester: pytest.Pytester, monkeypatch: pytest.MonkeyPatch
) -> None:
    monkeypatch.delenv("PRESSWORK_ENGINE", raising=False)
    _ = pytester.makepyfile("def test_a(book):\n    pass\n")

    run(pytester).stdout.fnmatch_lines(["*presswork-cli test"])


def test_an_empty_file_replaces_a_missing_empty_device(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """The sandbox of Windows can refuse the device."""
    monkeypatch.setattr(tempfile, "tempdir", str(tmp_path))
    monkeypatch.setattr(os, "devnull", str(tmp_path / "missing" / "nul"))

    replace_empty_device()

    assert Path(os.devnull).parent == tmp_path
    assert not Path(os.devnull).read_bytes()


def test_a_temporary_folder_has_the_permissions_of_its_place(
    monkeypatch: pytest.MonkeyPatch, tmp_path: Path
) -> None:
    """The sandbox of Windows cannot open a folder that is only for the person."""
    monkeypatch.setattr(os, "mkdir", os.mkdir)
    usual = tmp_path / "usual"
    usual.mkdir()

    share_new_folders()

    temporary = Path(tempfile.mkdtemp(dir=tmp_path))
    assert temporary.stat().st_mode == usual.stat().st_mode


def test_the_empty_device_stays() -> None:
    """A usual system has the device."""
    before = os.devnull

    replace_empty_device()

    assert os.devnull == before
