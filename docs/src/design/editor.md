# Editor and preview

This chapter describes how the text editor and the page preview operate.

## The reason for an own editor

The iced `text_editor` widget is good for simple forms. Presswork must have more functions:

- Remote cursors and selections of other team members.
- Edits from the network that change the text near the cursor.
- Underlines for diagnostics.
- Completion lists and tooltips.
- More cursors, folding, and find and replace.

So Presswork has its own editor. It has two parts, a pure text model and an iced widget.

## Text model

The `presswork-text` crate contains the text model. It does not use iced or Typst.

| Type | Purpose |
| --- | --- |
| `Buffer` | The text, in a ropey rope. Edits and line access stay fast in large files. |
| `Position` | A byte offset. It converts to and from lines and columns in `UTF-8` bytes, characters, and `UTF-16` units. |
| `Edit` | The replacement of one range with new text. |
| `ChangeSet` | Runs that keep or replace text, over the full text. Change sets can compose, invert, and map through other change sets. A change set can also map a position. |
| `Selection` | One or more ranges, with one primary range. |
| `Transaction` | A change set and a new selection. All changes go through transactions. |
| `History` | Undo and redo of your own edits. An edit joins the last group if it is less than 500 ms after the last edit and touches its text. |
| `Document` | A buffer, a selection, and a history. It applies transactions, undo, redo, and remote changes. |

The model maps positions through each change set. So cursors, remote cursors, diagnostics, and anchors stay at the correct text after an edit.

The buffer finds line breaks with the same rules as Typst. A line break is one of `LF`, `CR`, `CRLF`, `VT`, `FF`, `NEL`, `LS`, and `PS`.

Remote changes rebase the history. So undo changes only your own edits, also after other persons changed the text.

## Editor widget

The `presswork-editor` crate contains the iced widget. The widget does these things:

- It wraps long lines at the width of the view. Typst source contains much prose, and writers do not add line breaks in paragraphs.
- It shapes each line with cosmic-text and keeps the result in a cache. So an edit shapes only the changed lines. It draws only the visible lines.
- It shows line numbers, the current line, selections, a blinking cursor, and diagnostic underlines.
- It shows the cursors and the selections of other persons in a server document, in the color of each person. A label with the name of the person is next to the cursor, above it, or below it, and it covers no words. If all these places have words, the initials of the person show in the right margin (D402).
- A remote change does not scroll the view to your cursor. Only your own actions do that.
- Each file keeps its position when you go to a different tab, file, or workspace. When the width of the editor changes, the first line in view stays the same (D427).
- It changes keyboard, mouse, and input method events into editor commands.
- It gets syntax colors from a highlighter. The Typst highlighter uses `typst-syntax`, and it parses again only the changed part of the text.
- Files in Tom's Obvious Minimal Language (TOML), YAML, and JSON get their colors and folds from `presswork-data` (D422). Python files get them from `presswork-python-text` (D459). Other highlighters can come later, for example for BibTeX.

Each editor command is a pure function from the editor state to a transaction. So tests can run all commands without a window.

Until the project model is ready, the Write workspace shows a scratch document. Presswork does not save it.

### Keys

| Key | Command |
| --- | --- |
| Arrow keys | Move the cursor. With Shift, extend the selection. |
| Ctrl+Left and Ctrl+Right | Move to the previous or the next word. |
| Home | Move to the first text of the line. Push Home again to move to the start of the line. |
| End | Move to the end of the line. |
| Ctrl+Home and Ctrl+End | Move to the start or the end of the document. |
| Page Up and Page Down | Move by one page. |
| Backspace and Delete | Delete one character. With Ctrl, delete one word. |
| Enter | Start a new line with the same indentation. |
| Tab | Insert two spaces. |
| Ctrl+A, Ctrl+C, Ctrl+X, and Ctrl+V | Select all, copy, cut, and paste. |
| Ctrl+Z, and Ctrl+Y or Ctrl+Shift+Z | Undo and redo. |
| Ctrl+Space | Show the completions at the cursor. |
| Ctrl+Shift+Space | Show the parameters of the function at the cursor. |
| Ctrl+. | Show the corrections for the spelling or house style problem at the cursor. In a suggestion, accept or reject the suggestion. |
| Ctrl+Shift+E | Start or stop suggestion mode. |
| Ctrl+Tab and Ctrl+Shift+Tab | Go to the next or the previous file tab. |
| Ctrl+W | Close the file tab. |
| F12 | Go to the definition of the item at the cursor. |
| F1 | Open the Typst documentation next to the editor. |
| Ctrl+F | Open the find bar. |
| Ctrl+H | Open the find bar with the replace row. |
| Ctrl+Shift+F | Find text in all files of the project. |
| F3 and Shift+F3 | Go to the next or the previous result of the find bar. |
| Ctrl+D | Make a copy of the line or of the selection (D352). |
| Alt+J | Select the word at the cursor. Then add the next place of the same text. |
| Ctrl+Shift+L | Select all places of the selected text. |
| Ctrl+Alt+Up and Ctrl+Alt+Down | Add a cursor on the line above or below. |
| Escape | With two or more cursors, keep only the primary cursor. |
| Ctrl+Shift+[ and Ctrl+Shift+] | Fold or unfold the part of the text at the cursor. |

