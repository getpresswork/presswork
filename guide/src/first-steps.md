# First steps

## The window

![The Home tab with the start buttons and the recent projects](../images/home.png)

The bar at the top of the window has these items:

- **Presswork** opens the Presswork menu. It has new project, open folder, save, and connect to a server. It also has the Typst versions, the Typst documentation, Typst packages, the settings, logs, and quit. Select **Settings…** to change the colors, the light or dark mode, or the size of the interface. Refer to [Settings](settings.md). At first, Presswork uses the light or dark mode of your system. On macOS, this menu is not in the window. The menu bar at the top of the screen has its commands, so look there when this guide names the Presswork menu.
- The workspace tabs: **Home**, **Plan**, **Research**, **Write**, **Typeset**, and **Publish**. Each workspace is a layout for one activity.
- The name of the open project, and [where the project is](connect.md#where-your-project-is): on this computer or on a server.
- The magnifying glass opens [Search everywhere](shortcuts.md), which finds files, headings, and commands.
- **Open folder** opens a project folder.

**New window** in the Presswork menu (**File** on macOS) opens one more window with the Home tab. Each window shows one project. If a project is open in a window already, Presswork shows that window. To close only that window, click X at the top right, or the red button on macOS. Presswork keeps the size and the position of the window for each project. When you open the project again, its window goes back to them.

The status bar at the bottom shows the open file, the time of the last compilation, and the cursor position. It also shows the Typst version. If Presswork itself has a problem, it shows the number of log errors.

The icons at the left and right edges of the window open and close the panels. Point at an icon to see its name. An icon with a mark has unread items. The last two icons at the left change between light and dark, and open the settings.

Drag the space between two panes to make one of them larger. Double-click this space to go back to the usual sizes.

On Windows and Linux, Presswork draws its own title bar. Drag an empty area of the top bar to move the window. Double-click it to maximize the window.

If a dialog covers something that you want to see, drag an empty area of the dialog to move it.

## The Home tab

Presswork starts with the **Home** tab. It has:

- A search field for the projects, and the buttons **New project…**, **Open folder…**, and **Connect to a server…**.
- **Scratchpad**, which opens the Typst scratchpad.
- With a server, **For you**: your unread messages, and the tasks and tickets that wait for you. Click one to open it.
- The changes in this version. Click them to read more, and to see the changes in older versions.
- With a server, a group for each of your organizations. Each book shows its stage, the finished tasks, the open tickets, the next date, and who changed it last. Click it to open the book.
- **On this computer** shows the last 10 projects that you opened, with their pages and words. Click a project to open it. To remove a project from the list, right-click it and select **Remove from the list**. The folder stays on the disk.

## The scratchpad

The scratchpad is a Typst document outside of projects. Use it to try an idea. Presswork saves the scratchpad after each change, so it is there when you start Presswork again. The scratchpad cannot read other files, for example images.

## Make a project

1. Select **New project…** on the Home tab or in the Presswork menu.
2. Select a template: **Empty**, **Book**, **Article**, or **Report**.
3. Click **Select a folder…**. Select an empty folder, or make a new folder. Its name is the title of the project.
4. Presswork writes `presswork.toml` and the files of the template in the folder. Then it opens the project.

The templates are normal Typst files, and you can change each line. **Book** has one file for each chapter in the `chapters` folder. **Article** has a list of works in `works.bib`.

The Write workspace shows `main.typ` in the editor and its pages in the preview.

## Open a project

A project is a folder with a `presswork.toml` file. To open a project, click **Open folder** or push Ctrl+O (Cmd+O on macOS), and select the folder.

To use an existing Typst project, open its folder. Presswork says that the folder has no `presswork.toml`. Select **Make it a project**. Presswork adds the file with the name of the folder and picks the main file:

1. `main.typ`, if the folder has it.
2. Else the one Typst file at the top level of the folder.
3. Else the Typst file that no other Typst file includes.

Presswork changes no other file. To use a different main file, change `main` in `presswork.toml`:

```toml
[project]
name = "Field Notes"
main = "book.typ"
```

`main` is the path of the main Typst file. The default is `main.typ`. Refer to [Project files](project-files.md).

You can also open a project from a terminal. A file opens in its project:

```sh
presswork books/field-notes
presswork books/field-notes/chapters/one.typ
```

Only one Presswork runs at a time. If Presswork runs already, the path opens in the window that has the project. If no window has the project, the path opens in the window that you used last.

## Save your work

Presswork saves each changed file of the project about 1 second after your last change. It also saves before it opens a different file or project, and before it closes. You can still undo your changes after a save. To save at once, push Ctrl+S (Cmd+S on macOS).

If another program changes a file and you have no unsaved text in it, Presswork shows the new text when you go back to its window. It also reads the other files of the project again: the pages, the file list, and the settings in `presswork.toml` follow the change.

To save only with Ctrl+S, select **Settings…** in the Presswork menu, then clear **Save text automatically**.

In these conditions, Presswork does not save a file automatically:

- Presswork cannot write the file, for example because the disk is full. A note says so.
- Another program changed the file while you had unsaved text in it. A note says so, and the file on the disk stays as it is. Select **Use the text on the disk** to read the file again. Or push Ctrl+S to replace the file with your text. Presswork keeps the text of the other program as an earlier version. Refer to [History](history.md).
- Presswork stopped before it saved, and the note about the unsaved text is open. Close the note to keep that text. To go back to the files on the disk, select **Use the saved files**, then **Delete the unsaved text**.

When a file is not saved, a dot shows after its name in the files panel. The status bar then shows **Not saved**. Click **Not saved** to save.

If a file is not saved when Presswork closes or opens a different project, a dialog names the file. **Save** saves all changed files. **Do not save** removes the changes. **Cancel** keeps the open project.

## Help

Push F1 to open the Typst documentation next to the editor. The Presswork menu has the other commands. To find a file or a command by its name, push Shift two times, or click the search icon in the top bar. Type some letters of the name, select a result with the arrow keys, and push Enter. Refer to [Keyboard shortcuts](shortcuts.md).
