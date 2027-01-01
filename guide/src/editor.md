# The editor

The Write workspace shows the editor in the middle. The editor knows Typst: it colors the syntax, and it uses the Typst engine for completion, tooltips, and go to definition. Long lines wrap at the edge of the editor, so you can write paragraphs without line breaks.

## Files and outline

- The **Files** icon at the left edge of the window opens the files panel. Click a file to open it. The file also gets a tab above the editor. Click a tab to go back to its file, or click the X on the tab to close it. The changes in each file stay when you open a different file or close its tab. The preview always uses the changes of all open files, also before you save them.
- To make a file, click the plus icon in the header of the files panel, type a path such as `chapters/two.typ`, and push Enter.
- Right-click a file or a folder to rename it, delete it, copy its path, or show it in the file manager. Right-click a tab to close it or to close the others. All lists and text fields also have a menu with their commands.
- The open file has a **Rename** button and a **Delete** button. After a rename, Presswork changes the paths to the file in `#include`, `#import`, and `image` in the other Typst files. Delete moves the file to the trash of your system.
- The **Structure** button opens the structure of the document. It shows the headings with their numbers and pages, and below each heading its figures, tables, and code listings. Click an item to go to it in the editor and in the preview. The preview puts the item near its top each time, also if the item was already in view.
- Below the editor, the breadcrumbs show the headings above the cursor, for example "Paper › Weights". Click a heading to go to it.
- Alt and a number opens or closes a tool window, for example Alt+1 for the files and Alt+7 for the outline. Shift+Escape closes them. Refer to [Keyboard shortcuts](shortcuts.md#tool-windows).
- Each tool window has a header with its name at the left and small icon buttons at the right. Put the pointer on an icon button to see its name. The last button, **Hide** (a minus sign), closes the tool window. The panes on the right have the same button.

The tool windows at the left have two groups, with a line between their buttons. The upper group has Files, Search, and Tickets. The lower group has Structure, Book index, and Related. One window of each group shows at a time.

All text files open in the editor, for example `.yml`, `.toml`, `.csv`, and `.bib` files. In a project on a server, some files are only for reading. For example, Presswork makes `library.yml` from the library of the organization.

A click on a picture shows it in the right pane. An SVG file opens as text.

A click on a PDF file shows its pages in the right pane. Refer to [Write next to a source](tasks-chat-library.md#write-next-to-a-source).

## Bold, italic, lists, and comments

- Select text and push `Ctrl+B` for bold or `Ctrl+I` for italic. The two buttons at the right of the file tabs do the same. Push the keys again to remove it. Without a selection, they use the word at the cursor.
- Start a list with `- `, or with `+ ` for numbers. Enter starts the next item, and Enter in an empty item stops the list. Select the items and push Tab to put them one level deeper, or Shift+Tab to bring them back.
- Push Ctrl+/ to change the lines into a comment. Typst does not print a comment. Push the keys again to get the text back.
- Alt+Up and Alt+Down move the lines of the selection. Ctrl+D makes a copy of the line, or of the selected words.
- Right-click the text for the commands at that place, such as **Cut**, **Paste**, and **Go to the definition**. On a misspelled word, the menu starts with the corrections.
- Push Ctrl+G, type a number, and push Enter to go to a line.
- The status bar shows the number of words in the document. If you select text, it also shows the number of words in the selection. The count has the text of all files that the reader sees. It does not have code, equations, comments, and page numbers.

## Text from a PDF file

If you copy text in a PDF viewer and paste it, each line of the page is a line of your text, and some words have a hyphen in the middle. The button **Join the lines** then shows below the cursor.

![The lines of a page in the editor, and the button Join the lines below the cursor](../images/join-lines.png)

- Click the button, or push Ctrl+. to join the lines of each paragraph and the parts of divided words. Headings, lists, and footnotes stay on their own lines.
- A word such as "well-known" keeps its hyphen. For this, Presswork needs the [dictionary](spelling.md) of the language.
- Signs such as `$` and `#` get a `\`, so that they print as they are. If the text already has Typst code, the signs do not change.
- Undo brings the lines back.
- To keep the lines, continue to type. The button goes away.

Look at the start of each paragraph after you join the lines. If the last line of a paragraph is full, Presswork cannot see the end of the paragraph. The [PDF reader of Presswork](tasks-chat-library.md#read-a-source) knows the place of each line, so it finds more paragraphs.

## Completion and tooltips

- While you type code, for example after `#`, the editor shows completions. Push Ctrl+Space to see the completions at the cursor.
- Up and Down select an item. Enter or Tab inserts it. Escape closes the list.
- For a reference after `@`, the list shows each label with its kind and its page, for example "Figure, page 4: A cat".
- While you write the arguments of a function, for example in `#figure(`, a box above the line shows its parameters. The current parameter has a mark. Escape closes the box, and Ctrl+Shift+Space shows it again.
- For your own functions, write a comment above the function to get a text in the box. For example, `// - body (content): The words of the note.`
- Keep the mouse pointer on the text for half a second to see a tooltip. A tooltip shows, for example, the description of a function or a length in other units.

## Go to definition

Push F12, or Ctrl+click a name, to go to its definition. For a function of the Typst library, **Docs** opens at its page. For a package from Typst Universe, **Packages** opens. For a file name such as `"works.yml"`, the file opens. For a citation such as `@press`, the bibliography file opens at the work.

## Rename a label

To change a label and all references to it, put the cursor on the label or on a reference. Then push Shift+F6. Type the new name and push Enter. The dialog shows the number of places and files.

Presswork changes all Typst files of the project, also files that are not open. A citation key such as `@field-notes` is not a label. Change it in the library or in the bibliography file.

## Find and replace

![The find bar with the replace row, and a mark around each result](../images/find.png)

- Push Ctrl+F to open the find bar. Enter or F3 goes to the next result, and Shift+Enter or Shift+F3 to the previous result.
- **Match case**, **Whole word**, and **Regular expression** change the search. In a regular expression, `$1` in the replacement gives the first group, and `$1cm` gives the first group and then `cm`.
- Push Ctrl+H to show the replace row. **Replace** changes one result. **Replace all** changes all results in one step, and one undo restores them.
- Escape closes the bar.

To find text in all files of the project, push Ctrl+Shift+F. Click a result to open its file. Type the new text, then click **Replace … results** to change the results in all files. If the field for the new text is empty, the button is red and shows **Delete … results**. A notice names the files that changed. To undo the change in a file, open the file and push Ctrl+Z.

## More cursors

- Alt+click to add a cursor. Alt+click a cursor to remove it.
- Ctrl+Alt+Up and Ctrl+Alt+Down add a cursor on the line above or below.
- Alt+J (Ctrl+G on macOS) selects the word at the cursor. Push it again to add the next place of the same text. Ctrl+Shift+L selects all places.
- Escape keeps only the last cursor.

## Images

![The dialog for an image, with a caption, a description, and a width](../images/image-dialog.png)

- Click **Image…** above the editor, or drop an image from your file manager on the window. You can also copy a screenshot or an image file and paste it into the text with Ctrl+V. On Linux with Wayland, dropping does not work, so use the button.
- Type a caption if the image needs a number, for example "Figure 1". Describe the image in **Description**. Screen readers and e-book shops use it.
- Select a width, or keep **Automatic** for the size of the image. Later, you can [pull a corner of the picture](preview.md#change-the-size-of-a-picture) on the page.
- Presswork copies the image into the folder `images` of the project. An image that is already in the project stays at its place.

If you drop a folder, Presswork opens it as a project. It copies a different file, for example `refs.bib`, into the project folder.

## Tables

The table builder shows a Typst table as a grid.

![The table builder with the cells, and the buttons for the columns](../images/table.png)

1. Put the cursor at the place for the table. To change a table, put the cursor in it.
2. Click **Table…** above the editor.
3. Type the text of the cells. A cell can contain Typst markup, for example `*bold*` or `$x^2$`. Tab goes to the next cell, and Enter goes to the cell below. After the last cell, they add a row. Shift+Tab in the first cell goes to the buttons.
4. The buttons above a column align its text or remove the column. The field there sets the width of the column. Type a length such as `4cm`, a part of the page such as `25%`, or a part of the remaining space such as `1fr`. An empty field makes the column as wide as its text. **The first row is the header** makes a header that Typst repeats on each page of a long table.
5. To merge cells, click **Merge cells**, and click two cells. They become one cell with the cells between them, and the text of all of them stays. Click a merged cell to divide it. Click **Merge cells** again to type.
6. Click **Insert** or **Save**.

The builder keeps the other options of the table, for example `stroke`. A cell of the header cannot merge with a cell below the header. The builder cannot change a table with separate lines, comments, or code. Change such a table in the source.

## Equations

The math builder shows an equation while you make it.

![The math builder with the source, the symbols, and the equation](../images/equation.png)

1. Put the cursor at the place for the equation. To change an equation, put the cursor in it.
2. Click **Equation…** above the editor.
3. Type Typst math, or click a symbol to put it at the cursor. Move the pointer over a symbol to see its name in Typst.
4. Select **On its own line** for an equation that is separate from the text.
5. Click **Insert** or **Save**.

## Page design

**Page design…** above the editor shows the pages, the margins, the text, the headings, and the lists in one form.

![The page design form next to the preview](../images/page-design.png)

1. Open the file that sets the design of your book. Usually, this is the main file.
2. Click **Page design…** above the editor.
3. Change the values. A length has a unit, for example `11pt`, `2.5cm`, or `0.8em`. An empty field uses the value of Typst.
4. Click **Apply** to see the result in the preview, or **Save** to also close the form.

In a book with different inside and outside margins, the inside margin is at the spine.

A running head shows a title at the top of each page. **Chapter title** shows the last chapter in the middle. **Book title and chapter title** shows the title of the document on left pages and the chapter on right pages. A page on which a chapter starts has no running head.

Presswork writes the values as `#set` rules at the start of the file, and one undo restores the old values. If code sets a value, for example a variable, the form does not change it.

## Vim keys

To use the Vim keys in the editor, select **Settings…** in the Presswork menu, then **Use Vim keys**. Presswork remembers this selection. The status bar shows the mode.

- The modes are Normal, Insert, Visual, and Visual line.
- Operators, motions, counts, text objects, and `.` operate as in Vim. For example, `ci(` changes the text between parentheses, and `di$` deletes the text of an equation.
- `/` opens the find bar, and Enter goes back to the text at the first match. `n` and `N` go to the next and the previous match.
- `gj` and `gk` move by one row in a long line.
- `y` also copies the text to the clipboard. The shortcuts with Ctrl operate as usual, but Ctrl+R does the last undone change again.

Macros, marks, named registers, and the `:` commands are not available.

## Focus mode

Push F11, or Ctrl+Cmd+F on macOS, to see only the text. The window fills the screen, and the panels, the preview, and the bars go away. The keyboard shortcuts of the editor work as before. Push the same keys again to go back.

## Folding

Move the pointer over the line numbers to see an arrow next to each heading and each block that can fold. Click the arrow to fold or unfold. Ctrl+Shift+[ folds the part at the cursor, and Ctrl+Shift+] unfolds it.

## Data files

The editor colors `.toml`, `.yml`, `.yaml`, and `.json` files, and it folds their tables and lists.

It also knows the keys of these files:

- `presswork.toml` and `presswork-style.toml`. Refer to [Project files](project-files.md).
- A bibliography in the YAML format of Typst, for example `library.yml`.

In these files, the list of possible keys opens when you type. Push Ctrl+Space to open it at an empty place. After you accept a key, Presswork shows its possible values. Move the pointer over a key to see what it does.

A red line below the text is an error, for example a comma that is missing or an ink limit that is not possible. A yellow line is a warning, for example a key that Presswork does not know. Move the pointer over the line to read the message.

In all other `.toml` and `.yml` files, Presswork marks only errors in the syntax.

## Python files

The editor knows Python, so you can write [the tests of your book](tests.md) in Presswork. You do not install anything for this.

- The text has colors, and functions, classes, and long brackets fold.
- The list of names opens when you type. After a period, it has the names of the value, for example `page` and `top` for a line of your book. Push Ctrl+Space to open it at an empty place.
- In a call, a hint shows the parameters. Move the pointer over a name to see its type and its description.
- Ctrl+click on a name goes to its definition in your project.
- A red line is an error, for example a name that does not exist. A yellow line is a warning. Move the pointer over the line to read the message. The lines come after a short pause in your typing.
- Alt+Shift+F writes the file in the standard format of [Ruff](https://docs.astral.sh/ruff/formatter/). Presswork uses the line length, the indentation, and the quotation marks from the settings of Ruff in your project.

Tab adds four spaces, or the step that the file already uses. After a line that ends with a colon, the next line starts one step to the right.

Presswork does not know the installed packages until you set up the tests. Before that, it does not mark an import that it cannot find.

## Scripts and input methods

The editor supports right-to-left text, for example Arabic and Hebrew, and the input methods for Chinese, Japanese, and Korean.

On macOS, use Cmd in place of Ctrl. Refer to [Keyboard shortcuts](shortcuts.md) for all keys.