On macOS, Cmd replaces Ctrl in shortcuts, and Alt replaces Ctrl for word movement and word deletion. Cmd+Left and Cmd+Right move to the start or the end of the line. Cmd+Backspace and Cmd+Delete delete the text to the start or the end of the line.

Ctrl+Space stays Ctrl+Space, because Cmd+Space opens Spotlight. Cmd+Option+F opens the replace row, because Cmd+H hides the application. Ctrl+Cmd+F starts or stops focus mode, because macOS uses F11 to show the desktop. Cmd+Option+Up and Cmd+Option+Down add cursors. Ctrl+G replaces Alt+J. Cmd+Option+[ and Cmd+Option+] fold and unfold. Shift+Cmd+E starts or stops suggestion mode.

The Ctrl keys of the macOS text fields also operate in the editor: Ctrl+A and Ctrl+E go to the start and the end of the line, Ctrl+B and Ctrl+F move by one character, and Ctrl+H and Ctrl+D delete one character. In the Vim mode, they operate only in the Insert mode.

Click to move the cursor. Double-click to select a word, and triple-click to select a line. Drag to select text. Shift+click extends the selection.

Ctrl+click a name to go to its definition. On macOS, use Cmd+click. Alt+click adds a cursor. On macOS, use Option+click.

### Tooltips

If the mouse pointer stays on the text for half a second, the editor shows a tooltip for the item below the pointer. The tooltip comes from the embedded engine (D169). For example, it gives a short description of a function, or a length in other units. Code in a tooltip has the monospace font. The tooltip goes above the line, or below the line if there is no space above. If you move the pointer, push a key, or click, the tooltip closes.

On a word with a dotted line, the tooltip describes the spelling or house style problem and the shortcut for the corrections (D189). On a suggestion, the tooltip describes the type of the suggestion, its author, and its time (D199).

### Completion

While you type Typst code, the editor shows completions, for example after `#`. To see the completions at the cursor, also in text, push Ctrl+Space.

- The list shows the completions that start with the typed text, without a difference between capital and small letters. It shows eight items at a time.
- Up and Down select an item. Enter or Tab inserts the selected item. A click on an item inserts it. Escape closes the list.
- If a completion has placeholders, the editor selects the first placeholder. If the placeholder is empty, the cursor goes to its position. For example, `text` becomes `text()` with the cursor between the parentheses.
- A box below the list gives the description of the selected item.
- For a label after `@`, the description gives the kind of the element, its page, and its text, for example "Figure, page 4: A cat" (D174).
- If you move the cursor, the list closes.

Tooltips and completions use the text in the editor, also if it changed after the last compilation (D172).

### Function hints

While you write the arguments of a call, a box above the line shows the function and its parameters (D394).

- The current parameter has a mark. The box shows its values and one sentence about it.
- The box shows a maximum of eight parameters. The completion list has all named parameters.
- Escape closes the hint for this call. If the completion list is open, the first Escape closes the list.
- Ctrl+Shift+Space shows the hint again.
- In a content block, for example `[text]`, no hint shows.

### Corrections

Push Ctrl+. on a word with a dotted line to show the corrections in the completion list (D189, D190):

