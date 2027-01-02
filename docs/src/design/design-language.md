# Design language

This page describes how Presswork looks, and which part to use for which purpose. Read it before you change the interface. [Interface](interface.md) describes the workspaces, the panels, and the commands.

The model is the Islands theme of the JetBrains development tools (D275). If this page does not answer a question, look at how those tools do it.

## Principles

1. **The book gets the space.** Pages and text are large, and tools are small. Margins are narrow, and rows are dense.
2. **One thing has one form.** Two dialogs, two forms, or two lists look the same and operate the same (D521). Use the shared parts of `presswork-ui`. Do not make the same part again in a view.
3. **Color has a meaning.** The interface is gray with one accent color. The accent shows the selected item, the focus, and the primary action. A status color shows a status. All other color belongs to the data: each person and each book has one color on all screens (D522).
4. **Only facts and actions stay.** Each word, line, box, and icon shows a fact or starts an action. Remove all others. Do not put text on the screen that explains the screen.
5. **Nothing moves by itself.** Content that loads, a message, or a wrong value does not move the items around it.
6. **The next step is in view.** The button for the next step is always visible, also in the smallest window.

## Design tokens

| Token | Values |
| --- | --- |
| Interface font | Inter: regular, medium, and semibold |
| Font for code and data | JetBrains Mono NL: regular, bold, and italic. These faces have no ligatures. |
| Icons | Lucide, as an icon font |
| Accent color | Islands: #3871E1 for fills, and #2F5EB9 (light) or #71A1FE (dark) for text. Adwaita: #1C71D8 for fills, and #1A5FB4 (light) or #83B6F0 (dark) for text. Cyanotype: #155680 (light) or #9FCBD9 (dark) for fills, and #14517B (light) or #8DCDE8 (dark) for text. |
| Type sizes | 11, 12, 13, 16, and 20 pixels. Body text is 13 pixels. |
| Line heights | 14 pixels for text of 11 pixels, 16 for 12 and 13, 20 for 16, and 24 for 20 |
| Spacing | 2, 4, 8, 12, 16, 24, and 32 pixels |
| Radii | 4, 6, and 10 pixels. The corners of the islands have a radius of 10 pixels. |
| Icon sizes | 12, 14, 16, and 28 pixels |
| Marks of persons and books | 20 pixels in a line of text, and 28 pixels in a row with two lines or next to the title of a page |
| Bars | Top bar: 38 pixels. First line of an island: 32 pixels. Status bar: 34 pixels. The two bars go to the edge of the islands, so their content is in the middle of the part that you see. Icon strips: 40 pixels wide, with buttons of 28 pixels. Window buttons: 46 pixels wide. Resize edges: 6 pixels. Scrollbars: a round handle of 6 pixels, without a track. |
| Panes | Side panels: 260 pixels wide. The list of the Typeset workspace: 340 pixels wide. The tool windows at the bottom: 260 pixels high, with or without content (D528). The editor and the right pane have equal widths. A person can change these sizes (D455). |

## Color roles

| Role | Use |
| --- | --- |
| Page | The background of the text, of the pages, and of the workspaces |
| Panel | The background of the panels next to the text, such as Files, Structure, Chat, and the inbox, and of the sidebar and the details of a page. In High contrast, it is the same as the page. |
| Chrome | The background of the window, with the top bar and the status bar |
| Raised | The background of fields, menus, and dialogs |
| Rule | Lines of 1 pixel between areas |
| Ink | Body text |
| Muted ink | Labels, times, and secondary text |
| Faint ink | Disabled items only |
| Accent | Links, icons that need attention, and the focus. A tint of it is the background of the selected text in a field. |
| Soft accent and accent line | The background of the selected tab or list item, and the line around the selected tab |
| Accent fill | The background of the primary button, of badges, and of sliders |
| Danger, warning, success, and info | Status only |
| People | Eight colors for the marks of persons and books |
| Doubt | The ground of a word in a recognized text that a person must compare with the scan |
| Close | The close button of the window when the pointer is on it, with a white symbol. It is #C42B1C in all themes, as on Windows 11. |

