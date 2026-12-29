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
3. Select a package to see its description, authors, license, versions, and README. The details also tell whether the package works in the Typst of Presswork.
4. Click **Insert import** to put the `#import` line above the cursor. **Copy import** copies the line. **Repository** opens the source of the package in your web browser.

A warning sign in the list marks a package that does not work in this version of Typst. Most of these packages are old.

When a document imports a package that is not on your computer, Presswork downloads it during the compilation. Presswork uses the standard Typst package folders, so the Typst command-line tool uses the same packages. If you install a package while Presswork is open, Presswork finds it after some seconds.
