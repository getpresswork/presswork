# Toolchains

This chapter describes how Presswork installs and selects external tools, packages, and fonts.

## Tools

The toolchain manager controls these tools:

| Tool | Use | Source |
| --- | --- | --- |
| Typst | Exports with a pinned Typst version | GitHub releases of `typst/typst` |
| Pandoc | Import of Word, Markdown, and LaTeX manuscripts into Typst | GitHub releases of `jgm/pandoc` |
| veraPDF | Check of PDF/A and PDF/UA files | `software.verapdf.org` |
| EPUBCheck | Check of electronic publications (EPUB) | GitHub releases of `w3c/epubcheck` |
| uv | Installs Python and the Python packages of a project | The Python Package Index |
| Java runtime | The runtime for veraPDF and EPUBCheck, which are Java programs | GitHub releases of Eclipse Temurin |

Each tool has a provider. A provider knows these things:

- How to list the available versions.
- Which release file is correct for the platform.
- How to get the published digest of each release file.
- How to extract the release file, and where the executable is in it.

## Installation

The toolchain manager installs a tool version in these steps:

1. Download the release file to a temporary folder.
2. Calculate the SHA-256 digest of the file. Compare it with the published digest. If the digests are different, stop and delete the file.
3. Extract the file into a new temporary folder. Do not extract an entry that has an absolute path or `..` in its path.
4. Move this folder to its final location in one operation.

A lock file prevents two installations of the same version at the same time.

## Folders

Each tool version has its own folder in the data folder of Presswork:

```text
toolchains/
  typst/0.15.1/typst
  typst/0.14.2/typst
  pandoc/3.8.2/pandoc
```

The manager does not change the system `PATH`. Presswork always runs a tool through its full path.

## Version selection

A project can pin a Typst version in its manifest. A pin is a version requirement, for example `0.14` or `=0.14.2`. Presswork selects the version in this sequence:

1. If the project has no pin, or if the pin accepts the built-in version, Presswork uses the built-in engine. Refer to [Typst engine](typst-engine.md).
2. If not, Presswork uses the installed version with the highest number that agrees with the pin.
3. If no installed version agrees with the pin, the status bar shows a warning. The Toolchains panel shows the versions that you can install.

The command "Use for this project" writes an exact pin, for example `=0.14.2`. You can write a range pin, such as `0.14`, in the manifest by hand. Presswork keeps the comments and the layout of the manifest when it writes a pin.

## Digests

For Typst 0.14.0 and later, the manager compares each download with the SHA-256 digest that GitHub publishes for the file.

GitHub does not publish digests for older files. For Typst 0.11.0 to 0.13.1, Presswork includes the file `crates/presswork-toolchain/digests.txt`. The manager cannot install a release that has no digest. So the list shows only Typst 0.11.0 and later.

To make or extend the list of digests, do these steps:

1. Start the "Typst digests" workflow on GitHub. Its input is the list of versions.
2. The workflow downloads each release file, makes sure that its size agrees with GitHub, and calculates its digest.
3. Compare some digests with a record that is independent of the workflow, for example the history of the Typst manifest in the Scoop main bucket.
4. Copy the result of the workflow into `digests.txt`, and add a test for the digests that you compared.

## Dictionaries

The manager downloads the Hunspell dictionaries for the spell checker from the LibreOffice dictionaries repository on GitHub, at one fixed commit (D187). The file `crates/presswork-toolchain/dictionaries.txt` has the commit and one line for each dictionary. A line has the language tag and the license. It also has the path, the size, and the SHA-256 digest of the `.aff` file, the `.dic` file, and the license file.

- The Toolchains panel shows the dictionaries in a third column. **Download** gets the three files of a dictionary. The manager compares each file with its digest. A file with a different digest stops the download, and Presswork keeps nothing.
- The manager puts each dictionary into the `dictionaries` folder in the local data folder of Presswork, in a folder with the language tag, for example `dictionaries/de-DE`.
- **Remove** deletes the folder of a dictionary.

To change the commit or to add a language, do these steps:

1. Select a new commit of the LibreOffice dictionaries repository.
2. Download the three files of each dictionary at that commit, and calculate their sizes and digests.
3. Read the license file of each new dictionary, and write its license into the list.
4. Make sure that each dictionary loads: set `PRESSWORK_TEST_DICTIONARIES` to a folder with the installed dictionaries, and run the ignored test `the_libreoffice_dictionaries_know_common_words` in `presswork-language`.
5. Update `dictionaries.txt`, and add the English name of each new language to the Fluent files of the desktop application.

