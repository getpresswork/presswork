# The Presswork film

A film of 60 seconds shows a book from the first line to the proof. Captions and music carry the story, and there is no voice.

## Form

| Version | Size | Pictures for each second |
| --- | --- | --- |
| Desktop | 1920 by 1080 | 60 |
| Phone | 1080 by 1920 | 30 |

- The music has 120 beats for each minute. So one bar takes 2 seconds, and the film has 30 bars. If the final music has a different speed, the bars stay and the times change.
- Each cut is plain and sits on a beat. Each shot moves from its first picture.
- Both versions use the same times. Each version has its own arrangement.

## Scenes

| Bars | Seconds | Picture | Caption | State |
| --- | --- | --- | --- | --- |
| 1 to 3 | 0 to 6 | Each beat adds a window of a different tool. The windows are an editor, a LaTeX log, a PDF file, a reference list, a task sheet, and an email with corrections | One book. Nine windows. | Ready to make |
| 4 | 6 to 8 | All windows close. One Presswork window opens | One workbench. | Waits for the animations |
| 5 to 7 | 8 to 14 | A person types a paragraph, and the page follows each key | The page follows your text. | Ready to make |
| 8 | 14 to 16 | A click on the page moves the cursor to the source | Click the page to find the source. | Ready to make |
| 9 to 10 | 16 to 20 | The table form and the equation form make their code | Tables and equations from a form. | Ready to make |
| 11 to 14 | 20 to 28 | A library book opens in a second window. A selected sentence becomes a quotation with its page number | Quote a source with its page. | Waits for the PDF reader and the windows |
| 15 to 17 | 28 to 34 | Two cursors write in one chapter. A suggestion is accepted | Write together. | Ready to make |
| 18 to 19 | 34 to 38 | A task moves over the board | Plan the book next to the book. | Ready to make |
| 20 to 22 | 38 to 44 | The typesetting report marks a loose line, and an edit corrects it | Find the loose lines. | Ready to make |
| 23 to 26 | 44 to 52 | A reader opens a proof link on a phone and comments. The comment arrives in the inbox | Send proofs as a link. | Ready to make |
| 27 to 28 | 52 to 56 | The export makes a PDF file for print, and the window changes to dark | Ready for the printer. | Waits for the animations |
| 29 to 30 | 56 to 60 | The icon and the name | Presswork. Free and open source. | Ready to make |

## Rules for the pictures

- Presswork draws its own pictures, one step after the other. No screen recorder runs, so no picture is missing.
- The pointer is data. The film draws it later, so it is sharp in both sizes.
- The book in the film is a handbook for printers that belongs to this project. The names of all persons are invented.
- Each message of a different tool comes from a real run. The film makes fun of no tool.
- The pictures and the files contain no real name, account, address, or folder.

## Recorded scenes

The recorder makes the raw pictures of the scenes that need Presswork itself. Each scene has a desktop version and a phone version.

| Bars | Scene | Length | Phone window |
| --- | --- | --- | --- |
| 5 to 7 | `typing` | 6 seconds | Editor and page |
| 8 | `click` | 3 seconds | Editor and page |
| 9 to 10 | `table` | 4 seconds | Editor and page |
| 9 to 10 | `equation` | 4 seconds | Editor and page |
| 15 to 17 | `together` | 6 seconds | Editor only |
| 18 to 19 | `board` | 4 seconds | Plan |
| 20 to 22 | `typeset` | 6 seconds | Typesetting report |
| 23 to 26 | `inbox` | 4 seconds | Editor only |

- Each scene is a little longer than its bars, so the cut has some space.
- The recorder does not make the proof link on the phone of the reader. That page comes from the server of the team.
- The recorder does not make the windows of the different tools or the icon. The film makes them in a different way.

## Write a scene

The scenes are in `crates/presswork/src/film_scenes.rs`. The recorder is in `crates/presswork/src/film.rs`. Both files are only for tests.

A scene has these parts:

- `name`: the name of the folder and of the test.
- `length`: the time of the scene.
- `phone`: the window for the phone version. `PHONE` shows the editor and the page. `PHONE_EDITOR` closes the page and makes the text larger.
- `stage`: a function that makes the application before the first picture. It can open a project folder, or it can connect to an invented server with a colleague.
- `script`: a function that gives the steps on a clock.

A script is a list of steps. Each step has a time from the start of the scene:

- `at(ms)` sets the time of the next step. `wait(ms)` adds time.
- `tell(message)` sends a message to the application.
- `focus(id)` and `unfocus()` move the keyboard focus.
- `types(text, pace)` types text. The pace is the mean time between two keys in milliseconds. A fixed pattern changes the time of each key, so the rhythm is natural and the same in each recording.
- `moves(target, ms)` moves the pointer on a soft curve. A target is a place in the window, a place on the page, a widget id, or the words on a button.
- `press()`, `release()` and `click()` use the left button.
- `colleague_stands_after(words)` and `colleague_types(text, pace)` let the colleague Bob write in the shared chapter.

The recorder uses a fixed clock. A slow computer gives the same pictures as a fast computer. The window shows no tooltip, and the caret does not blink.

## Record a scene

Each scene is an ignored test. This command records the scene `typing`:

```
cargo test --package presswork film_scenes::record_typing -- --ignored --exact
```

This command records all scenes:

```
cargo test --package presswork film_scenes::record_ -- --ignored
```

The workflow `Film` records the scenes on GitHub. Start it by hand, and select one scene or all scenes. It makes a preview video of each scene, and it keeps the previews and the pictures for some days.

The pictures go to `target/film`, or to the folder in the environment variable `PRESSWORK_FILM`. Each version of a scene has its own folder, for example `typing-desktop` and `typing-phone`. The folder contains:

- `00001.png`, `00002.png`, and the other pictures. The desktop pictures are 1920 by 1080, with 60 pictures for each second. The phone pictures are 1080 by 1230, with 30 pictures for each second. The arrangement puts them in the phone picture of 1080 by 1920, together with the caption.
- `pointer.json` with the size, the number of pictures for each second, the place of the pointer in each picture, and the pictures where a click starts. The place is in pixels of the picture. `held` is true while the button is down. If the scene has no pointer at that time, the place is `null`.

The pictures contain no caption, no music, and no pointer.

## Order of the work

1. Agree on the story and the music.
2. Record the scenes that are ready.
3. Build the arrangement in both sizes with still pictures.
4. Record the scenes that wait.
5. Draw the film, and check the times, the sound level, and each word in the pictures.
