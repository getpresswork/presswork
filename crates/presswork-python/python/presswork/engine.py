"""The connection to the Presswork program that typesets the documents."""

import json
import os
import subprocess
from typing import IO, TYPE_CHECKING, Self, cast
from weakref import WeakKeyDictionary

from presswork.layout import Layout, Message, Page
from presswork.package import Package

if TYPE_CHECKING:
    from presswork.facts import Answer, Request

ENGINE = "PRESSWORK_ENGINE"


class TypstError(Exception):
    """Typst cannot make pages from the document."""

    def __init__(self, messages: list[Message]) -> None:
        """Keep the errors of Typst."""
        self.messages: list[Message] = messages
        super().__init__("\n" + "\n".join(str(message) for message in messages))


class EngineError(RuntimeError):
    """The Presswork program cannot do the work."""


class Engine:
    """A Presswork program that stays open during all tests.

    Only the first document of a project is slow.
    """

    def __init__(self, command: list[str]) -> None:
        """Start the program."""
        self._process: subprocess.Popen[str] = subprocess.Popen(
            command, stdin=subprocess.PIPE, stdout=subprocess.PIPE, encoding="utf-8"
        )
        self._requests: WeakKeyDictionary[Page, Request] = WeakKeyDictionary()

    @classmethod
    def from_environment(cls) -> Self:
        """Start the program that Presswork named for these tests.

        Raises:
            EngineError: Presswork did not start the tests.
        """
        command = os.environ.get(ENGINE)
        if not command:
            message = (
                "Presswork did not start these tests. Use the Tests panel of Presswork,"
                " or the command: presswork-cli test"
            )
            raise EngineError(message)
        return cls(cast("list[str]", json.loads(command)))

    def typeset(self, request: Request, *, check: bool) -> Layout:
        """Typeset a document.

        Raises:
            TypstError: The document has an error, and `check` is true.
        """
        layout = Layout(self._ask(request))
        if check and layout.errors:
            raise TypstError(layout.errors)
        self._requests.update(dict.fromkeys(layout.pages, request))
        return layout

    def picture(self, page: Page) -> str | None:
        """Draw a page of a document that this program typeset. It is a PNG file in base64."""
        request = self._requests.get(page)
        if request is None:
            return None
        return self._ask({**request, "picture": page.number}).get("picture")

    def package(self, root: str) -> Package:
        """Read the names of the package in this folder.

        Raises:
            EngineError: The folder has no package.
        """
        answer = self._ask({"root": root, "package": True})
        if "package" not in answer:
            message = "The Presswork program did not report the names of the package."
            raise EngineError(message)
        return Package(answer["package"])

    def _ask(self, request: Request) -> Answer:
        sent, answers = self._pipes()
        try:
            _ = sent.write(json.dumps(request) + "\n")
            sent.flush()
            line = answers.readline()
        except OSError:
            line = ""
        if not line:
            status = self._process.wait()
            message = f"The Presswork program stopped with the status {status}."
            raise EngineError(message)
        answer = cast("Answer", json.loads(line))
        if "problem" in answer:
            raise EngineError(answer["problem"])
        return answer

    def _pipes(self) -> tuple[IO[str], IO[str]]:
        if self._process.stdin is None or self._process.stdout is None:
            message = "The Presswork program has no pipes."
            raise EngineError(message)
        return self._process.stdin, self._process.stdout

    def close(self) -> None:
        """Stop the program."""
        _ = self._process.communicate()