## Checkers of export files

veraPDF checks if a PDF file agrees with PDF/A and PDF/UA. EPUBCheck checks if an EPUB file agrees with EPUB 3. They are the reference programs for these standards, so Presswork runs them and does not have its own rules (D408).

- After an export, the Publish workspace checks the file if the checker is on the computer. If it is not there, the export profile shows the size of the download and a button. Presswork downloads nothing before you click the button.
- PDF/X, plain PDF, PNG, and SVG files have no check, because there is no free reference program for them.
- The first checker also brings a Java runtime. Presswork uses only its own copy, and does not use or change the Java of the system.
- The files are in the `checkers` folder in the local data folder of Presswork, for example `checkers/epubcheck-5.4.0`. The Toolchains panel shows the installed checkers below the installed Typst versions. **Remove** deletes a checker, and the last removal also deletes the Java runtime.
- Presswork reads the report of the checker. It shows each rule that the file breaks, with its pages or with its place in the EPUB file. The build report gets the full list in its `checks` field.
- veraPDF checks the standards that the file claims. So Presswork also compares them with the standards of the export profile. A standard that the file does not claim is a problem.
- A checker gets a copy of the file with a short name, and its working folder is the `checkers` folder. So a letter in a file name that Java cannot read does not stop the check.

The file `crates/presswork-toolchain/checkers.txt` has one line for each download: the version, the platform, the size, the SHA-256 digest, and the address. To change a version, do these steps:

1. Download the file, and compare its digest with the digest that the project publishes.
2. Update the line in `checkers.txt`. A new version replaces the old version when a person downloads the checker again.
3. Run the ignored test `the_real_checkers_install_and_check` in `presswork-toolchain`. It installs both checkers and checks a correct file and an incorrect file. The "Checkers" workflow runs it on Linux, macOS, and Windows each week, and after each change of the crate.

## Python

A project can have tests that are Python programs (D437). Later, a Python program can also draw a cover. Both use the same base:

