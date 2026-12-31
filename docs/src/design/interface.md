# Interface

This chapter describes how the desktop interface operates.

## Workspaces

The interface has one pane system. A workspace is a saved layout of panes for one activity.

| Workspace | Users | Main panes |
| --- | --- | --- |
| Plan | Production managers | Tasks, timeline, calendar, workflow board, budget, reports |
| Research | Authors, editors, and researchers | Library, file reader with annotations, research notes, quote checker |
| Write | Authors and editors | Structure, editor, preview |
| Translate | Translators | Source text, target text, translation memory, termbase |
| Review | Editors, proofreaders, and reviewers | Preview, comments, tickets, suggestions, revision compare |
| Typeset | Typesetters | Files, editor, preview with guides, styles, fonts, assets, preflight |
| Publish | Production managers and typesetters | Export profiles, preflight, validation, covers, metadata, releases |

```text
+ Plan | Research | Write | Review | Typeset | Publish ----- Ctrl+K +
| Structure| chapter-03.typ         | Preview                       |
|  Part I  | = The Long Night       |  +-------------------------+  |
|   Ch. 1  |                        |  |         Page 41         |  |
|   Ch. 2  | It was late when the   |  |                         |  |
| > Ch. 3  | press stopped.         |  +-------------------------+  |
|----------+------------------------+-------------------------------|
| Stage: Copyedit | 3 tasks | 2 queries | 0 errors | Typst 0.15     |
+-------------------------------------------------------------------+
```

The workspace bar at the top shows the workspaces in the sequence of a publication, from the plan to the release. It shows only the workspaces of the roles of the user. A workspace without functions has no tab (D283). Select a workspace to change the layout. Each user can change a workspace and save it. Each role has a default workspace.

## Panes

- Each pane has tabs.
- You can split, move, and close panes with the mouse or with commands.
- Each panel can open in each pane. The panels are project files, outline, editor, preview, diagnostics, build log, tickets, tasks, timeline, and calendar. Then come table, checklists, workflow, revisions, suggestions, comments, chat, inbox, related, library, and annotations. Then come research notes, termbase, translation memory, back-of-book index, assets, clearances, budget, time, contacts, and contracts. Then come structure board, variants, styles, QA report, proof corrections, history, logs, assistant, fonts, and packages. The last are toolchains, preflight, covers, metadata, reports, and team.

## Windows

- **New window** in the Presswork menu, the command of the same name, and Ctrl+Shift+N open one more project window (D314). It starts with the Home tab.
- A window shows one project. If you open a project that is open in a different window, that window comes to the front. The project does not open two times.
- The preview can detach into its own window, for example on a second screen. That window belongs to its project window.
- A source of the library, or a PDF file of the project, can also move into its own window (D494). It belongs to its project window, and closes when its source closes.
- All windows run in one process. They share the logs and the settings. A change of the settings in one window changes all windows.
- The keys go only to the window that has the focus.
- X at the top right closes only its window. **Quit** and Ctrl+Q close all windows. Each window first asks about its changes that are not saved.
- Each window has its own server connection, with the same kept sign-in.
- Presswork keeps the size, the position, and the maximized state of the window for each project folder (D317). When the project opens again, its window gets them again.

These items are for a later version:

- Presswork keeps the layout of the panels for each project.
- The chat and the inbox can open in their own window, outside of a project.
- Detach other panes than the preview and the source.

## Top bar

Each window has a top bar of 38 pixels. All its items are at the vertical center. In the main window on Windows and Linux, the application icon is at the left, on the button of the menu. Presswork draws the top bar and the window buttons there, and the window does not have a system title bar (D116). On macOS, the traffic lights of the system are at the left of the top bar, in line with the tabs (D519).

The top bar of the project window shows these items, from left to right:

- On Windows and Linux, the Presswork mark and name. Click them to open the Presswork menu.
- The workspace tabs. If the window is too narrow for the labels, the tabs show only their icons (D122).
- The **Open folder** button. In a narrow window, it shows only its icon.
- On Windows and Linux, the minimize, maximize, and close buttons.

To move the window, drag an empty area of the top bar. To maximize or restore the window, double-click an empty area. On Windows and on Wayland, right-click an empty area to open the window menu of the system. To change the size of the window, drag an edge or a corner. A window is 720 by 480 pixels or larger.

The window of the detached preview has its own top bar. It shows the title of the window and the window buttons (D119).

### Presswork menu

