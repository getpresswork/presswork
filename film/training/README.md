# The training videos

Each training video has a length of 60 seconds and teaches one task in Presswork, from the first click to the result. The captions show the steps. The videos are without sound. Each window is the real application, with the book of [the film](../README.md).

## Make the videos

1. Use Linux with the Rust toolchain, Python 3.12 to 3.14, and ffmpeg 6.1.1. Ubuntu 24.04 has the correct ffmpeg.
2. Run this command:

   ```sh
   bash film/training/make
   ```

The files are then in `target/film/training`. To make only some of the videos, write their names, for example `bash film/training/make start`.

| Option | Use |
| --- | --- |
| `--rate N` | Makes a fast look with N pictures for each second |
| `--sheet` | Also writes a picture with one frame for each 2 seconds |
| `--keep` | Keeps the recorded pictures until the next video |
| `--kept` | Uses the pictures that `--keep` kept, with the same rate. This is fast when only the look changes |
| `--test` | Runs only the tests of these tools |

Each video has these files:

- `NAME.mp4` is the video.
- `NAME.jpg` is the picture that a web page shows before the video starts.
- `NAME.json` has the title, the page of the guide, and each step with its time.
- `NAME.framemd5` has the digest of each picture. Two runs on the same version make the same digests.

## Changes of the application

- A script is a list of steps for the real application. It finds each control by its widget id or by the message id of its words, so a control can move.
- A caption takes the name of a control from the message of the application. If the name changes, the caption changes too.
- Each script is also a test in the usual test run, without pictures. If a step does not find its control, or if its result does not show, the test prints the name of the video and the caption of the step. This command runs only these tests:

  ```sh
  cargo test --package presswork --locked --lib training::
  ```

- The workflow `Training videos` runs after each release. It makes all videos again, adds them to the release, and starts the workflow for the website. By hand, start it with the tag of a release.
- The website shows each video on its page of the guide, below the heading in `training.json`.

## Files

| File | Content |
| --- | --- |
| `training.json` | The list of the videos in their order, and the look and the camera for all of them |
| `training.py` | Does the steps in their order and examines each video |
| `lesson.py` | Draws the captions and calculates the camera |
| `make` | Installs the Python packages and starts `training.py` |
| `package` | The invented package of the team for the video about packages |

The scripts are in `crates/presswork/src/training`, with one file for each video. `training.rs` has the parts that they share. The recorder and the other drawing tools are the ones of the film.

## Add a video

1. Write a file in `crates/presswork/src/training` with two functions. `stage` prepares the application, and `course` lists the steps. Use `start.rs` as an example.
2. Add its name to `lessons!` in `training.rs`, and add a line to `videos` in `training.json`. `guide` is a page of the guide and a heading on it.
3. Run the tests. A test fails if the steps need too much time or too little time.
4. Run `bash film/training/make NAME --sheet`, and look at the sheet and the video.

A script has these steps:

- `says(caption)` starts a step. `{message-id}` stands for the words of the application, `**words**` is the name of a control, and `[Ctrl+A]` is a key.
- `near(targets)` moves the camera to these things, and `far()` shows the complete window. `near_files_and_text()`, `near_text_and_pages()` and `near_pages()` are the usual places. Without one of them, the camera stays. The camera goes as near as the things permit, and no edge of its picture cuts words.
- `clicks(target)`, `double_clicks(target)`, `right_clicks()`, `clicks_on(message_id)`, `clicks_tool(widget_id)`, `pushes(key, held)` and `writes(text)` are the work of the person. `clicks_tool` is for a button that has only a picture, so its name shows first.
- `chooses(value)` clicks the row of the open list with this value.
- `drags(thing, place)` moves a thing to a different place while the button stays down.
- `points_at(target)` moves the pointer without a click.
- `gets_from_outside(message)` is an answer from outside of the window, for example the folder from the dialog of the system. `with(|script| script.works(function))` does the same with a function that changes the application, for example with the answer of a server. The recorder does not run Python, so a script also sends the results of the Python tests.
- `sees(target)` and `sees_on_the_pages(words)` are the results that must show.
- `with(|script| …)` adds a step of the recorder, for example `scrolls_to_page(page, ms)`.
- `waits(ms)` adds time for a result that needs a longer look. The time that is left goes in equal parts to the rests before and after the work of each step, so each video has exactly 60 seconds.

A target is one of these things:

| Target | Place |
| --- | --- |
| `Id(widget_id)` | The widget with this id |
| `Words(words)` | The text or the button with these words. `words(message_id)` takes them from the application |
| `Field(words)` | The text field that contains these words, or shows them while it is empty |
| `Control(label)` | The list on the right of a label. For a text field, use `Field`. `control(message_id)` takes the label from the application |
| `Choice(value)` | A row of the open list at the pointer. The message of the row has this value |
| `InText(words)`, `AfterText(words)` | Words in one row of the editor, and the place after the last one |
| `In { id, x, y }` | A place in a widget, as a share of its width and its height |
| `Near { words, x, y }` | A place at this distance from the center of the words |
| `EmptyLine` | The empty line at the end of the text in the editor |
| `OnPages(words)` | Words on the pages of the preview. The pointer stops below them |

## Rules

- The first caption is the title of the video. The work starts after 1.5 seconds.
- A caption is a complete sentence that says what to do or what shows. It has one line, and it stays long enough for a slow reader.
- A video shows one task. It makes no claims about Presswork.
- While the page shows a change, the words on it are easy to read. Use `near_text_and_pages()` or `near_pages()`.
- The camera stands still before each click and before the first letter of a text.
- The pictures contain no account, address, or folder of a person.
