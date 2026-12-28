"""The package {name}.

Each function with a name that starts with "test_" is a test. The guide of Presswork
tells what a test can measure: https://getpresswork.github.io/presswork/guide/tests.html
"""

from presswork import Typeset

# An import of this version always gives the files in this folder.
IMPORT = '#import "@local/{name}:{version}": *\n'


def test_the_package_compiles(typeset: Typeset) -> None:
    layout = typeset(IMPORT + "First words.")

    assert layout.warnings == []
    assert layout.line("First words").page.number == 1