## Levels of text

A view does not set sizes and weights by hand. It uses these functions of `presswork_ui::widget`:

| Function | Look | Use |
| --- | --- | --- |
| `page_title()` | 20 pixels, semibold | The title of a page, or the name of the thing that it shows, such as a work or a package |
| `title()` | 16 pixels, semibold | The title of a dialog, or of a section of a page |
| `group_title()` | 13 pixels, semibold | A group of fields, or the name of an item in a list |
| `text()` | 13 pixels | Body text, labels, and buttons |
| `list_title()` | 12 pixels, semibold, muted | The line above the rows of a group |
| `note()` | 12 pixels, muted | A hint, a time, or other secondary text |
| `problem()` | 12 pixels, danger color | What is wrong with the value of a field. The commands for the next problem find it. |

## Messages about a state

Each message about a state is one line with an icon and words (D523). Use `presswork_ui::status`:

| Function | Icon | Use |
| --- | --- | --- |
| `status(Tone::Success, …)` | Circle with a check mark, green | Something is done |
| `status(Tone::Warning, …)` | Triangle, orange | A person should look at this |
| `status(Tone::Danger, …)` | Circle with a cross, red | Something failed |
| `status(Tone::Neutral, …)` | Circle with the letter i, gray | An offer or a fact that is not usual |
| `trouble(…)` | As for danger | What is wrong with a complete page or dialog |
| `with_symbol(…)` | The icon that you give | A state with its own icon, such as work in progress |

- Only the icon has the color of the status. The words have the color of body text, because a page with full sentences in orange, green, and red is not easy to read.
- The icon is in the middle of the first line. Messages below each other start at one place.
- The buttons for a message are at the right end of its line.
- If Presswork can complete the last action of a person, a small button with the shortcut shows at the place of the action, not in a message (D529). It covers no words, and it goes away with the next action.
- The problem of a field, a late date, and a date that is today keep their color. They are short, and they are next to their value.
- Work that runs as usual is a muted text without a color.

## Heights of controls

| Height | Place | Parts |
| --- | --- | --- |
| 28 pixels | Dialogs and pages | `field()`, `choice()`, `dialog_button()` |
| 24 pixels | Panels, lists, and rows of tools | `small_field()`, `small_choice()`, `small_button()`, `tab()` |

- Controls next to each other have one height (D388, D508). A test measures the buttons of all screens. A tab in a row with a field is a `field_tab`, which has the height of the field.
- The distance between two controls is 8 pixels. Between two tabs, it is 4 pixels.

## Pages

A page has the full width of its island, up to 1240 pixels. It uses `presswork_ui::page::Page`, so the title, the controls, and the content of all pages are at the same places.

- The title is at the left, and its controls are at the right. The control that closes the page is the last one.
- A title that is too long for one line has two. The controls stay at the first line, and the content starts below the second one.
- The title of a page about one book is the mark of the book and its name. Use `Page::of_book()`. Do not write the name of the workspace again, because the top bar shows it.
- The parts of a page are sections with a title. Use `Section`. The distance between two sections is 24 pixels.
- The facts about one thing, such as a work or a package, are names with values at one place. Use `page::about()` and `page::fact()`.
- Use the full width. Put the values of a row in columns with `Cells`. A narrow page drops the columns with the least importance first.
- Details, such as facts, a price, or the members of a team, are on gray at the right of the content. Use `columns()`. In a narrow window, they are below the content.
- Pages that belong together have one gray sidebar with their names. Use `Sidebar`.
- The title, the controls, and the fields for a new item stay in view. The content below them scrolls.
- All content starts at the left, below the title. This also applies to a page that has only a short text.

## Persons and books

