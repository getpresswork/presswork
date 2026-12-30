# The comparison film

A film of 1 minute and 52 seconds compares the official Typst 0.15.1 with the Typst of Presswork, 0.15.1-pw. The left side always shows the official Typst, and the right side shows the Typst of Presswork. The film shows the time after one changed word, the time to open a book, the memory, the faults on the pages, and PDF/X. A table at the end has all results, and one of them is better in the official Typst. There is no voice.

## Make the film

1. Use Linux on an x86-64 computer with 16 GB of memory and 25 GB of free disk space.
2. Install the Rust toolchain, Python 3.12 to 3.14, ffmpeg 6.1.1, Xvfb, openbox, xdotool, and xclip.
3. Commit your changes. The official side comes from the last commit.
4. Close all other large programs. The race needs 10 GB of free memory, and other work on the computer makes its times longer.
5. Run this command:

   ```sh
   bash film/compare/make
   ```

The film is then `target/film/presswork-typst-comparison.mp4`. The file with the same name and the end `.txt` contains the result of each check. All other files of the work are in `target/film/compare`.

| Option | Use |
| --- | --- |
| `--rate N` | Makes a fast look with N pictures for each second, in `presswork-typst-comparison-look.mp4` |
| `--small` | Makes the pictures half as large |
| `--jobs N` | Draws N pictures at the same time. Each one needs 0.8 GB of memory |
| `--measure` | Measures all times, the memory, and the faults again, and writes them to `facts.json`. It makes no film |
| `--programs FOLDER` | Uses the programs in this folder and builds nothing |
| `--sources FOLDER` | Uses the local copies of the downloads in this folder. They can have any name, but they must have the correct digests |
| `--scenes FOLDER` | Uses the recorded scenes `space`, `guides` and `versions` in this folder |
| `--race FOLDER` | Uses the pictures of a race that this command recorded before |
| `--test` | Runs only the tests of these tools |

The folder for `--programs` contains `presswork`, `presswork-official` and `presswork-cli`. For `--measure`, it also contains `engine_times` and `engine_times-official`.

## Steps

1. The command downloads the official release of Typst, the text of Gibbon, the source of Python, the color profile, and the music. It compares the SHA-256 of each file.
2. It builds Presswork two times: with the Typst of Presswork, and with the engine of the official Typst.
3. It makes the books and typesets them with both programs.
4. It counts the faults on the pages. If a count is not the same as in `facts.json`, it stops.
5. It runs the commands that the film shows for PDF/X, and compares their output with the words in the film.
6. It records both applications while they show one new word in the largest book.
7. It draws the pictures and examines the finished film.

## Two sides

| Part of the film | Official Typst | Typst of Presswork |
| --- | --- | --- |
| Pages, faults, and PDF/X | The program from the official release | `presswork-cli` |
| Times, memory, and the race | Presswork with the engine of the official Typst | Presswork |

The engine of the official Typst is the Typst of Presswork with two changes:

- The patches 0001, 0002, 0020, 0026 to 0032, 0034, and 0038 for Typst and the patch for comemo are not in it. These are the patches for speed and memory.
- The project has the setting `typst-corrections = false`. This setting gives the pages of the official Typst.

The other patches stay in it, because Presswork needs their functions. So both sides of the race are the same application, and only the engine is different.

- The time after one changed word is the median of the second to the fifth word. The first word does not count, because it also fills the cache of the engine.
- The time ends when the new pages are ready. The checks of Presswork after that do not count.
- The memory is the largest value that Linux gives for the process.
- The two programs run in turn, three times for each book. The largest book runs one time.
- The race also contains the time that the application needs to draw the page. So its times are longer.

## The numbers

`facts.json` contains each number of the film, the date, and the computer. The film does not use a new time from the computer that makes it. It shows the recorded pictures at the times in `facts.json`, so a slow computer makes the same film.

To measure again:

1. Run `bash film/compare/make --measure`. This can take one hour.
2. Compare the words in `arrangement.json` with the new `facts.json`. A name in braces, for example `{word-largest-official}`, gets its number from there. Some captions contain a number as a word, for example "more than 5,000 pages".
3. If a fault moves to a different page, correct the page and its mark in `arrangement.json`.
4. If a version is different, correct `versions` and `typst_tests` in `facts.json`. The second one is the number of tests that Typst itself has.
5. Make the film and look at all of it.

