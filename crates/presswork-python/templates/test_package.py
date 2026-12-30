"""The package {name}.

Each function with a name that starts with "test_" is a test. The guide of Presswork
describes what a test can measure: https://getpresswork.github.io/presswork/guide/tests.html
"""

from presswork import Package, Typeset


def test_the_package_compiles(typeset: Typeset, package: Package) -> None:
    layout = typeset(package.imports, "First words.")

    assert layout.warnings == []
    assert layout.line("First words").page.number == 1