- The mark of a person is a circle with the initials, and the mark of a book is a square with the letters of its name. Use `presswork_ui::avatar`.
- A person has the same color in lists, comments, the history, the inbox, the chat, and the text. A book has the same color on **Home**, in the lists of tasks, and in the titles of its pages.
- The color comes from the ID of the person or from the name of the book. Nobody selects it, and no server keeps it.
- There are eight colors, so two persons can have the same one. The initials and the name are always next to the color. A color is never the only sign.
- A person without an account, such as the reader of a proof, has a gray mark.
- A change that no person made, such as a command on the server, has a gray circle with the symbol of a server. Use `avatar::server()`.
- The comment of a person starts with `byline()`: the mark, the name, and the time.

## Dialogs

All dialogs use `presswork_ui::dialog::Dialog` (D521). It sets the frame, the title, the order of the buttons, and the scroll bar. A view adds only the content.

| Width | Pixels | Use |
| --- | --- | --- |
| `Question` | 420 | A question, or a form with one to five fields |
| `Form` | 560 | A form with more fields, or a list |
| `Wide` | 720 | A list with its content next to it, or a tool |
| `Full` | 960 | A form or a picture next to a second picture |

- The title is a name or a question, without an icon.
- Use `about()` for one or two sentences below the title, only if the dialog is not clear without them.
- The buttons are at the bottom right. The first one leaves the dialog without a change, and the last one does what the title says.
- The last button has the accent color, or the danger color if it deletes something. The other buttons are neutral. In a dialog with only a **Close** button, this button is neutral too.
- The buttons are always in view. The content above them scrolls (D402). The scroll bar is in the margin, so the fields keep their width.
- A problem of the full dialog is at the left of the buttons. Use `Dialog::problem()`. The dialog keeps two lines for it, so nothing moves when the problem comes and goes. A problem of one field is at that field.
- The rows of a list start below the title. Only their highlight is 8 pixels nearer to the edge.
- A dialog that changes the pages in view stands at the left, and it does not darken the window (`aside()`).
- Show one dialog at a time. A question hides an open form, and the form comes back after the answer (D411).
- A person can drag a dialog at each part without a control. The next time, it opens at its usual place (D450).

## Forms

The lines of a form use `presswork_ui::form`.

- The label is at the left, with a width of 176 pixels, in the color of body text. Use `line()`.
- In a place with less than 440 pixels, the label is above the field, small and muted. Use `stacked()`.
- A hint is below its field. If the value is wrong, the problem takes the place of the hint. Use `with_note()`.
- A field for a number or a length has a width of 128 pixels, and its problem is at its side. Use `short()`. The problem must be one line in each language.
- A problem waits until the person stops for one second, pushes Enter, or goes to the next field (D527). Then it stays until the value is correct. A value that is wrong from the start shows its problem at once. In a large text field, Enter starts a new line, so the problem waits for the pause. Use `form::with_note_for_lines()` there (D528).
- A wrong value without words about it gets only the red edge. Use `checked()`.
- A form does not move while a person types (D435). A test for each form examines this in English and in Spanish.
- A problem shows a correct value: "Use 3mm or 0.125in."
- Use `group()` above the lines of a group.
- In a form on a page or in a panel, the buttons start at the left: first the main button, then **Cancel**. Only a dialog has its buttons at the right.
- Use tabs for two to five short choices, and `choice()` for more choices or longer names.
- A field for a message to other persons is a `message_field()` (D531). It grows with its text, Enter sends the message, and Shift+Enter starts a new line. Put its button at the last line.
- A list and the buttons of a form have `with_keys()`, in a panel too. Tab then goes to them, and a list changes its choice only with Enter (D531).

## Lists and rows

- A click on each part of a row selects the row. The selected row has the soft accent color as its background. Do not put a line around it, or a colored line at its left (D411).
- Use the line around an item (`tab()`) only for choices next to each other.
- In a panel, the title, the rows, the fields, and the notes start 12 pixels from the edge. The highlight of a row starts 4 pixels from the edge (D388).
- On a page, the rows that open something have no line between them. Use `rows()`. Rows with values or buttons have a hairline between them. Use `table()`.
- A result of a search is a row of the list too. A click opens it, and its other commands are in its menu. A command that persons use often can also have a small icon at the right.
- The name of the item comes first. Secondary facts are muted, in columns at the right or in a second line.
- An item that a person can complete has a check box at the start of its row, in all lists. The highlight of the row covers the check box too (D523). Use `task_row::with_check()`. An icon that looks like a check box but does nothing is not permitted.
- A list does not show a form for a new item all the time. A small **+** next to its title opens the form, and the field for the name gets the cursor.
- A list that continues at the side becomes soft at that end. Use `soft_edges()`. A name that the edge cuts looks like a fault.
- If a list asks before it removes an item, the question is in the row. **Cancel** is in the place of the first button (D382).

