# Typst documentation and packages

## Documentation

![The Typst reference next to the editor, with a typeset example](../images/docs.png)

**Docs** in the right pane shows the Typst reference for the Typst version in Presswork. It does not need the network.

- Click **Docs**, push F1, or select **Typst documentation** in the Presswork menu.
- Type in the search field to find a function, a type, or a module. Enter opens the first result.
- Each page shows the description, the parameters, and the examples. Below each example, Presswork shows its typeset result.
- Push F12 on a function of the Typst library in the editor to open its page.
- Links to the Typst guides and the tutorial open typst.app in your web browser.

## Packages

![The Packages tab with a package and its README](../images/packages.png)

**Packages** in the right pane finds packages of [Typst Universe](https://typst.app/universe).

1. Click **Packages**, or select **Typst packages** in the Presswork menu.
2. Type words in the search field. Packages with the words in their name come first.
3. Select a package to see its description, authors, license, versions, and README. The details also show whether the package works in the Typst of Presswork.
4. Click **Insert import** to put the `#import` line above the cursor. **Copy import** copies the line. To see the source of the package in your web browser, click the address next to **Repository**.

A warning sign in the list marks a package that does not work in this version of Typst. Most of these packages are old.

When a document imports a package that is not on your computer, Presswork downloads it during the compilation. Presswork uses the standard Typst package folders, so the Typst command-line tool uses the same packages. If you install a package while Presswork is open, Presswork finds it after some seconds.

### Your own packages

![The Packages tab with a package from a folder on this computer](../images/packages-own.png)

**Your packages**, above Typst Universe, has the packages on this computer that are not from Typst Universe. To use a package that you work on:

1. Click the folder with the plus sign beside the search field.
2. Select the folder that has the `typst.toml` file of the package.
3. Click **Insert import**. The import has the namespace `@local`, for example `#import "@local/letterhead:1.2.0"`.

Your documents use the files in that folder. So a change in the package shows in the preview as soon as you save it, and you do not have to install the package. The exports, the Python tests, and `presswork-cli` on this computer use the same folders.

The import must have the version that is in `typst.toml`. If you change the version there, also change it in your documents.

**Remove from the list** does not delete the folder. **Move to the trash…** asks first, and then moves the folder to the trash of your system. Right-click a package to see its commands.

A package that you put into the `local` folder of Typst also shows here. That folder is `~/.local/share/typst/packages/local` on Linux, `~/Library/Application Support/typst/packages/local` on macOS, and `%APPDATA%\typst\packages\local` on Windows.

### Packages from a Git repository

![The Packages tab with a package from Git](../images/packages-git.png)

If a package is in a Git repository, your project can get it from there. Each person who opens the project then gets the same version. [Git](https://git-scm.com) must be on your computer.

1. Open your project, and then the **Packages** tab.
2. Click **Add a package from Git**, at the right of the search field.
3. Type the address of the repository, for example `https://example.org/press/letterhead`, and click **Add**.

Presswork gets the newest version, and writes the package into [`presswork.toml`](project-files.md):

```toml
[packages]
letterhead = { git = "https://example.org/press/letterhead" }
```

Import the package with the namespace `@local`:

```typ
#import "@local/letterhead:1.2.0": letter
```

The version is a tag of the repository, `v1.2.0` or `1.2.0`. To use a newer version, select the package, click **Get the newest version**, and change the number in your import.

If you open a project from a different person, Presswork shows the address of each repository first. It connects only after you click **Download**.

For a private repository, use an address that already works with Git on your computer. An address such as `git@example.org:press/letterhead.git` uses your SSH key. If the key has a passphrase, unlock it first, because Presswork cannot ask for it.

### Packages of your team

![The Packages tab with a package of a team](../images/packages-team.png)

When you are signed in to a [server](connect.md), the Packages tab also shows the packages of each of your organizations. You use them in the same way as your own packages, with the namespace `@local`.

Presswork downloads a package when a document needs it, and keeps it on your computer. After that, the document also compiles without the server. A project on the server uses only the packages of its organization, so each member gets the same pages.

If the same version is in **Your packages** too, your documents use that one.

An administrator publishes the first version of a package:

1. Add the folder of the package, as in [Your own packages](#your-own-packages).
2. Select the package and click **Publish to** with the name of the organization.

The files of a published version cannot change. To make the next version, refer to [Change a package on the server](#change-a-package-on-the-server).

To delete a version, select it and click **Delete this version**. The documents of persons who already have that version still compile.

Right-click a package for the commands that change all its versions:

- **Move to the archive** takes the package out of the list. The documents that import it still compile, also on a new computer. A new version takes the package out of the archive.
- **Delete…** asks first. After that, no new computer can get the package.

The server keeps a deleted version or package for one year. Until then, an administrator can restore it from the **Archive** of the organization. Refer to [Archive and delete projects](connect.md#archive-and-delete-projects).

To publish from a script, or to use the packages of your team in one, refer to [The command-line tool](export.md#packages-of-your-team).

### Change a package on the server

![The Publish tab with the draft of a package](../images/draft.png)

You change a template or package of your team in Presswork, together with the other persons of the organization:

1. Select the package in the Packages tab and click **Edit**. Its files open as a draft on the server. If a project is open, the draft opens in a new window.
2. Change the files. The draft is a project on the server, so your changes go to the other persons while you type.
3. To see the change in a book, open the Publish tab and click **Preview in a book…**. Select a book. It opens in its own window and shows each change to the draft. The files of the book stay the same.
4. On the Publish tab, examine the number of the version and click **Publish**. Presswork writes the number into `typst.toml` and into the examples of the package.

The preview of the draft shows the template of the package. For a package without a template, it shows `example.typ` or the first document in the folder `examples`. If the package has none of these, the draft gets a new `example.typ`, which does not go into the published package.

Only an administrator can start a draft and publish it. While a package has a draft, each member of the organization can open it with **Edit** and change it. A package has one draft, which stays after the publication.

A book that shows a draft has a notice with **Stop**. Click it to go back to the published version. You cannot export the book or make a proof link before that.

No book changes to a new version by itself. If a book uses an older version, a notice in the book has the button **Use the new version**. It changes all imports of the package in the book. If you close the notice, the Packages tab still has **Use in this book**.

To remove a draft, right-click the package and select **Delete the draft…**. The published versions stay.