## Files

| File | Content |
| --- | --- |
| `arrangement.json` | The music, the shots, their captions, and the moves of the camera. Its times are beats of the music, and its places on pages are points |
| `facts.json` | The measured numbers |
| `typst/` | The page design of the books, and the two example pages |
| `make` | Installs the Python packages and starts `compare.py` |
| `compare.py` | Does the steps in their order |
| `sources.py` | Downloads the files and compares their digests |
| `programs.py` | Builds the programs and typesets a book |
| `books.py` | Makes all books and example pages |
| `gibbon.py` | Changes the text of Gibbon to Typst |
| `handbook.py` | Makes the test books |
| `sheets.py` | Reads the lines of a page and draws it |
| `faults.py` | Counts the faults |
| `terminals.py` | Compares the shown commands with a real run |
| `race.py` | Records the two applications |
| `times.py` | Measures times and memory |
| `arrangement.py` | Reads `arrangement.json` and changes beats to seconds |
| `canvas.py` | Draws words, boxes, marks, and shadows |
| `boards.py` | Shows a part of a page or of a recorded window |
| `shots.py` | Draws each picture |
| `tune.py` | Makes the sound |
| `render.py` | Writes the film and examines it |
| `requirements.txt` | The version and the digests of PyMuPDF. It is only a tool for this film. Its license is the AGPL, so Presswork does not contain it |

The program that measures the engine is `crates/presswork-typst/examples/engine_times.rs`.

The film also uses these parts of [the first film](../README.md): its book, its ground, its soft moves, its check of the metadata, and the recorder of its scenes.

## Rules

- Each number and each word about Typst comes from a real run. The film also shows the result that is better in the official Typst.
- The film makes fun of no program. It names the official Typst and its version, and nothing more.
- Both sides show the same document at the same time and in the same size.
- An amber mark shows a place on the official side. A blue mark shows the same place on the side of Presswork.
- A caption is a complete sentence or the title of a chart. It states one fact that the picture shows.
- Each shot starts on a beat, and two shots change with a cut.
- The pictures and the files contain no account, address, or folder of a person.

## Books

| Book | Text | License |
| --- | --- | --- |
| Gibbon, 875 pages | "The Decline and Fall of the Roman Empire", volume 1, from [Project Gutenberg](https://www.gutenberg.org/ebooks/731), number 731, with all footnotes of that edition | Public domain |
| A Candle | "The Chemical History of a Candle" by Michael Faraday, the book of the first film | Public domain |
| Test books, 281 to 5,014 pages | New sentences with the words of the documentation in Python 3.13 | Python Software Foundation License. The film does not show these pages |

These parts are examples that this project made for the film:

- **The test books.** They have many figures, tables, equations, references, and citations. Their sentences have no meaning. The book of 792 pages has more complicated figures and fewer citations.
- **The start of one chapter in the largest book.** It has the words of Faraday, so that the film shows a text that a person can read. Its citations go to invented works.
- **The page with the table of the emperors, and the page with the list of contents.** The text before them is from Gibbon. Its length puts the title at the end of the page.
- **The footnote at the title "On Platinum".** In the book of Faraday, this note is on a different line.
- **The list of engravings.** The book of the first film does not have this list, and its figures do not float.
- **The page design of all books.**

The measured books had the text of a slightly different Python library. So the test books of this command have the same form and almost the same size, but not the same sentences.

## Music

The music is "Four Beers' Polka" by Kevin MacLeod. Its license is [Creative Commons Attribution 4.0](https://creativecommons.org/licenses/by/4.0/). The last picture of the film contains the credit. Also write this line next to the film:

> Music: "Four Beers' Polka" by Kevin MacLeod (incompetech.com), licensed under Creative Commons: By Attribution 4.0

The film uses two parts of the recording and joins them on a beat. `music` in `arrangement.json` has the first beat, the speed, and the two parts. The music is not in the repository.