- For a misspelled word, the list shows the suggestions of the dictionary.
- In a project, the next item for a misspelled word is **Add "word" to the word list**. It adds the word to `presswork-words.txt` and does not change the text (D190). If Presswork cannot write the file, the notice bar describes the problem.
- The last item for a misspelled word is **Add "word" to the personal dictionary**, also without a project (D197). It adds the word to your personal dictionary. The word is then correct in all your projects.
- For a house style problem, the list shows the replacement of the rule.
- Enter or Tab replaces all of the marked text with the selected item. If you type or move the cursor, the list closes.
- If there are no corrections, a tooltip says so.

In a suggestion, Ctrl+. shows "Accept the suggestion" and "Reject the suggestion" (D199). If the document has more suggestions, the list also shows "Accept all suggestions" and "Reject all suggestions". These items come before the spelling corrections. Refer to [Editorial tools](editorial.md#suggestion-mode).

### Go to definition

Push F12 or Ctrl+click a name to go to the definition of the item (D173).

- The editor opens the file of the definition and selects the name in the definition. For a reference, the editor selects the element with the label. Without a project, a definition in another file gives a note with the name of the file.
- For a file name in a call, for example `image("cat.png")` or `yaml("rows.yml")`, the editor opens the file. For a citation, it opens the bibliography file at the entry of the work (D393).
- If the item is part of the Typst library, for example `text` or `calc.pow`, **Docs** opens at its page (D208). If the documentation has no page for it, a note says that it is part of the Typst library.
- If the item comes from a package of Typst Universe, for example the path in `#import "@preview/cetz:0.3.4"`, **Packages** opens at the package. A package on this computer, for example `@local/name:1.0.0`, gives a note.
- In a Python file, the editor goes to the definition in the project. If Python or an installed package has the definition, a note says so (D459).

### Python files

Completion, hints, tooltips, and problems of a Python file come from `presswork-python-ide` (D459). The editor shows them in the same way as for Typst text.

- One thread for each question asks the engine. The text of all open Python files goes with the question.
- A new edit stops the check that waits. An answer for an older revision of the text does not show.
- A fault in the engine removes it, and the next question starts a new one.

### Find and replace

Push Ctrl+F to find text in the document (D176, D177). The find bar opens above the editor. If you selected text on one line, the bar finds that text. If the selection is a result of the open bar, the bar keeps its search.

- Each result has a background color. The bar shows the number of results, for example "2 of 8". While you type, the editor selects the first result after the start of the selection.
- Enter or F3 goes to the next result. Shift+Enter or Shift+F3 goes to the previous result. After the last result, the search starts again at the top.
- **Match case** finds only text with the same capital and small letters. **Whole word** finds only full words. **Regular expression** finds a pattern, for example `\d+` for numbers. The signs `^` and `$` match at the start and at the end of each line.
- To replace text, push Ctrl+H or click the arrow at the left of the bar. **Replace** changes the selected result and selects the next result. **Replace all** changes all results in one step, and one undo restores them. With a regular expression, `$1` in the replacement gives the first group of the result. Letters after the number are text, so `$1cm` gives the first group and then `cm`.
- The results follow all changes of the text, also the changes of other persons.
- Escape closes the bar and gives the keyboard focus back to the editor.

Push Ctrl+Shift+F to find text in all files of the project (D292). The **Find in the project** icon at the left edge does the same. The panel shows the results of each file with the line number and the words around the result. A click on a result opens the file and selects the text.

- The panel searches the Typst files and the other text files, for example `works.bib`. It does not search images or `presswork.toml`. It finds the unsaved text of the open files.
- The found text has a mark in each row, and the numbers of the lines are in one column (D378).
- The button names what it does, for example **Replace 18 results**. If the replacement is empty, the button is red and shows **Delete 18 results** (D378).
- The button changes all results in all files. A notice then names the files that changed. Presswork saves a file if it had no unsaved changes before. The other files stay unsaved. You can open a file and undo the change there.
- In suggestion mode, the replacements are suggestions.

### More cursors

You can edit the text at two or more places at the same time (D178).

- Alt+click a place to add a cursor. Alt+click a cursor to remove it. Some Linux desktops use Alt+click to move windows. Then use the keys.
- Ctrl+Alt+Up adds a cursor above the first cursor, and Ctrl+Alt+Down adds a cursor below the last cursor, at the same column.
- Alt+J selects the word at the cursor. Push Alt+J again to add the next place of the same word. If you selected the text in a different way, Alt+J also finds the text in longer words. Ctrl+Shift+L selects all places at one time. These keys find only text with the same capital and small letters.
- Typing, deletion, new lines, and movement apply at each cursor. A new line keeps the indent of its own line.
- If you paste the same number of lines as there are cursors, each cursor gets one line. Otherwise, each cursor gets all of the text.
- Escape keeps only the primary cursor. The primary cursor is the cursor that you added last. Undo restores all the cursors.
- A click without Alt, the find bar, completion, and go to definition use the primary cursor and go back to one cursor.

### Folding

You can fold parts of the text to hide them (D179).

- A heading folds its text until the next heading of the same level or a higher level. A block in brackets, a raw block, an equation, and a comment fold the lines between their first line and their last line.
- Move the mouse pointer over the line numbers to see an arrow next to each part that can fold. Click the arrow to fold the part. Push Ctrl+Shift+[ to fold the part at the cursor.
- A folded line shows an arrow that points to the right and a box with three dots after its text. To unfold the part, click the arrow or the box, or push Ctrl+Shift+] on the line.
- The arrow keys go over folded text. The cursor can also go into folded text in a different way, for example from the find bar or from a click in the preview. Then the text unfolds.
- Folds move with the changes of the text. Presswork does not keep the folds after you close the document.

### Syntax colors

Each syntax color is a design token. Tests make sure that each color has a contrast ratio of 4.5:1 or more. This applies on the page, on the current line, and on the selection.

| Role | Typst syntax |
| --- | --- |
| Keyword | Keywords, for example `let`, `set`, and `show`, and list markers |
| Function | Function names |
| String | Strings and raw text |
| Number | Numbers and math delimiters |
| Operator | Operators and punctuation |
| Reference | Labels, references, links, escapes, and interpolated values |
| Comment | Comments, in italic |
| Error | Syntax errors |

Strong text, headings, and terms are bold. Emphasis is italic.

## Scripts and input

- The editor supports bidirectional text, for example Arabic or Hebrew mixed with Latin text. The cursor moves in the visual sequence of the line.
- The editor supports the input methods for Chinese, Japanese, and Korean, with the composition text in the line.
- Line breaks, word selection, and cursor movement follow the Unicode rules for each script.

## Vim mode

An optional Vim mode gives the Vim keys and modes for movement and edits. The Vim commands are editor commands. So they also make transactions, and undo operates in the same way.

The Vim mode does these things (D279):

- It has the modes Normal, Insert, Visual, and Visual line. The status bar shows the mode.
- It has the usual operators, motions, counts, and text objects, one register, and `.` to repeat the last change of the Normal mode. The text objects include the Typst delimiters `$`, `*`, and `_`.
- `j` and `k` move by lines of the source. `gj`, `gk`, and the arrow keys move by rows on the screen.
- `/`, `n`, and `N` use the find bar. Enter closes the bar and goes back to the text.
- The shortcuts with Ctrl do not change, except Ctrl+R for redo and Ctrl+[ for Escape.
- Outside the Insert mode, input methods are off, and a letter of a different script operates as the Latin letter on the same key.
- Macros, marks, named registers, block selection, and the `:` commands come later, if users ask for them.

## Preview widget

The `presswork-preview` crate contains the page preview. The preview does these things:

- It shows pages in a vertical list, or as spreads of facing pages for books.
- It shows only the visible pages, and it keeps a cache of rendered images.
- It can show guides: margins, bleed, trim box, and baseline grid.
- In the Review workspace, reviewers use it to attach comments to an area of a page.

In milestone 1, the preview does these things:

- The Write workspace shows the editor on the left and the preview on the right.
- After each change to the text, the engine compiles the text again. The status bar shows the duration of the last compilation. If the last compilation has errors, it shows the number of errors in place of the duration (D377).
- By default, the pages fill the width of the preview. The zoom buttons change the zoom from 25% to 400%, and they start from the size that the pages have. A person can also type the number between the buttons (D487). If the pages are wider than the preview, you can scroll to the left and to the right.
- If the text has errors, the preview continues to show the last pages without errors. A bar above the pages shows the first error, its file, and its line. The bar says that the pages are from the last correct text (D377).
- A button in the toolbar of the preview opens the preview in its own window, for example on a second screen. The editor then uses the full width of the main window. To show the preview beside the editor again, close the preview window or click its button. If you close the main window, Presswork closes.

In milestone 2, the preview also does these things (D180):

- The **Spreads** button (a book) shows facing pages side by side, as in a printed book. The first page is a right-hand page alone. Then each spread has the next page on the left and the page after it on the right. Fit width then fits two pages.
- The **Thumbnails** button (a panel at the left of the toolbar) shows small images of all pages at the left of the preview. Click a thumbnail to scroll the preview to its page. The thumbnail of the page in the middle of the preview has the accent color.
- The **Guides** button (a frame) shows the bleed around each page and a line at the trim box, where the printer cuts the page (D181). It also shows a line around the text area, inside the margins (D375). So you see the content that goes into the bleed. When you switch the guides on or off, the preview draws the visible pages again with or without the bleed (D202). If the document has no bleed, the guides show no bleed and no trim line. If the project has a baseline grid, the guides also show the grid lines (D195). The guides need the built-in Typst engine. The preview does not show the text area yet.
- The **Problems** button (a warning triangle) shows or hides the problem marks (D191). After each compilation with pages, the preview puts a box in the warning color around each problem of the typesetting QA report. It puts a box in the error color around each preflight problem. If the mouse pointer stays on a box for half a second, a tooltip describes the problem. The marks are on by default. They need the built-in Typst engine.
- The **Comment on the page** button shows for a document on a server (D293). While it is on, a click on a word or a picture of the page starts a ticket on it. If the text of the page has no place of its own in the source, the ticket belongs to the nearest text that has one, and it shows the words of the page (D445). The pages do not move. Each open ticket of the project has an icon at the right edge of its page. The pointer on the icon shows the first comment, and a click opens the ticket. In **Typeset**, the tickets replace the QA report while the button is on.
- The Typeset workspace also shows the preview, at the right of the QA report (D192). It has the same pages, zoom, and buttons as in the Write workspace.
- The preview keeps its place on the pages when its size, the zoom, or the spreads change. It also keeps its place when the workspace changes, and when the preview moves into its own window or back (D193).
- The preview draws only the pages near the visible part, on a separate thread (D202). A page that is not drawn yet shows as a white page of the correct size. After a change to the text, the preview draws again only the pages that changed. So a book with hundreds of pages opens and changes as quickly as the compilation permits. The other pages are an empty space of the correct height (D371).
- The strip with the thumbnails draws small images of its own, only near its visible part and only while it is open (D372).

## Source and pages

The embedded engine connects the points on the pages to the source, and the source positions to the pages (D169).

- Click a point on a page. The editor opens the file of that text, moves the cursor to that character, and gets the keyboard focus (D204). A click on the text of a web link also goes to the text (D170). A click on a link to a label or to a position scrolls the preview to the target of the link.
- You can move the cursor in the main file with the keys or the mouse. Then the preview marks the cursor position in the pages for 1.5 seconds. If the position is not in the visible part of the preview, the preview scrolls. The position then is at one third of its height. While you type, the preview does not move (D171).
- The positions come from the last compilation that gave pages. If you changed the text after that compilation, a position can be some characters away from the correct position.
- With the managed toolchain, the jumps are not available. A click on the pages shows a message with the reason.

## Structure

The Structure tool window shows the headings of the document at the left of the editor (D175). It was the outline panel before D315.

- Each heading shows its number, text, and page. The indent shows the level of the heading.
- The page is the printed page number, or the position of the page in brackets (D431).
- The heading that contains the cursor has the accent color, also in a chapter file. The list scrolls to it (D381).
- The panel builds only the rows in view and some rows near them (D370).
- Click a heading to open its file and to move the cursor to the start of the heading. The editor gets the keyboard focus, and the preview shows and marks the heading.
- The figures, tables, and code listings show after the heading of their page, one step to the right (D315). Each has an icon for its kind and shows its caption. A figure without a caption shows its kind, for example "Table". Click it to go to it.
- The **Structure** icon at the left edge of the window opens or closes the panel. In a narrow window, close the panel to give more space to the editor.
- The outline comes from the last compilation that gave pages. With the managed toolchain, the outline is not available, and a note shows why.

## Files

The files panel shows the files of the project above the outline (D204).

- The panel shows the folders and the files of the project folder. It does not show hidden files, for example the `.presswork` folder.
- Click a file to open it in the editor. The location in the status bar shows the name of the file. A text file opens. In a project on a server, a text file that is not a shared document opens only to read, and `presswork.toml` becomes a document at its first change (D393). A click on a file that is not text, for example an image, selects its row, and the editor keeps the open file (D211). An image has an image icon.
- The changes in each open file stay when you open another file. A dot after the name marks a file with changes that are not saved.
- The preview always compiles the main file with the changes of all open files, also when the changes are not saved.
- Ctrl+S saves the file in the editor. Presswork writes a file in one step (D426). If it cannot save a file, the notice shows the reason, for example a full disk. Before Presswork closes, the dialog names all files with changes, and **Save** saves all of them.
- The editor marks the errors and the warnings of the file that it shows. Tooltips, completion, Go to definition, the spelling and house style marks, the corrections, and the preview mark of the cursor operate in each file.
- A click on the pages, a heading, a definition, or a problem opens the file of that place.
- Click a folder to fold or unfold it. Presswork keeps the folded folders of each project. A folder with more than 20 files and no Typst file starts folded (D381).
- The names are in the natural sequence, so `c2.typ` comes before `c10.typ`. The list scrolls to the open file (D381).
- The **Files** icon at the left edge of the window opens or closes the panel.
- To make a file, click **New file** (the plus icon) in the header of the panel. Type a path in the project folder, for example `chapters/two.typ`, and push Enter. Presswork makes an empty file and opens it. The field starts with the folder of the open file. Escape stops (D205).
- The row of the open file or of the selected file has a **Rename** button and a **Delete** button. Rename moves the file to the path that you type, with its changes that are not saved and its suggestions. Delete asks first, then moves the file and its suggestions to the trash of the system, where you can restore them (D213). If the file was open, the editor shows the main file, and its changes that are not saved are lost. If the trash does not take the file, the file stays and a note describes the problem.
- The main file and `presswork.toml` have no Rename or Delete button.
- After a rename, Presswork changes the paths to the file in the Typst files of the project, for example in `#include`, `#import`, and `image` (D210). If the file moves to another folder, its own relative paths also change, so that they find the same files. An open file gets the change as one step that you can undo. A note shows the number of changed files. Presswork does not change paths after a delete.

## Docs and packages

Three tabs above the right pane of the Write workspace select what the pane shows: **Preview**, **Docs**, and **Packages** (D208). The preview shows first. When the preview is in its own window, the right pane shows only for Docs and Packages.

### Typst documentation

**Docs** in the right pane shows the reference of the Typst version in Presswork (D207). Presswork makes the reference from the embedded engine, so it agrees with the engine and does not need the network.

- To open the documentation, click **Docs**, push F1, or select **Typst documentation** in the Presswork menu.
- The contents show the functions, the types, and the modules of each category, for example Text and Layout.
- Type in the search field to find a page by its name, its title, its keywords, or the words of its summary. Enter opens the first result.
- A page shows the description and the examples as Typst code. It shows the parameters with their types, their default values, and their properties (Required, Positional, Variadic, Settable). It also shows the type of the result, and the definitions of the item, for example the methods of a type.
- Below the code of each example, the page shows its result, as in the Typst documentation. Presswork compiles the examples with the embedded engine when you open the page. An example that needs a file, for example an image or a bibliography, shows only its code (D209).
- A link to another page of the reference opens that page. The arrows go back and forward. A link to the guides or the tutorial opens typst.app in your web browser.
- F12 on a function or a type of the Typst library opens its page.

### Packages

**Packages** in the right pane finds packages of Typst Universe (D208).

- When the tab opens for the first time, Presswork gets the list of packages from Typst Universe. If this fails, a note describes the problem, and **Try again** gets the list again.
- Type in the search field to find packages by their name, their keywords and categories, and their description. Packages with the words in their name come first.
- The list uses the full width until you select a package.
- Select a package to show its description, its authors, its license, the Typst version that it needs, its versions, and its README.
- **Insert import** puts `#import "@preview/name:version"` with the newest version on a new line above the line of the cursor. **Copy import** copies the same line. **Repository** opens the repository of the package in your web browser.
- When a document imports a package that is not on this computer, Presswork downloads it from Typst Universe during the compilation (D206).