- Presswork downloads uv into the `uv` folder in its local data folder. Then uv downloads Python and the packages. Presswork does not use or change the Python of the system.
- The files `pyproject.toml` and `uv.lock` of the project give the version of Python and of each package. So each computer has the same versions.
- The environment of a project is in `python/environments` in the local data folder, not in the project (D462). uv starts the Python that it finds in an environment, and a project can come from a different person. For the same reason, uv does not read its settings from the project, does not use a Python that the project names, and does not build a package.
- The crate `presswork-sandbox` runs the tests. Refer to [Security](security.md#programs-of-a-project).
- The Python package `presswork` is not in the Python Package Index. Presswork has it in its own program, and writes it into the `python` folder in the local data folder. So the package always agrees with the program.
- The tests start Presswork again, with the argument `--python-engine`, in the same sandbox. This process typesets the documents of the tests, and shows the place of each line, space, and drawing. It uses the same engine as the preview.
- The module `presswork.typst` has one class for each element of Typst (D460). The test `elements` in `presswork-python` writes it from the reference of Typst, with the names, the types, and the descriptions of the parameters. If the module does not agree with the engine, the test fails. After an upgrade of Typst, run it with `PRESSWORK_WRITE=1`.
- pytest finds and runs the tests. A plugin in the package reports the result of each test to Presswork.

The file `crates/presswork-toolchain/uv.txt` has one line for each platform: the version, the size, the SHA-256 digest, and the address. To change the version of uv, do these steps:

1. Get the address, the size, and the digest of each file from the page of the version in the Python Package Index.
2. Update the lines in `uv.txt`.
3. Run the ignored tests of `python_tests` in `presswork-cli`. They install uv and Python, and they run the first tests of a book and of a package. The "Python tests" workflow runs them on Linux, macOS, and Windows.

## Network access

Presswork connects to these servers only for the actions in the table:

| Server | Actions |
| --- | --- |
| `api.github.com` and `github.com` | You open the Toolchains panel, click **Try again** in it, install a version, or download a dictionary. Presswork reads the release list from `api.github.com` and downloads the release files from `github.com`. |
| `api.github.com` | Presswork starts. It reads the release list of Presswork for the update check (D244). `PRESSWORK_UPDATE_CHECK=off` stops it. |
| `software.verapdf.org` and `github.com` | You click **Download and check** below an export, or you run `presswork-cli build --verify` for the first time. |
| `doi.org` and `openlibrary.org` | You add a work to the library by its digital object identifier (DOI) or International Standard Book Number (ISBN) (D294). `doi.org` sends the request to the registration agency of the DOI, for example Crossref or DataCite. |
| `files.pythonhosted.org`, `pypi.org`, and `github.com` | You set up or run Python tests, and uv, Python, or a package is not on this computer. uv downloads Python from the releases of `astral-sh/python-build-standalone`. |
| `packages.typst.org` | A document imports a `@preview` package that is not on this computer (D206). You open the Packages tab for the first time, or click **Try again** in it. You select a package that is not on this computer, and Presswork reads its README from the package archive. |

The requests contain no personal data. They identify the application as "Presswork" with its version.

## Milestone 1

In milestone 1, the toolchain manager does these things:

- It installs, lists, and removes Typst versions. Pandoc, veraPDF, and the Java runtime come later.
- It shows only stable releases. If the pin of the project agrees only with a release candidate, the panel also shows that candidate.
- It installs the versions into the `toolchains` folder in the local data folder of Presswork.
- The preview of a project uses the Typst version that its pin selects. Exports come later, and they use the same version.

## Typst packages

- Presswork uses the standard Typst package folders. So the Typst command-line tool and other tools use the same packages.
- If a person installs a missing package while the project is open, the preview finds it after some seconds (D453).
- Before you go offline, the manager can download all packages of a project. It finds the imports with the Typst parser.
- A team can publish private packages to its Presswork server. The manager installs them into the local package folder under the namespace of the organization, for example `@acme/letterhead:1.0.0`.
- The package panel shows the packages in the cache. It can remove old versions.

### Packages of the person

A person can add a folder with a package that they work on (D466). The file `package-folders.json` in the data folder has the list. The application, the export, the Python tests, and the command-line tool use it. The engine gets one list of folders for the search. A folder with a `typst.toml` file is a package itself, with the namespace `local`. Each other folder has its packages at `namespace/name/version`.

### Packages from Typst Universe

In milestone 2, the manager downloads each `@preview` package that a document imports and that is not on this computer (D206). The Packages tab finds packages in the package index (D208).

### Tests of the packages

The Packages tab shows whether the newest version of a package works in the Typst of Presswork (D458). The file `crates/presswork-toolchain/packages.json` has the results, and each release of Presswork contains it.

The "Packages" workflow writes the file. Its script, `test-packages.py`, compiles the template of each package with the official Typst and with `typst-pw`. If a package does not have a template, the script imports the package into an empty document. It also compiles the examples in the README. Then it compares the pages. There are three results:

- `works`: The package compiles, and the pages are the same as with the official Typst.
- `pages`: The package compiles, but some pages are different. The usual cause is a heading, a caption, or a footnote that the official Typst puts at an incorrect place.
- `fails`: The package does not compile, or an example compiles only with the official Typst.

The script does not write a result if the package needs a font that is not on the computer, or if the compilation needs more than 60 seconds. The workflow tests the new versions one time each week. After a change of a patch, it tests all packages.

To make sure that Presswork agrees with the real package server, run the ignored test `the_real_package_server_gives_the_index_and_the_packages` in `presswork-toolchain`. It downloads the package index and the package `@preview/example:0.1.0` into a temporary folder. It makes sure that the index has each field that Presswork reads, with the correct type. It also makes sure that the README of the package is in its archive, and that a document that imports the package compiles.

## Fonts

Presswork finds fonts in these locations:

1. The font folders of the project, for example `fonts/`.
2. The font library of the team on the server. The client keeps a local copy.
3. The system fonts.
4. The fonts that Typst supplies.

The font panel shows each font family with its styles, glyph coverage, and license. Presswork shows a warning if a document uses a font that is not available.

The administrators record the license of each font in a team library. Presswork shows the license before a member downloads the font.

## Manuscript import

Authors often send manuscripts as Word files. Presswork imports them with Pandoc:

1. Pandoc changes the manuscript into Typst markup.
2. A Presswork Lua filter maps the styles of the manuscript to the functions of the project template. For example, the Word style "Block Text" becomes `#quote`.
3. Presswork shows the result next to the original manuscript for examination.
