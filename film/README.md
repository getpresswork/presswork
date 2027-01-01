# The Presswork film

A film of 2 minutes and 57 seconds shows 60 functions of Presswork at work on one real book. In the main part, 20 shots go from the first words of a chapter to the facing pages of the book. A fast part then shows 40 other functions, and the film ends with the name of the next version. The captions and the music carry the film, and there is no voice. Each window is the real application.

A second film compares the official Typst with the Typst of Presswork. Its tools are in the folder `compare`, and `compare/README.md` describes how to make it. The training videos in the folder `training` use the recorder and the drawing tools of this film.

## Make the film

1. Use Linux with the Rust toolchain, Python 3.12 to 3.14, and ffmpeg 6.1.1. Ubuntu 24.04 has the correct ffmpeg.
2. Run this command:

   ```sh
   bash film/make
   ```

The film is then `target/film/presswork.mp4`. The file `presswork.txt` next to it contains the result of each check, and `presswork.framemd5` contains the digest of each picture.

| Option | Use |
| --- | --- |
| `--shot SCENE` | Makes only this shot with its part of the music, for example in `write.mp4`. Use `wall` or `end` for the last parts |
| `--rate N` | Makes a fast look with N pictures for each second, in `presswork-look.mp4` |
| `--small` | Makes the pictures half as large |
| `--twice` | Makes the film two times and compares all pictures and the sound |
| `--music FOLDER` | Uses the local copies of the music in this folder. They must have the correct digests |
| `--scenes FOLDER` | Records the pictures in a new folder `scenes` in this folder, and not in `target/film` |
| `--keep` | Keeps the recorded pictures. All scenes together need approximately 1.6 GB |
| `--test` | Runs only the tests of these tools |

The workflow `Film` makes the film two times on GitHub and keeps it as an artifact for 14 days. Start it by hand.

## Files

| File | Content |
| --- | --- |
| `film.json` | The length, the look, the music, the shots, the moves of the camera, and the captions. No other file of the arrangement contains a number for one shot |
| `book/` | The book in the film |
| `sources/` | The text of the source that some scenes quote |
| `make` | Installs the Python packages and starts `build.py` |
| `build.py` | Does the steps in their order |
| `sound.py` | Gets the music and sets its level |
| `plan.py` | Reads `film.json` and finds its faults |
| `moves.py` | Calculates the soft moves and the view of the camera |
| `look.py` | Makes the ground, the shadow, the pointer, and the words |
| `pages.py` | Draws the pages in front of the window, and the leaf that turns |
| `window.py` | Draws the recorded window with its shadow and the pointer |
| `draw.py` | Puts all parts in each picture |
| `check.py` | Examines the finished film |
| `requirements.txt` | The versions and the digests of Pillow and numpy |

The recorder is in `crates/presswork/src`: `film.rs` records, `film_stages.rs` prepares the application, and `film_colleague.rs` is the invented colleague. The other files contain the scenes: `film_scenes.rs` for the text, `film_sources.rs` for the sources, `film_proofs.rs` for the pages and the exports, `film_team.rs` for the work of the two writers, and `film_clips.rs` for the rest of the fast part. These files are only for tests.

## Rules

- The window stands on a calm ground: paper in a soft light, with a large and soft engraving from the book. The caption has one place below the window.
- The camera goes near the place of the action. Each move has a soft start and a soft stop, and the camera goes back a little on a long way.
- The camera stands still for 0.3 seconds before each click and before the first letter of a text. The place of the click is in the picture and not at its edge.
- The result of an action shows while the camera looks at its place.
- While the camera stands still, no edge of the picture cuts a clear word. The dark part behind a dialog or around a result can have cut words.
- Two shots change with a cut. The camera can be on its way at the cut, but no picture goes slowly into the next one. Only the end card comes slowly.
- Each effect shows something: the window becomes darker around a result, a ring shows a click, and a page comes out of the window when the page is the subject.
- A shot shows one small task and its result. The task has started when the shot starts. The picture never stands still for more than 1.5 seconds, except on the end card.
- A shot starts with a strong note of the music. A screen of the fast part starts with a beat.
- The fast part has four forms: one window, two parts of windows, four parts of windows, and a strip that goes through the picture. Each function has its own label, and it stays for 1.2 seconds or more.
- In a group of parts, one part works after the other, so there is one place to look at.
- A part of a window shows only the place where the function works. Its letters have 21 pixels or more.
- A function counts only if the film shows it at work with its result.
- The pointer has a soft start and a soft stop. It shows only while it does something.
- A caption is a complete sentence that states one fact, and the application shows this fact. It stays for 4 seconds or more. A label is the name of a function.
- The film changes one time from the light theme to the dark theme. No more than two hard changes of brightness occur in one second.
- The pictures and the files contain no account, address, or folder of a person. The two writers and the server `books.example` are invented.
- The status bar shows no compile time, because this time is different in each run. The real application shows it.
- Some scenes hold the pages after an edit, until the camera looks at them. The real application shows them earlier.

