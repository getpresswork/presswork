# Typst versions

![The Toolchains panel with the installed and the available Typst versions](../images/toolchains.png)

Presswork has a built-in Typst engine. A project can also need a different Typst version, for example an older version for an older document.

## Pin a version

Add `typst` to the `[project]` table of `presswork.toml`:

```toml
[project]
name = "Field Notes"
typst = "0.14"
```

The value is a version requirement. `0.14` accepts each 0.14 release. `=0.14.2` accepts only 0.14.2. Presswork selects the version in this sequence:

1. If the project has no pin, or the pin accepts the built-in version, Presswork uses the built-in engine.
2. If not, Presswork uses the newest installed version that agrees with the pin.
3. If no installed version agrees, the status bar shows a warning. Click it to open the Toolchains panel.

## Install a version

1. Select **Typst versions** in the Presswork menu, or click the Typst version in the status bar.
2. The panel lists the installed versions and the versions that are available on GitHub.
3. Click **Install** next to a version. Presswork downloads it, checks its digest, and installs it.
4. Click **Use for this project** to write an exact pin into `presswork.toml`. Presswork keeps the comments and the layout of the file.

**Remove** deletes an installed version. Presswork lists Typst 0.11.0 and later.

## What changes with a different version

With a version that is not built in, the preview and the exports use that version. Completion, tooltips, and go to definition use the built-in engine, because they need only the text. These functions need the pages of the built-in engine, and are not available then:

- Jumps between the text and the pages, and the outline.
- The guides, the problem marks, the typesetting QA report, and page compare.
- The preflight checks of exports.
