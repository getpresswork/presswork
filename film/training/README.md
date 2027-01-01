# The training videos

Each training video has a length of 60 seconds and teaches one task in Presswork, from the first click to the result. The captions show the steps, and there is no voice. Each window is the real application, with the book of [the film](../README.md).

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
| `--music FOLDER` | Uses the local copy of the music in this folder. It must have the correct digest |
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
| `training.json` | The list of the videos in their order, and the look, the camera, and the music for all of them |
| `training.py` | Does the steps in their order and examines each video |
| `lesson.py` | Draws the captions and calculates the camera |
| `make` | Installs the Python packages and starts `training.py` |

The scripts are in `crates/presswork/src/training`, with one file for each video. `training.rs` has the parts that they share. The recorder and the other drawing tools are the ones of the film.

## Add a video

1. Write a file in `crates/presswork/src/training` with two functions. `stage` prepares the application, and `course` lists the steps. Use `start.rs` as an example.
2. Add its name to `lessons!` in `training.rs`, and add a line to `videos` in `training.json`. `guide` is a page of the guide and a heading on it.
3. Run the tests. They tell you if the steps need too much time or too little time.
4. Run `bash film/training/make NAME --sheet`, and look at the sheet and the video.

A script has these steps:

- `says(caption)` starts a step. `{message-id}` stands for the words of the application, `**words**` is the name of a control, and `[Ctrl+A]` is a key.
- `near(targets)` moves the camera to these things, and `far()` shows the complete window. `near_files_and_text()` and `near_text_and_pages()` are the two usual places. Without one of them, the camera stays. The camera goes as near as the things permit, and no edge of its picture cuts words.
- `clicks(target)`, `clicks_on(message_id)`, `pushes(key, held)` and `writes(text)` are the work of the person.
- `points_at(target)` moves the pointer without a click.
- `gets_from_outside(message)` is an answer from outside of the window, for example the folder from the dialog of the system.
- `sees(target)` and `sees_on_the_pages(words)` are the results that must show.
- `waits(ms)` adds time for a result that needs a longer look. The time that is left goes in equal parts to the rests before and after the work of each step, so each video has exactly 60 seconds.

## Rules

- The first caption is the title of the video. The work starts after 1.5 seconds.
- A caption is a complete sentence that says what to do or what shows. It has one line, and it stays long enough for a slow reader.
- A video shows one task. It makes no claims about Presswork.
- The camera stands still before each click and before the first letter of a text.
- The pictures contain no account, address, or folder of a person.

## Music

All videos have the same piece at a low level. It is the aria of the "Goldberg Variations", BWV 988, by Johann Sebastian Bach. Kimiko Ishizaka plays it in the recording of the Open Goldberg Variations from 2012. The recording has [the license CC0 1.0](https://archive.org/details/OpenGoldbergVariations), so it is in the public domain. The license asks for no credit.

The music is not in the repository. `film/training/make` downloads it from its address in `training.json` and compares its SHA-256.
