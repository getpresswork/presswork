# iced with the patches of Presswork

[iced](https://github.com/iced-rs/iced) is the library that makes the interface of Presswork. Presswork uses the official release with a small number of patches. This folder contains the patches and the changed crates. [D447](../../docs/src/design/decisions.md) shows the reason.

The folder has the same structure as [the folder for Typst](../typst/README.md), and its rules apply here too. The root `Cargo.toml` uses the changed crates in its section `[patch.crates-io]`. All other iced crates come from crates.io.

iced has the MIT License, and `LICENSE` contains its text. A changed file starts with a comment that says so.

## The patches

| Patch | Effect |
| --- | --- |
| Keep the theme of the system when a window opens | On a dark Linux desktop, Presswork starts with its dark colors. |
| Compile without a warning | A build of Presswork shows no warning from iced. |
| Keep the scroller large enough to grab | The handle of a scroll bar has a length of 24 pixels or more, also in a book of 1,000 pages. |
| Type no character for a shortcut in a text field | Ctrl+Comma and Alt with a digit operate also from a text field or a note, and the text gets no character. |
| Turn the wheel for a pinch on a touchpad | On macOS, two fingers change the size of the pages. |
| Draw an aligned text again when it changes | The number of a new line shows at once, also on a computer without a graphics processor. |
| Choose from an open pick list with the keyboard | The keys move through the list of an **Assign to** field, and Enter selects a person. |
| Draw a shadow only in the changed area of a picture | On a computer without a graphics processor, a window keeps its color while its content changes, and it leaves no shadow when it closes. |

## Change a patch

1. Clone iced with the patches. Each patch is one commit:

   ```sh
   bash .github/scripts/typst-patches.sh open iced ../iced-presswork
   ```

2. Change the code in the clone, and commit it.
3. Run the tests of the changed crates in the clone:

   ```sh
   cargo test --package iced_winit --features linux-theme-detection
   cargo test --package iced_widget --lib
   cargo test --package iced_tiny_skia
   ```

4. Write the commits into this folder:

   ```sh
   bash .github/scripts/typst-patches.sh save iced ../iced-presswork
   ```

5. Run the tests of Presswork.

If a patch changes one more crate, add this crate to `crates.txt` before you save. The `checksum` in `Cargo.lock` is its digest. After you save, add the crate to the root `Cargo.toml`.

## Move to a new version

Each crate of iced has its own version, and most releases have no tag. So `crates.txt` has the commit of the newest release, and the tag that a clone gets.

1. Clone iced with the patches, as above.
2. Find the commit of the new release. The file of the crate on crates.io has it in `.cargo_vcs_info.json`.
3. Write the commit, its tag, and the version and the digest of each crate into `crates.txt`. The tag is the name and the version of the crate. The index of crates.io gives each digest as `cksum`, for example in `https://index.crates.io/ic/ed/iced_winit`.
4. Get the commit, and move the patches to it. In this example, the new version is 0.14.2:

   ```sh
   git fetch --depth 1 origin COMMIT
   git tag iced_winit-0.14.2 FETCH_HEAD
   git rebase --onto iced_winit-0.14.2 iced_winit-0.14.1
   ```

5. If iced now has its own correction, remove the patch with `git rebase --skip`.
6. Run the tests of iced, then save the patches, as above.
7. Change the versions of the iced crates in the root `Cargo.toml` and in `Cargo.lock`, and run the tests of Presswork.
