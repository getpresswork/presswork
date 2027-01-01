# Typst with the patches of Presswork

Presswork uses the official Typst releases with a small number of patches. This folder contains the patches and the crates that they change. [D373](../../docs/src/design/decisions.md) shows the reason.

| Path | Content |
| --- | --- |
| `crates.txt` | The changed crates, with the version and the digest of each official file on crates.io |
| `patches/` | One patch for each change, in the format of `git format-patch` |
| `typst-*/` | The official crates with the patches. A script writes these folders. |
| `NOTICE` | The notices of Typst for its parts from other projects |

The root `Cargo.toml` uses the changed crates in its section `[patch.crates-io]`. All other Typst crates come from crates.io.

Typst has the Apache License 2.0, the same as Presswork. A changed file starts with a comment that says so.

## The patches

| Patch | Effect | Changes pages |
| --- | --- | --- |
| Compute the hash of a query result one time | A document with many citations compiles much faster. | No |
| Share the glyphs of a text item | A document needs less memory. | No |
| Make the corrections of pages optional | A project can select the pages of the official Typst ([D386](../../docs/src/design/decisions.md)). | No |
| Keep a footnote with its reference | A footnote is not on a page before its reference ([typst/typst#5314](https://github.com/typst/typst/issues/5314)). | Yes |
| Continue a split block without a loss of text | A table or a block across two pages keeps all its text. | Yes |
| Stop a running compilation | Presswork can stop a compilation that takes too long. | No |
| Give the margins of a page | The typesetting checks and the guides know the text area of a page. | No |
| Export PDF/X-4 files | An export profile can make a file for a printer. This patch needs the changed [krilla](../krilla/README.md). | No |
| Give the free space at the end of a region | Presswork can explain why the lower part of a page is empty. | No |
| Give a floating figure the page where it is | The list of figures and each link give the correct page of a floating figure ([typst/typst#4359](https://github.com/typst/typst/issues/4359)). | Yes |
| Keep a caption with the table below it | A heading or a caption does not stay alone at the end of a page before a long table ([typst/typst#8926](https://github.com/typst/typst/issues/8926)). | Yes |
| Keep the title of an outline with its first entry | The title of an outline does not stay alone at the end of a page ([typst/typst#7063](https://github.com/typst/typst/issues/7063)). | Yes |
| Keep the last lines of a paragraph together with a footnote | A footnote does not move the last line of a paragraph alone to the next page ([typst/typst#5376](https://github.com/typst/typst/issues/5376)). | Yes |
| Leave space for text above a long footnote | Each page has three lines of text or more above a long footnote. | Yes |
| Leave the footnotes of a title out of the outline | A footnote of a title is in the document one time, and it does not change the other numbers. | Yes |
| Give the lines of a paragraph | The typesetting checks know each line of a paragraph, also a line with a high formula. | No |
| Give the source of each vertical space | A program can find which element or rule makes the space between two blocks. | No |
| Keep the text of placed elements in HTML | An e-book has the text of aligned paragraphs, grids, and shapes, with its alignment. | Only the HTML output |
| Add room between an italic letter and an upright character | An italic letter does not touch the bracket, the question mark, or the footnote number after it. | If the project selects it |
| Keep the pixels of an image only while they are needed | A document with many photos needs much less memory, and it opens faster. | No |
| Give a hyphen the place of its word | A link with only the first part of a divided word does not stop the export to PDF ([typst/typst#8714](https://github.com/typst/typst/pull/8714)). | No |
| Correct the tags of a link in a link | A link that contains a different link and goes across two paragraphs does not stop the export to PDF ([typst/typst#8778](https://github.com/typst/typst/pull/8778)). | No |
| Stop a math show rule that has no end | Such a rule gives an error, and it does not close the program ([typst/typst#9060](https://github.com/typst/typst/pull/9060)). | No |
| Stop a file that evaluates itself | Such a file gives an error, and it does not fill the memory ([typst/typst#9137](https://github.com/typst/typst/pull/9137)). | No |
| Keep the description of a figure in HTML | An e-book has the alternative description of a figure ([typst/typst#8953](https://github.com/typst/typst/pull/8953)). | Only the HTML output |
| Use the lines of a paragraph again | A document opens faster, because the second and third layouts use the lines of the first. | No |
| Find the breakpoints of a paragraph one time | The optimized line breaks hyphenate each word one time and not two times. | No |
| Shape only the edges of a divided text | A line break in a word makes it necessary to shape only the letters near it, and not the whole line. | No |
| Look for the hyphen of a text one time | The lines of a paragraph share the hyphen of each text. | No |
| Compute only the sums that a line needs | The cost of a line needs less work. | No |
| Find the script of ASCII characters without a search | The layout finds the script of a Latin letter immediately. | No |
| Shape each edge of a text one time | Lines that start or end at the same line break share the letters near it. | No |
| Let a package set the command name and the corrections | `--corrections` turns the corrections of the command-line program on or off. A package can set the name of the command. | No |
| Find the source of a letter without a search | A paragraph of thousands of lines needs much less time. | No |
| Limit the length of a chain of operations | A sum with thousands of terms gives an error, and it does not close the program. | No |
| Limit the number of rules at one place | A file with thousands of `#set` or `#show` rules gives an error, and it does not close the program. | No |
| Keep a changed letter that ends with the same byte | If one accented letter changes to a different one in one step, the pages show the new letter ([typst/typst#9112](https://github.com/typst/typst/pull/9112)). | No |
| Read only the changed lines after an edit | One letter in a chapter of 1 MB needs less time. A line start is not lost if an edit is between the two characters of a Windows line end. | No |
| Show plain text in the help of the editor | The help for a parameter has no source of a link, and the help for a variable with content shows the start of its text. | No |

## Rules

- Do not change the files in the `typst-*` folders. Change a patch, then run the script. CI makes sure that the crates agree with the patches.
- A patch can correct the pages. It does not add functions or settings to the Typst language. So each document also compiles with the official Typst.
- A change that can move content to a different place runs only if `Library::corrections` is on. Without it, each page is the same as with the official release.
- A change for the look of a page is a setting in `Library::refinements`, and it is off at first. The variable `TYPST_REFINEMENTS` has the names of the settings to use, with commas between them.
- Each patch has its own tests, in the same commit. A test must fail without the patch.
  - A test of a page or of a file is in `tests/suite/presswork` of the clone. The attribute `corrected` gives it the corrections, and the attribute `refined` also gives it all settings for the look of a page.
  - A test of data that Presswork reads from a page has its check in `tests/src/presswork.rs`.
  - A test of one function is in the file of the function. For the layout of text, `inline/testing.rs` of `typst-layout` gives a prepared paragraph. These tests need fonts, so run them with `cargo test --workspace`.
- Each patch that changes pages also has a test in `crates/presswork-typst/tests`. This test makes sure that Presswork uses the patch.
- All tests of Typst must pass with the corrections and without them. The tests, and a Typst program that you build from the clone, use the corrections if the variable `TYPST_CORRECTIONS` of the environment is `1`. If a correction changes the expected output of a test in HTML, put the new hash in `tests/corrected/html.txt`, and write the reason in the message of the patch.
- A patch also changes the documentation. If it changes what the reference of Typst describes, it changes the text of the reference in the same crate, because the Docs pane of Presswork shows this text. If a person can see its effect, the [guide](../../guide/src/typst-versions.md) says so. A new patch has a row in the table above.
- Keep each patch small and about one subject. Then it is easy to move to the next Typst version.
- If Typst has a correction that is newer than the release, a patch can use it. Its message has the number of the pull request and the name of the author. You remove this patch when you move to the release that has the correction.

## Change a patch

1. Clone Typst with the patches. Each patch is one commit:

   ```sh
   bash .github/scripts/typst-patches.sh open typst ../typst-presswork
   ```

   Make a new clone each time. If you save from an old clone, the script removes each change that a patch got after that.

2. Change the code and its tests in the clone, and commit them. To change a patch, change its commit, for example with `git commit --fixup` and `git rebase --autosquash v0.15.1`.
3. Run the tests of Typst in the clone, without the corrections and then with them. The options give the paths of the changed krilla and comemo:

   ```sh
   krilla="patch.crates-io.krilla.path='/path/to/presswork/third-party/krilla/krilla'"
   comemo="patch.crates-io.comemo.path='/path/to/presswork/third-party/comemo/comemo'"
   cargo test --workspace --config "${krilla}" --config "${comemo}"
   TYPST_CORRECTIONS=1 cargo test --workspace --test tests --config "${krilla}" --config "${comemo}"
   ```

4. Write the commits into this folder:

   ```sh
   bash .github/scripts/typst-patches.sh save typst ../typst-presswork
   ```

5. Run the tests of Presswork.

A patch cannot change a `Cargo.toml` file of Typst, because crates.io writes a different file.

## Move to a new Typst version

1. Clone Typst with the patches, as above.
2. Get the new version, and move the commits to it. In this example, the new version is 0.16.0:

   ```sh
   git fetch --depth 1 origin tag v0.16.0
   git rebase --onto v0.16.0 v0.15.1
   ```

3. If Git stops at a conflict, correct the code, then run `git rebase --continue`. If Typst now has its own correction, remove the patch with `git rebase --skip`.
4. If the new version uses a different krilla or comemo, move the [patches for krilla](../krilla/README.md) or the [patches for comemo](../comemo/README.md) too.
5. Run the tests of Typst, then save the patches, as above. The script writes the new version and its digests into `crates.txt`.
6. Change the version of all Typst crates in the root `Cargo.toml`, and run the tests of Presswork.
7. If a test in `crates/presswork-typst/tests/hanging_punctuation.rs` fails, do not change its expected values. Add a patch that gives back the hanging punctuation of 0.15.1 ([D409](../../docs/src/design/decisions.md)).
