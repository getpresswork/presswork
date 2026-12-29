"""The package that the tests are for."""

from typing import TYPE_CHECKING, final

from presswork.values import Function, Params, Rule, suggestion, typst_name

if TYPE_CHECKING:
    from presswork.facts import PackageFacts, ParamFacts


@final
class Package:
    """The names of the package in the folder of the project.

    `package.letter` is the function `letter`, and `package.first_line` is `first-line`.
    `package["first_line"]` uses the name as it is.
    """

    def __init__(self, facts: PackageFacts) -> None:
        """Read the names that Presswork found in the package."""
        self._spec = facts["spec"]
        self._items = {item["name"]: item["params"] for item in facts["items"] or []}
        # The error comes with the document that uses the package.
        self._is_known = facts["items"] is not None

    @property
    def imports(self) -> Rule:
        """The import of all names, for a document in the language of Typst."""
        return Rule(f'import "{self._spec}": *')

    def __getattr__(self, name: str) -> Function:
        """Use a name of the package.

        Raises:
            AttributeError: The package has no such name.
        """
        names = [typst_name(name), name]
        found = next((known for known in names if known in self._items), None)
        if found is None and (self._is_known or name.startswith("__")):
            public = [known for known in self._items if not known.startswith("_")]
            message = f"{self._spec} has no {names[0]}.{suggestion(names[0], public)}"
            raise AttributeError(message)
        return self[found or names[0]]

    def __getitem__(self, name: str) -> Function:
        """Use a name of the package as Typst has it."""
        params = self._items.get(name)
        known = None if params is None else _params(params)
        return Function(name, package=self._spec, params=known)


def _params(facts: list[ParamFacts]) -> Params:
    names: dict[str, list[str]] = {"position": [], "name": [], "rest": []}
    for param in facts:
        names[param["kind"]].append(param["name"])
    return Params(positional=names["position"], named=names["name"], has_rest=bool(names["rest"]))
