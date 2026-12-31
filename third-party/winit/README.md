# winit with the patches of Presswork

[winit](https://github.com/rust-windowing/winit) opens the windows of Presswork and gets the events from the system. iced, the library of the interface, uses it. Presswork uses the official release with a small number of patches. This folder contains the patches and the changed crate. [D511](../../docs/src/design/decisions.md) shows the reason.

The folder has the same structure as [the folder for Typst](../typst/README.md), and its rules apply here too. The root `Cargo.toml` uses the changed crate in its section `[patch.crates-io]`. The crate here contains only the source code. The tests, examples, and documents of winit are in its own repository.

winit has the Apache License, Version 2.0, and `LICENSE` contains its text. A changed file starts with a comment that says so.

## The patches

All patches change only the behavior on macOS.

| Patch | Effect |
| --- | --- |
| Keep an accessory application out of the Dock while it starts | The splash screen is a separate program. It does not add a second icon of Presswork to the Dock. |
| Give the application the files and the links that macOS opens | A person can open a file or a project of Presswork from the Finder, and a `presswork://` link from a browser. |
| Send the keys of the Edit menu to the window | The Edit menu in the menu bar operates in the text of Presswork and in the dialogs of the system. |
| Give the window the keys of a menu command | The menu bar shows Cmd+F, and the PDF reader can still use these keys for its own search. |
| Put a new window beside the window in front on macOS | A new window does not cover the window before it, also on the screen of a small laptop. |
| Report each change of the system theme on macOS | Presswork changes to dark or light together with the system, and not only at its next start. |
| Close a window of the system with a menu command on macOS | Cmd+W closes the window **About Presswork** when it is in front, and not the window behind it. |
| Go back to the place before full screen on macOS | After focus mode, the window has the size and the place from before, also when Presswork opened it at its kept place. |
| Put the window buttons at the center of a higher title bar on macOS | The close, minimize, and zoom buttons are in line with the tabs of the top bar, at each interface scale. |

## Change a patch

1. Clone winit with the patches. Each patch is one commit:

   ```sh
   bash .github/scripts/typst-patches.sh open winit ../winit-presswork
   ```

2. Change the code in the clone, and commit it.
3. Run the tests of winit in the clone, on a Mac:

   ```sh
   cargo test --lib
   ```

4. Write the commits into this folder:

   ```sh
   bash .github/scripts/typst-patches.sh save winit ../winit-presswork
   ```

5. Start Presswork on a Mac. If you do not have a Mac, use the workflow "Drive on macOS".

## Move to a new version

1. Clone winit with the patches, as above.
2. Get the new release, and move the patches to it. In this example, the new version is 0.30.14:

   ```sh
   git fetch --depth 1 origin tag v0.30.14
   git rebase --onto v0.30.14 v0.30.13
   ```

3. If winit now has its own correction, remove the patch with `git rebase --skip`.
4. Run the tests of winit, then save the patches, as above.
5. Change the version of winit in the root `Cargo.toml` and in `Cargo.lock`, and run the tests of Presswork.