## Boards

A board has one gray column for each state (D295, D523). Both boards, of the tasks and of the books, use `crate::board`.

- The title of a column is the state and the number of its cards. The scroll bar is in the margin, so the cards keep their width.
- A card shows a name, a date, and the mark of its person or book. Its fields and buttons are in the details.
- A person drags a card to a different column to change its state. The name of the card moves with the pointer, and the column below it has the soft accent color. The column keeps its size and its round corners.
- A click opens the details of the card at the right, with its fields. That card has the color of a selected row. A right-click shows the same commands.

## States

- **Loading:** show the skeleton, which is gray bars with the height of the rows that come (D411). Do not show a sentence. If the rows have a mark, the skeleton has one too, so the text does not move to the right. A board shows the titles of its columns from the start, with one gray card in each. A test compares each screen before and after its data comes.
- **Empty:** show two or three words, and the button for the next step. Do not show a large icon or an explanation.
- **Usual:** show a usual state as plain text, or do not show it. A badge is only for an unusual state (D411).
- **Not possible now, or not permitted:** the command is gray. Its tooltip shows the reason.
- **Done:** a button that copies shows a check mark for 1.5 seconds, and its size does not change. Put `confirms()` around it (D451).

## Words

- Write in Simplified Technical English. The [style guide](../contributing/style-guide.md) has the rules.
- A title and a button start with a capital letter. All other words are in lowercase letters, but names keep their capitals.
- A button is a verb, or a verb with its object: **Save**, **Delete**, **Add profile**. Do not use **OK** or **Yes**.
- **Cancel** leaves a dialog with a main button. **Close** leaves a dialog that only shows something.
- Three dots at the end of a command mean that it asks for more before it acts.
- A question names the item and the result: "Delete the project “Atlas of Presses”?"
- Do not put a colon or a period after a label. A sentence ends with a period.
- A problem first says what is wrong, and then what to do.

## More rules

- The window has the chrome color. Each area is an island on it, with round corners and a gap of 6 pixels around it. The text and the pages have the page color. The panels next to them have the panel color (D499).
- Do not put a rule between two islands. In an island, use one rule of 1 pixel between two areas.
- The titles, the tabs, and the toolbars of adjacent islands are at one height (D388).
- A pressed button has a stronger color than a button under the pointer, in each theme. Colored text on it takes the ink color, so that you can read it.
- The icon of a file shows the kind of the file with a color of the source text (D499).
- Show times, areas, file names, and data in JetBrains Mono.
- Each workspace and each command has a Lucide icon. One icon has one meaning.
- The wheel and the touchpad move the content as far as in GTK applications. The content glides, and it moves on after a swipe (D423). A scroll stays with the pane where it started (D454). With Ctrl (Cmd on macOS), the wheel changes the size of the pages, and on macOS a pinch does the same (D515).
- The editor shows a scroll bar when the text is higher than the editor (D456).
- Pages that are wider than their area start with their middle in view. If the size of the pages or of the area changes, the part in the middle stays there. Use `keeps_the_middle()`.

## Before you change a screen

1. Look for a screen that already shows the same kind of thing. Use its parts.
2. Use only the tokens and the functions of `presswork-ui`. Do not write a number for a color, a size, or a distance.
3. Draw the screen in light and in dark, in English and in Spanish, and in the smallest window.
4. Look at each box, line, icon, and word. Remove it if it does not show a fact or start an action.
5. Write a test for each rule that a program can measure.
6. If the change needs a new part or a new rule, write it on this page, and record the decision.