The model is the presentation of Things by Cultured Code: a calm window on a plain light ground, and one piece of work that a person can follow. The film uses no picture, sound, or text of the model.

## The book

The book is "The Chemical History of a Candle", six lectures by Michael Faraday, edited by William Crookes. It is in the public domain.

- The words come from [the text of Project Gutenberg](https://www.gutenberg.org/ebooks/14474), number 14474.
- The 38 engravings come from [a scan of the edition of 1908](https://archive.org/details/chemicalhistoryo00faraiala) by Chatto & Windus.

These parts are not in the source:

- The page design is new. The figures have the numbers of the source, but some of them are at the nearest paragraph end.
- `ebook.typ` starts the e-book. It has the text of `main.typ` without the page design, because an e-book has no pages.
- `plates.yml` contains a short description of each engraving. The Structure panel shows it, and the page does not.
- The five tables have captions and header words.
- Lecture VI contains one displayed equation. It repeats the numbers of the paragraph before it.
- Some paragraphs have a small letterspacing. Presswork found their loose lines and gave the corrections, but one paragraph of lecture V has a value set by hand. The layout then has no problem.
- These parts are only in the scenes:
  - in the text: the notes of the writer, the words with a fault, the house style, the index with its marks, the citations and the notes about Hooke, and the reference to a table.
  - in the work of the writers: the comments, the suggestions, the messages, the tasks, the revisions, the steps of the edit history, and their dates.
  - in the exports: the profiles, the cover with its text, the proof links with their address, and the numbers of the book. `978-3-16-148410-0` is the usual example of an ISBN.
- The scene about wide spaces removes one correction before it starts.
- The scene about spelling uses a small dictionary with the words of the chapter.

The other sources in the film are real books:

- The quotation from a PDF is from page 105 of "Micrographia" by Robert Hooke (London, 1665). `sources/micrographia.typ` is a new setting of a part of this page, with the words of [the text of Project Gutenberg](https://www.gutenberg.org/ebooks/15491), number 15491.
- One search result is from page 58 of "Elements of Chemistry" by Antoine Lavoisier, translated by Robert Kerr (Edinburgh, 1790). Its words come from [the text of Project Gutenberg](https://www.gutenberg.org/ebooks/30775), number 30775.
- The server is not there during the recording. The recorder gives its answers, for example the search results and the result of a quotation check. Each answer has the form that the application gets from the real server.

## Music

The film uses the overture to "The Marriage of Figaro", K. 492, by Wolfgang Amadeus Mozart. It is a Musopen recording from 2012.

- The recording is in the public domain. Its [page at the Internet Archive](https://archive.org/details/musopen-dvd-in-lossless-flac-format) has the Public Domain Mark 1.0.
- The mark asks for no credit. As a courtesy, write this line next to the film: "Music: W. A. Mozart, overture to The Marriage of Figaro (Musopen recording)".

The overture is longer than the film. `film.json` has six parts of it, from the start to the last chord. The beat goes on at each joint. The parts keep their speed, and each one goes into the next one in 0.03 seconds. The quiet passages stay quiet, because the command changes only the level of the complete piece.

The music is not in the repository. `film/make` downloads it from its address in `film.json` and compares its SHA-256. If the address does not operate, give a folder with a local copy with `--music`.

To use a different piece:

1. Make sure that its license permits a film on social media.
2. Change `music` in `film.json`. `parts` contains the start and the end of each part of the recording, in seconds.
3. Change `length`, and set each `start` to a strong note.
4. Run `bash film/make --rate 10 --small`. The checks compare the start of each shot with the nearest strong note.

## The data of the film

All times are in milliseconds, and all places in the window are in units of the application.

- `rate`, `length` and `frame`: the pictures for each second, the length, and the size.
- `ground`: the color, the light, and the engraving behind the window. `depth` sets how much the ground follows the camera.
- `window`: the size of the application window, the pixels for each unit in the recording and in the film, the corners, and the shadow. `focus` is the place in the picture to which the camera looks.
- `caption`: the fonts, the sizes, the color, and the place of the words. A near window ends at `floor`.
- `slide`: the length of the change when a new screen of the fast part pushes the last one away.
- `spot`: the color, the strength, and the soft edge of the darker area around a result.
- `shots`: the scene in the recorder, the start, and the caption. A shot ends where the next one starts.
  - `camera` is a list of moves: the time, the length, the place in the window, and the zoom. A negative time is before the start of the shot. A move with the length 0 is a cut in the shot, and the pointer ends there.
  - `spots` is a list of clear places: the time, the length, and the box that does not become darker.
  - `lift` brings pages out of the window: the times, their box in the window, their places in the picture, and the pages that turn. No page shows below `edge`.
- `forms`: the sizes and the places of the parts of windows in the fast part. `letters` is the smallest size of the important words in the window.
- `rush`: the screens of the fast part. A screen has a form, a start, and its scenes in `clips`.
  - In the form `window`, the camera goes from the view `from` to the view `to` in the time of `move`.
  - In the other forms, `view` is the place and the width of the part of the window. `pan` moves the part: the time, the length, and the new place and width.
  - `delay` starts a scene after its screen. `enter` is the direction of a push. `wipe` changes the theme.
- `wall`: the scenes in their order on the wall, and the times of the camera. A scene can come from the shots or from the fast part.
- `end`: the last card with the icon and its lines. A line has its words, its size, and its place.

## Write a scene

A scene has a name, a stage, and a script. The stage is a function that makes the application before the first picture. The script is a list of steps on a clock:

- `films()` starts the pictures. The steps before it only prepare the window.
- `at(ms)` sets the time of the next step. `wait(ms)` adds time.
- `tell(message)` sends a message to the application. `works(function)` calls a function of the application.
- `holds_pages()` keeps the pages as they are, and `shows_pages()` compiles the text and shows the new pages.
- `shows_tip()` shows the tip of the thing below the pointer.
- `focus(id)` moves the keyboard focus. `selects_all()` selects the content of a field.
- `types(text, pace)` types text. The pace is the time between two keys in milliseconds. After a full stop and after a new line, there is a short rest.
- `moves(target, ms)` moves the pointer on a soft curve. A target is a place in the window, a widget id, the words on a button, or a place near words. `leaves()` takes the pointer away.
- `press()`, `release()` and `click()` use the left button. `scrolls(distance, ms)` turns the wheel softly.
- `colleague_stands_after(words)` and `colleague_types(text, pace)` let the second writer work in the shared chapter. `colleague_does(errand)` also gives the answer of the server to a new comment.

The recorder uses a fixed clock. A slow computer gives the same pictures as a fast computer. The caret does not blink. The recorder makes no connection to the network. It stops if the text has an error for one second, because the application then shows a message that the recorder cannot show. It draws a new picture only when something can be different.

Each scene is an ignored test. This command records one scene in `target/film/write`:

```sh
cargo test --package presswork --locked --lib record::write -- --ignored
```

- `PRESSWORK_FILM` is a different folder for the pictures.
- `PRESSWORK_FILM_RATE` is a different number of pictures for each second.

The folder of a scene contains each different picture of the window, the pages that the film shows alone, and `track.json`. This file contains the file, the place of the pointer, and the place of the pages for each picture of the film. It also lists the pictures that show a new letter or the effect of a message.