| Item | Keys | Result |
| --- | --- | --- |
| New project… | | Makes a project in a folder that you select, and opens it (D205). |
| Open folder… | Ctrl+O | Opens a project folder. |
| Save | Ctrl+S | Saves the file in the editor. This item is not available when no project is open. |
| Put on the server… | | Copies the open local project to a new project on the server, and opens it there (D304). It shows for administrators with a connection. |
| Connect to a server… | | Opens the sign-in dialog. It shows without a connection. Refer to [Server projects](#server-projects). |
| Account… | | Shows the sessions and the personal access tokens of your account in the main area (D249). This item shows while a server connection is open. |
| Administration… | | Shows the administration panel of an organization in the main area. It has an overview, the members, the invites, the house style (D318), and the activity (D239). Server administrators also see the server, all organizations, all users, and the failed jobs (D240). This item shows only for administrators while a server connection is open. |
| Typst versions and dictionaries | | Opens or closes the Toolchains panel. |
| Typst documentation | F1 | Shows the Typst documentation next to the editor (D208). |
| Typst packages | | Shows the packages of Typst Universe next to the editor (D208). |
| Logs | | Opens or closes the log panel. |
| Make a support bundle… | | Shows a summary of the versions and the last log files, without personal paths and email addresses. Saves them as a compressed archive (ZIP) file (D235). |
| Settings… | | Opens the settings (D285). |
| Quit | Ctrl+Q | Closes Presswork. |

To close the menu, push Escape or click outside of the menu. On macOS, these commands are in the menu bar at the top of the screen, and their keys use Cmd (D512, D519).

### Settings

The settings change at once, and Presswork remembers them on this computer (D285). As in the JetBrains IDEs, a list of sections is at the left and the settings of the selected section are at the right (D312). The search field at the top keeps only the sections that have the words. It has the focus when the dialog opens.

Appearance:

- **Colors** selects the color scheme: Islands, Adwaita, Cyanotype, or High contrast (D275, D347, D469). The four schemes stand in one row, also in the smallest window.
- **Light or dark** follows the system, or keeps the light or the dark colors. The button **Light or dark** in the left strip opens a menu with the same three choices (D449).
- **Animate panels and dialogs** sets the short animations on or off (D298).
Editor:

- **Save text automatically** saves the changed files of a local project 1 second after the last change (D301). It also saves them before a different file or project opens, and before Presswork closes. It is on at the first start. If a file is not saved, the dot in the files panel and "Not saved" in the status bar show it.
- **Use Vim keys** sets the Vim keys on or off (D279).
Spelling:

- A line describes the languages that Presswork checks. If there is no dictionary, it says that Presswork does not check the spelling. **Dictionaries…** opens the panel that downloads them (D380).
- **Open personal dictionary** opens your personal dictionary in the text editor of the system (D212).

### Editor bar

The bar above the editor shows a tab for each file that you opened in the project, in the sequence of opening (D307). The tab of the file in the editor is selected. A dot shows a file with changes that are not saved. Click a tab to open its file.

The X on a tab closes the tab, and the next tab opens. The last tab cannot close. The text of a file with a closed tab stays until the project closes. When a different project opens, only the tab of its main file shows.

Below the editor, a row of breadcrumbs shows the headings above the cursor (D311). It starts at the top level and stops at the heading of the cursor, for example "Paper › Weights". In a chapter file, it also shows the headings above the chapter. The row has one line. A name that is too long ends with "…" (D381). Click a heading to go to it. The row shows only the headings of the file in the editor. It is not there when the cursor is above the first heading.

For a Typst file, the bar also has these buttons:

- **Table…** opens the table at the cursor in the table builder, or a new table (D276).
- **Equation…** opens the equation at the cursor in the math builder, or a new equation (D278).
- **Page design…** shows the page size, the margins, the text, the headings, and the lists of the open file in one form (D277).

The buttons show only their icons, also in the Scratchpad. A tooltip gives the name and the keys.

### Changes that are not saved

If a file of the project has changes that are not saved, a dialog opens before Presswork closes (D120). The dialog names all files with changes, and **Save** saves all of them (D204). Quit, Ctrl+Q, the close button of the project window, and the close command of the system (for example Alt+F4) open the dialog. The close button of the detached preview only attaches the preview to the project window again.

- **Save** saves the file and closes Presswork. If Presswork cannot save the file, it stays open and shows the problem.
- **Do not save** closes Presswork. The changes are lost.
- **Cancel** closes the dialog. Presswork stays open.

Escape gives the same result as **Cancel**, and Enter gives the same result as **Save**. On macOS, **Quit** in the menu of the Dock and a logout close Presswork at once in this release.

The same dialog opens before Presswork opens a different project, a new project, or a server document (D205). **Save** and **Do not save** then open it, and **Cancel** keeps the open project.

## Commands

All actions are commands. A command has an identifier, a title, an optional shortcut, and a condition that controls when it is available.

- The command palette finds and runs all commands. Open it with Ctrl+K, or with Cmd+K on macOS. In this version, Ctrl+K opens Search everywhere, which also finds the commands. It shows the keys of each command (D379).
- Menus, toolbars, and shortcuts run the same commands.
- A right-click opens the commands for the thing at the pointer (D461). Each file, tab, page, text field, and row of a list has this menu (D491).
- **Search everywhere** finds files, commands, workspaces, and recent projects (D306). It also finds the headings and the figures of the document (D343). Shift two times or the search icon in the top bar opens it. The arrow keys select a result, and Enter runs it. The list scrolls with the selection. The group with the best result comes first (D379).
- You can change all shortcuts.

So each action has one origin, and you can use all functions with the keyboard.

## Visual design

The interface follows the Islands theme of the JetBrains development tools (D275). Pages and text get the most space. Tools stay small and quiet until you use them.

- The `presswork-ui` crate contains the design tokens: colors, type sizes, spacing, radii, and shadows. Widgets use only tokens. They do not use literal values.
- Presswork has four color schemes: Islands, Adwaita, Cyanotype, and High contrast (D347, D469). Each has a light theme and a dark theme. Presswork follows the light or dark mode of the operating system.
- Presswork includes its interface fonts and its icons. So the interface looks the same on all platforms.

### Design tokens

| Token | Values |
| --- | --- |
| Interface font | Inter: regular, medium, and semibold |
| Font for code and data | JetBrains Mono NL: regular, bold, and italic. These faces have no ligatures. |
| Icons | Lucide, as an icon font |
| Accent color | Islands: #3871E1 for fills, and #2F5EB9 (light) or #71A1FE (dark) for text. Adwaita: #1C71D8 for fills, and #1A5FB4 (light) or #83B6F0 (dark) for text. Cyanotype: #155680 (light) or #9FCBD9 (dark) for fills, and #14517B (light) or #8DCDE8 (dark) for text. |
| Type sizes | 11, 12, 13, 15, 18, and 24 pixels. Body text is 13 pixels. |
| Line heights | 14 pixels for text of 11 pixels, 16 for 12 and 13, 20 for 15, and 24 for 18 |
| Spacing | 2, 4, 8, 12, 16, 24, and 32 pixels |
| Radii | 4, 6, and 10 pixels. The corners of the islands have a radius of 10 pixels. |
| Icon sizes | 12, 14, 16, and 28 pixels |
| Bars | Top bar: 38 pixels. First line of an island: 32 pixels. Status bar: 34 pixels. The two bars go to the edge of the islands, so their content is in the middle of the part that you see. Icon strips: 40 pixels wide, with buttons of 28 pixels. Window buttons: 46 pixels wide. Resize edges: 6 pixels. Scrollbars: a round handle of 6 pixels, without a track. |
| Panes | Side panels: 260 pixels wide. The list of the Typeset workspace: 340 pixels wide. The editor and the right pane have equal widths. A person can change these sizes (D455). |

### Color roles

| Role | Use |
| --- | --- |
| Page | The background of the text, of the pages, and of the workspaces |
| Panel | The background of the panels next to the text, such as Files, Structure, Chat, and the inbox. In High contrast, it is the same as the page. |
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
| Close | The close button of the window when the pointer is on it, with a white symbol. It is #C42B1C in all themes, as on Windows 11. |

### Rules

- Use the accent color only for the selected item, the focus, and the primary action. Do not use it as decoration.
- Use the status colors only for status. The icon of a file shows the kind of the file with a color of the source text (D499).
- The window has the chrome color. Each area is an island on it, with round corners and a gap of 6 pixels around it. The text and the pages have the page color. The panels next to them have the panel color (D499).
- Do not put a rule between two islands. In an island, use one rule of 1 pixel between two areas.
- The titles, the tabs, and the toolbars of adjacent islands are at one height (D388).
- In a panel, the title, the rows, the fields, and the notes start 12 pixels from the edge. The highlight of a row starts 4 pixels from the edge (D388).
- A field and the button next to it have one height, with 8 pixels between them (D388).
- Buttons next to each other have one height. Use `widget::dialog_button()` for the main actions, and `widget::small_button()` in lists and panels. A test measures the buttons of all screens (D508).
- The buttons of a dialog are always in view, also in the smallest window. The form above them scrolls (D402).
- A person can drag a dialog, the page design form, and the search at each part without a control. The card stays in the window, and it opens at its usual place the next time. Use `widget::dialog()`, or put `movable()` around the card (D450).
- A pressed button has a stronger color than a button under the pointer, in each theme. Colored text on it takes the ink color, so that you can read it.
- A button that copies shows a check mark in place of its content for 1.5 seconds. The size of the button does not change. Put `confirms()` around each button that copies (D451).
- The wheel and the touchpad move the content as far as in GTK applications. The content glides, and it moves on after a swipe (D423). A scroll stays with the pane where it started (D454). With Ctrl (Cmd on macOS), the wheel changes the size of the pages, and on macOS a pinch does the same (D515).
- The editor shows a scroll bar when the text is higher than the editor (D456).
- A form does not move while you type (D435). The problem of a field takes the place of its hint, or stands at the side of a short field.
- Show one dialog at a time. A question hides an open form, and the form comes back after the answer (D411).
- While data loads, show the skeleton: grey bars with the height of the rows that come. Do not show a sentence. The items next to it do not move when the data comes (D411).
- Use a badge only for an unusual state. Show a usual state as plain text, or do not show it (D411).
- A click on each part of a row selects the row. Do not put a colored line at the left of a row (D411).
- Show times, areas, file names, and data in JetBrains Mono.
- Each workspace and each command has a Lucide icon.

## Icon strips

A strip of icons at each edge of the window opens and closes the panels (D275). The icon of an open panel has the accent color. Point at an icon to see its name. An icon with a mark has unread items, and its name then shows their number.

| Strip | Icons at the top | Icons at the bottom |
| --- | --- | --- |
| Left | **Files**, **Structure**, **Tickets**, and **Related** | **Logs**, **Light or dark**, and **Settings** |
| Right | **Preview**, **Docs**, **Packages**, and **History** | **Chat**, **Inbox**, and **Notifications** |

- The icons at the top show only in the Write workspace. They hide during administration.
- **Files** shows only with a project. **Tickets**, **Related**, and **History** show only with a server document.
- **Chat** shows only with an organization, and **Inbox** shows only when you are signed in to a server.
- The right pane shows one item at a time. Click the icon of the open item to close the pane. The editor then uses the full width.
- If the preview is in its own window, **Preview** moves that window to the front.
- If a strip has no icons, only a narrow gap shows at that edge.
- When the menu, a dialog, or the search closes, the keyboard goes back to the text (D427).
- Give each control in a dialog its keys with `with_keys()`. Tab then goes to it (D430).
- Put each text about a wrong value into `focus::problem()`. **Save** then scrolls to it (D430).
- Alt and a number opens or closes a tool window, also when a text field has the focus, and Shift+Escape closes the open tool windows (D311). The user guide lists the numbers.
- Each tool window and the right pane have the same slim header (D316). The title is at the left. Small icon buttons for the actions of the tool window are at the right, and the last one is **Hide** (a minus sign). **Hide** closes the tool window, as its icon on the strip does. Point at an icon button to see its name.

### Notifications

A notice, for example about a new release or a crash, shows in a small card at the bottom right of the window (D313). The card has a button for the action of the notice, if there is one, and an X to close it. It does not move the workspace. A card without a button closes after 8 seconds (D383).

A notice also shows when other programs keep the computer busy (D457).

Each notice also goes to the top of the **Notifications** tool window, with the time. While this tool window is open, a notice without a button shows only there. A notice with a button also keeps its card, because the list has no buttons. The tool window keeps the last 100 notices until Presswork closes. **Clear** (the trash icon in the header) removes them.
- If the window is narrower than 1000 pixels, the right pane or the side panels show next to the editor, but not both (D284). The side panels hide first. Click an icon on the left strip to see them, and click an icon on the right strip to see the right pane again. In a wider window, all of them show again.
- Drag the edge between two panes to change their sizes. Double-click it to get the usual sizes (D455).

## Status bar

The status bar shows the workflow stage, the open tasks and queries, and the diagnostics. It also shows the sync status, the team members in the document, and the Typst version.

In milestone 1, the status bar shows these items:

- The open file, or "No project open". The top bar shows the name of the project and where it is (D468).
- The connection to the server, at the right end (D468).
- "Not saved" if the open file has changes that are not saved. Click it to save the file.
- The duration of the last compilation and the position of the cursor, in the Write workspace. If the text has errors, "Not compiled" and the number of errors show in place of the duration. Click this text to go to the first error (D377).
- The Typst version that the project uses. If no installed version agrees with the pin of the project, the item shows a warning. Click it to open the Toolchains panel. The preview then shows the version with an **Install** button. The button opens the panel and installs the newest version that agrees with the pin (D284).
- The number of errors in the log of Presswork (D380).

The **Suggest** button starts or stops suggestion mode. While suggestion mode is on, the button stays pressed. Refer to [Editorial tools](editorial.md#suggestion-mode).

The Toolchains panel, the log panel, the chat panel, the inbox, and the notifications open at the bottom of the window.

With a server document, the status bar shows more items. If the window is narrow, the status bar hides the duration of the compilation, then the number of words, and then the cursor position (D232, D377). It always shows a failed compilation.

## Projects

A project is a folder with a `presswork.toml` manifest. The manifest has a `[project]` table:

| Key | Value | Default |
| --- | --- | --- |
| `name` | The name of the project. | No default. This key is necessary. |
| `main` | The path of the main Typst file, relative to the folder. | `main.typ` |
| `typst` | The Typst version that the project needs, for example `0.15`. | No pin |
| `typst-corrections` | `false` selects the pages of the official Typst (D386) | `true` |

Presswork ignores the keys that it does not know. So an older Presswork release can open a project from a newer release.

- To open a project, click **Open folder** in the top bar, select **Open folder…** in the Presswork menu, or push Ctrl+O. Then select the project folder.
- To make a project, select **New project…** in the Presswork menu. Select a template (D291). Then select or make a folder. Presswork writes `presswork.toml` and the files of the template if the folder does not have them, and opens the project (D205).
- The Write workspace shows the main file in the editor and its pages in the preview. To edit another file, click it in the files panel. The files panel also makes, renames, and deletes files. Refer to [Editor and preview](editor.md#files).
- To save the file in the editor, push Ctrl+S.
- If the folder is not a project, a notice describes the problem.

The manifest can also have `[[export]]` tables. Each table is an export profile:

| Key | Value | Default |
| --- | --- | --- |
| `name` | The name of the profile, for example `print`. | No default. This key is necessary. |
| `format` | `pdf`, `png`, `svg`, or `epub`. | `pdf` |
| `main` | A different Typst file of the project, for example `"cover.typ"` (D326). | The main file of the project |
| `standards` | The PDF standards of the file, for example `["a-2b", "ua-1"]`. | No standards |
| `output` | The path of the file, relative to the project folder. For PNG and SVG, `{p}` is the page number. `{0p}` is the page number with zeros at the start, so that all names have the same length. | The name of the main file next to the main file, with the extension of the format. For PNG and SVG, `-{p}` comes before the extension. |
| `ppi` | The resolution of PNG files. | `144` |
| `image-ppi` | The lowest resolution of images that preflight accepts. | No check |
| `page-size` | The trim size of each page, as width x height with a unit: `mm`, `cm`, `in`, or `pt`. For example `"148mm x 210mm"` or `"6in x 9in"`. | No check |
| `bleed` | The smallest bleed on each side of each page, for example `"3mm"` (D308). | No check |
| `safe-margin` | The smallest distance between a text and the edge of the page (D328). | No check |
| `max-ink` | The largest sum of the inks of a color in percent (D328). | No check |
| `icc-profile` | The ICC profile of the printer, as a path in the project folder (D376). | No default. The standard `x-4` needs this key. |
| `cover` | The cover image of an e-book, or the Typst file of the print cover (D324, D326). | No cover |
| `colors` | The colors that preflight accepts: `cmyk` for cyan, magenta, yellow, and black (CMYK), gray, and spot colors, or `gray` for gray colors only. | No check |

The names of the standards are `1.4`, `1.5`, `1.6`, `1.7`, `2.0`, `a-1b`, `a-1a`, `a-2b`, `a-2u`, `a-2a`, `a-3b`, `a-3u`, `a-3a`, `a-4`, `a-4f`, `a-4e`, `ua-1`, and `x-4`.

```toml
[project]
name = "Field Notes"

[[export]]
name = "print"
standards = ["a-2b"]
image-ppi = 300
page-size = "148mm x 210mm"
colors = "cmyk"
output = "out/field-notes-print.pdf"

[[export]]
name = "pages"
format = "png"
output = "out/pages/page-{0p}.png"
```

The manifest can also have a `[pages]` table with the settings for the look of a page. Each one is off at first, and only the corrected pages of the built-in Typst use them (D413):

| Key | Value | Default |
| --- | --- | --- |
| `room-after-italics` | `true` adds room between an italic letter and an upright character that is too close. | `false` |

The Typesetting QA panel shows these settings below the report.

A `[tests]` table is for the Python tests. `before-export = true` runs the tests before each export (D437). The default is `false`.

A `[typeset]` table is for the typesetting QA report (D194):

| Key | Value | Default |
| --- | --- | --- |
| `baseline-grid` | The distance between two lines of the baseline grid, as a number with a unit: `mm`, `cm`, `in`, or `pt`. For example `"13pt"`. The value must be larger than 0. | No grid and no grid check |
| `baseline-start` | The distance of the first grid line from the top of the page. | The baseline of the first line of body text in the document |
| `baseline-from` | `"page"` or `"margin"`. With `"margin"`, the grid starts at the top margin of each page, and `baseline-start` is the distance from this margin (D375). | `"page"` |
| `margins` | `true` finds text that goes into the margins, `false` does not (D375). | `true` |
| `widows` | `true` finds widows, `false` does not. | `true` |
| `orphans` | `true` finds orphans, `false` does not. | `true` |
| `stacked-hyphens` | The largest number of hyphenated lines in sequence that the report accepts. | `3` |
| `short-last-line` | The smallest number of characters, without spaces, that the last line of a paragraph must have. `0` accepts all last lines. | `5` |
| `loose-spacing` | The widest word space that the report accepts, in percent of the normal width of the space. The value must be 100 or more. | `150` |

```toml
[typeset]
baseline-grid = "13pt"
baseline-start = "30mm"
widows = false
stacked-hyphens = 2
loose-spacing = 180
```

### Export

The Publish workspace shows the export profiles of the project. If the manifest has no `[[export]]` tables, the workspace shows one PDF profile.

1. Select the **Publish** workspace.
2. Click **Export** next to the profile.
3. Read the result below the profile. It gives the files, the build report, and the preflight problems.
4. To see the source of a problem, click the problem. The Write workspace opens and selects the source in the editor.

The export uses the text in the editor, also the changes that you did not save. Presswork writes export files only in the project folder. If the project uses a Typst version that is not built in, that Typst program does the export, without preflight (D246).

Each export also writes a build report, `<profile name>.report.json`, in the folder of the export files. Refer to [Logs and diagnostics](logs.md) (D184).

### Export profiles

**Add profile** and **Edit** open a form with each setting of a profile (D300). A problem takes the place of the hint below its field, and Presswork does not write a profile that has a problem.

- Presswork writes only the values that changed. The comments, the sequence, and the line ends of the manifest stay.
- A new profile goes to the end of the manifest. The first new profile of a manifest without profiles also writes the built-in PDF profile, so that the list keeps it.
- The first click on **Remove** shows two buttons: **Remove** with the name of the profile, and **Keep**. The second click, on the red button, removes the profile. **Keep** is where the first button was, so a double click does not remove the profile.
- If the editor has unsaved changes of the manifest, Presswork asks the user to save them first.
- If a different program changed the profile in the file, Presswork writes nothing and shows the profiles of the file.

### Proof links

For a document on a server, the Publish workspace shows the proof links of the project (D296). If a project is open too, they show below its export profiles (D300). A reader opens the link in a web browser and does not need an account.

1. Type a name for the proof, and select how long the link stays open.
2. Click **Make a link**. Presswork sends an image of each page to the server.
3. Click **Copy the link**. Presswork shows the link only one time.

The list below shows each link with its state. The number of comments opens the comments of the readers, and a click on a comment opens its page in the Typeset workspace. A note shows the comment at its place. The list shows new comments at once (D445). **Close the link** deletes the page images and keeps the comments.

## Server projects

A server project opens with all its files, as a local project does (D304).

1. In the Presswork menu or on the Home tab, select **Connect to a server…**.
2. Type the server address, your email address, and your password. Then select **Sign in**. If the address does not start with `https://`, Presswork adds it.
3. The dialog closes. Select a project on the Home tab. A project without a Typst file gets `main.typ`.

The project opens in the Write workspace instead of the local project. The files panel shows its files, and the preview compiles all of them. Each change goes to the server at once, and the changes of the other persons appear in the editor. Your cursor stays at its place in the text.

The files panel makes, renames, and deletes files for all persons. **Add files…** copies files from the computer into the project. **New project…** can make a project on the server, and **Put on the server…** copies the open local project to it.

The status bar shows the path of the open file and the state of the connection:

| State | Meaning |
| --- | --- |
| Connecting | Presswork connects to the server and gets the document. |
| Live | Your changes go to the server, and the changes of the other persons come from the server. |
| Offline | The connection stopped. Presswork tries again every 3 seconds. Your changes stay in the document. They go to the server when the connection is live again. |

Presswork keeps the session in the credential store of the system. **Account…** has **Sign out on this device**.

After the sign-in, the chat and the library open for the first organization of the user, also without a project (D305). If the user is a member of more organizations, a list in the status bar selects the organization of the chat and the library. The list is next to the connection. A server project that opens selects its own organization.

The other persons in the document show in the status bar, each with the name in the color of the person (D221). Their cursors and selections show in the editor in the same colors. The name shows at the cursor for 3 seconds after each move (D286).

- With more than three other persons, one button takes the place of the names. It shows the initials of three persons and the number of the others. A click opens a list of all persons (D502).
- Click a name to follow the view of that person. An eye icon shows in the name. Click the name again, or type or click in the editor, to stop.
- When a person follows your view, a second icon shows in their name, and the tooltip says so.

**History** in the right pane lists the revisions of the project. Save a revision with a message, or click a revision to see the changes of the document since then (D223). Click **Pages** to compare the typeset pages of the revision with the current pages (D227). Click **Edit history** to move through the edit steps of the document with a slider. There you can restore the text after a step as suggestions (D224).

The **Tickets** icon at the left edge opens the tickets panel at the left of the editor. Its name shows the number of open tickets (D222).

- To add a ticket, select text, then click **+** (**Add a ticket**) in the panel or push Ctrl+Alt+M (Cmd+Option+M on macOS). Write the problem or the question, then click **Send**.
- The text of each open ticket has a tint in the editor.
- Click a ticket to select its text. Then you can write a reply, and resolve or open the ticket again.
- The tickets of other persons appear at once.
- If a person deletes all of the text of a ticket, the panel shows the deleted text.
- **Show the resolved tickets** shows the resolved tickets too.
- A ticket shows its assignee. To give a ticket to a member, click the ticket and select the member in **Assign to**. Select **Nobody** to remove the assignee (D225).
- Each ticket shows its number, for example `#12`. Write `#12` in a ticket, in a reply, or in a Typst comment to refer to ticket or task 12. The selected ticket shows **Mentioned in** with the tickets that refer to it. Refer to [Connections](connections.md#numbers-in-milestone-3) (D228).
- To notify a member about a ticket, write `@` and their name in the ticket or in a reply. After `@`, the panel shows at most five members whose name, or a word of their name, starts with the letters that you typed. Click a member to complete the name (D226).

The **Related** icon at the left edge opens the Related panel. It shows the tickets, the references in comments, and the citations of the section at the cursor. Refer to [Connections](connections.md#related-panel-in-milestone-3) (D229).

When a server document is open, the **Chat** icon at the right edge opens the chat of its organization. Refer to [Communication](communication.md).

When you are signed in to a server, the **Inbox** icon at the right edge has a mark when there are unread notifications. Click a notification to open its ticket, its task, or its chat channel. Refer to [Communication](communication.md#inbox-in-milestone-3).

If you open a local project, it takes the place of the server project. The connection and the chat stay open.

### Tasks

When a server document is open, the Plan workspace shows the tasks of its project (D135). Each line shows the title, the number, the assignee, and the due date of a task. A task that is in progress also shows **In progress**. The done tasks are below the open tasks, and an open task after its due date shows **Late** (D286).

- To set a task to done, click its check box. To set it back to open, click the check box again. The change goes to the server at once. If the server refuses the change, a message describes the problem and the list loads again.
- To add a task, type its title in the field at the top. Then select **Add** or push Enter.
- The details of a task also show its description and its comments, with a field to write a comment (D270). The line of a task shows the number of its comments.
- To change the assignee, the state, or the due date of a task, click the task (D411). The details open below the line of the task, for one task at a time. A second click closes them. Each change goes to the server at once, or into the offline queue.
- **Today**, **Tomorrow**, **In a week**, and **Remove** set the due date with one click (D286).
- The due date is a calendar date in the form of the country, for example `12/24/2026` in the United States (D504). The form `2026-12-24` works in each country. An empty field removes the date. A date that is not valid changes nothing, and a message shows the correct form.
- **List**, **Board**, and **Calendar** at the top select the view (D295). The board has a column for each state. Drag a task to a different column to change its state.
- The calendar shows one month, with each task on its due date. The week starts on the first day of the week in the country (D504). Drag a task to a different day to change the date. A task without a due date is below the calendar.
- While you drag a task, a copy of it follows the pointer, and the column or the day below the pointer gets the accent color (D392).
- A click on a task in the board or the calendar opens its details at the right.
- The list and the members load again each time that you select the Plan workspace.

Without a server document and without a server connection, the Plan workspace shows the chapters of the open project, with the words and the first page of each chapter (D364).

**Your tasks** is a second list in the Plan workspace (D269). It shows the open tasks of the user from all projects, and below them the open tickets that are assigned to the user (D480). Each line shows the title, the project, the number, and the due date. A late task shows **Late**, and a task for today shows **Due today**. If the tasks come from more than one organization, each line also shows the organization.

- When no project list is open, the Plan workspace shows **Your tasks**. This applies when the user is connected to a server. When a project list is open, the buttons **Your tasks** and **Project tasks** change between the lists.
- Click a line to open the task in the list of its project, with its details. The check box sets the task to done.
- The list loads again each time that it opens. It also loads again when a person gives a task to the user.

### Library

When a server document is open, the Research workspace shows the library of its organization (D141). Refer to [Library](library.md). Without a server document, the workspace shows the PDF files and the bibliographies of the open project (D364). The library has a list of the works and a panel with the details of the selected work (D299).

- The header of the list has the name of the library, a sort button, and a button with a plus sign. The plus button opens a menu with the three ways to add a source.
- Each work has a row with its title, year, creators, and a sign for the state of its file. The list builds only the rows that show, so it stays fast with hundreds of works.
- The field above the list filters the works by title, creator, year, and citation key. The number of the shown works is above the field. The sort is by title, by creator, or by year, with the newest year first.
- The details show the creators, the citation key with a copy button, and the editions. Each edition shows its year, publisher, language, translators, and number of pages with text. The standard edition shows "Standard edition". The actions of an edition show when the user selects the edition.
- **Read** is the only button with the accent color. It opens the standard edition. If the standard edition has no file, it opens the first edition that has one. If no edition has a file, **Add its PDF…** takes its place.
- If the library is narrower than 720 pixels, the details take the place of the list. **All works** goes back to the list.
- A form opens in the place of the details, so the list stays in view in a wide window.
- After a click in the library, the keyboard also operates it. The arrow keys, Page Up, and Page Down select a work, and Enter reads it. A letter goes into the filter. Escape closes one thing at a time, in the sequence menu, form, details, search in the pages, and filter.
- To add a work, select **Add PDF…** in the plus menu and select a PDF file. Presswork proposes a title from the file name and a citation key from the title. Type the data of the edition, change the values if necessary, then select **Add**. Presswork uploads the file. The limit for one file is 64 MiB.
- A work can come from its digital object identifier (DOI) or International Standard Book Number (ISBN). Select **Add by DOI or ISBN…** in the plus menu, type the number, and click **Find and add** (D294). Presswork gets the title, the authors, and the edition from the service.
- To add the works of a bibliography, select **Import…** in the plus menu. Then select a BibTeX, BibLaTeX, or Hayagriva file (D280). Presswork skips the works that have a citation key of the library. It shows the number of works that it added and skipped. If an entry of a BibTeX file has an error, Presswork adds the others. Then it shows the key of each entry that it did not read. If it can read no entry, it shows the reason.
- An imported work has no file. To add one, select the work, then **Add its PDF…**.
- To add an edition, for example a translation, select **Add edition…** in the details of the work and select its PDF file.
- To change the standard edition, click an edition, then select **Make standard** (D146).
- After the upload, the edition shows "The server reads the text of the pages." When the server is ready, the list changes at once and shows the number of pages with text. If the server cannot read the file, the edition shows the reason.
- To correct the printed page numbers of an edition, click the edition, then select **Page numbers…** (D147). Each correction shows its first PDF page and its first printed page, for example "PDF page 15 is printed page 1". To add a correction, type the PDF page and the printed page. Select the style (Arabic numbers, small Roman numbers, or capital Roman numbers), then select **Add correction**. Select **Save** to send the corrections to the server.
- To find a passage, open **Find in the pages**, type words, and push Enter. This is a search on the server, so it is in its own tab. The results show each page that has all the words, with its printed page number and the text around the words.
- To read the file of an edition, select **Read** in the details, or **Open the page** below a result (D297). The reader takes the place of the library until you select **Library** or push Escape.
  - The pages have the resolution of the display, so the letters are sharp on a display with a high scale.
  - The page field shows the printed page number. If this is not the number of the PDF page, the place in the file is next to the field, for example "105 (1 of 2)". Type a printed page number and push Enter to go to that page.
  - Type words in **Find in the file** and push Enter. Push Enter again to go to the next place.
  - Drag across the text to select it, or double-click a word. Select **Copy**, or push Ctrl+C (Cmd+C on macOS).
  - **Cite this page** puts the citation of the page at the cursor of the document. With a selection, **Cite the quotation** also puts the selected text there.
- To cite a page, select **Cite** below a result. Presswork opens the Write workspace and puts `@key[p. N]` at the cursor, with the printed page number. If the document has no `#bibliography`, Presswork adds `#bibliography("library.yml")` at the end. A result from an edition that is not the standard edition shows "Not the standard edition" and has no **Cite**.
- To cite a work without a page, select **Cite work** in the details of the work. Presswork puts `@key` at the cursor.
- Presswork gives the Typst engine the file `library.yml` with the standard editions of the works. So the citations compile in the preview.

## Home dashboard

The home dashboard is the start page. It shows:

- Your tasks and your inbox.
- The deadlines of the next days.
- Your recent projects.
- The activity of your teams.

From the home dashboard, you can also:

- Open a local folder.
- Make a new project from a template or a brand kit: book, periodical, documentation, or paper.
- Connect to a server and open a server project.
- Open the Typst scratchpad. Refer to [Typesetting tools](typesetting-tools.md).

In milestone 2, the home dashboard has these parts (D214):

- **Home** is the first tab of the workspace bar. Presswork starts with it.
- The first line has a search field and the buttons **New project…**, **Open folder…**, and **Connect to a server…**. They do the same as the items of the Presswork menu. **Scratchpad** opens the Typst scratchpad (D215). Before the first project, there is no search field, and a note shows where to start (D385).
- With a server, **For you** and the news stand side by side below the first line. They have the same height. The projects have the full width below them (D503). In a narrow window, the news is at the end of the page.
- **For you** has the unread messages, the open tasks, and the open tickets of the person, five rows at most. A click opens the item. **Show all** opens **Your tasks** in the Plan workspace.
- The card with the news shows the titles of the newest version. A click opens **New in Presswork**, a dialog with the news of each version.
- Each organization of the server has a group with its projects (D304). The row of a project shows its stage with one bar for each of the six stages, the finished tasks, the open tickets, the next date, and who changed it last. A click opens the project.
- **On this computer** is below the groups of the server. With a server, it shows the four newest projects and a row that shows all of them.
- **On this computer** shows the last 10 local projects that you opened, the newest first, with the name and the folder. A click opens the project and asks about the changes that are not saved, as **Open folder…** does. If the folder is not there, the row says so, and a click gives a note. The menu of a row removes the project from the list. If the folder is not there, the row also has an **X** button for this. The folder stays on the disk.
- Presswork keeps the list in the file `recent-projects.json` in the local data folder, because the paths belong to the computer.

## Operating system integration

- Presswork registers itself for `.typ` files and for `presswork.toml` files.
- The file managers show thumbnails of Typst documents, and macOS Quick Look shows a preview.
- The jump lists of Windows and the dock menu of macOS show recent projects.

In milestone 2, Presswork opens a folder or a file from the command line (D218):

```sh
presswork books/novel
presswork books/novel/chapters/one.typ
```

- A folder opens as a project, as **Open folder…** does.
- A file opens in its project. The project is the nearest folder above the file with a `presswork.toml` file. Presswork opens the project and then shows the file in the editor.
- If the file is not in a project, or the path is not there, Presswork starts with the scratchpad and gives a note.
- Presswork uses the first argument that does not start with `-`. A relative path starts at the current folder.
- The file associations of the installers use this argument.

Only one Presswork runs for each user (D219):

- When Presswork already runs, a second start does not open a second window. It gives its path to the Presswork that runs and stops. Without a path, it only brings the window to the front.
- The Presswork that runs brings its window to the front and opens the path. If there are changes that are not saved, it asks about them first. A path outside a project only gives a note.

The installers offer Presswork for Typst files and project folders (D220):

- On Windows, Presswork is in the **Open with** list of `.typ` files. It does not replace the default program of `.typ` files. The context menu of a folder, and of the empty area in a folder, has **Open with Presswork**.
- On Linux, the Debian package (DEB) and Red Hat package (RPM)s add the media type `text/vnd.typst` for `.typ` files and `application/x-presswork-project` for `presswork.toml` files. Presswork can open the two types.
- On macOS, the Finder opens `.typ` files in Presswork. Presswork is in the **Open With** list of folders and `.toml` files. macOS sends the files and the `presswork://` links to the Presswork that runs. They are not on the command line (D513).
- A `.typ` file outside a project opens with a note only (D218).

## Splash screen

A splash screen shows while Presswork starts (D438). It has the sign of Presswork with a typesetter at work in it, the name, and the first two numbers of the version with the name of the release. Below them, a line shows what Presswork loads, for example the fonts or the name of the project. The splash screen stays for two seconds or more, and the first window opens after this time (D444). There is no splash screen when Presswork already runs.

The background is in `crates/presswork/splash`. `uv run draw.py` in this folder draws it from the plate. A new major release can have a new plate that agrees with its name.

## Accessibility

- You can use all functions with the keyboard.
- All themes have a contrast ratio of 4.5:1 or more for text. High contrast has 7:1 or more. Tests measure each text color on each surface. Disabled text is the only exception.
- The interface scale can change from 75% to 200%.
- iced does not have screen reader support at this time. Presswork adds it when iced gets AccessKit integration.

## Platform conventions

- On macOS, shortcuts use Cmd. On Windows and Linux, shortcuts use Ctrl.
- On Windows and Linux, the Presswork menu in the top bar has all commands. On macOS, the menu bar at the top of the screen has them, and the top bar does not have a menu (D519).
- On macOS, Cmd+W closes the file, and then the window. A new window has a place beside the window before it.
- Presswork uses the native file dialogs of each platform. On Linux and Windows, a dialog belongs to the window that opens it, so it cannot go behind this window. The dialog for a project folder starts beside the open or the newest project (D443).
