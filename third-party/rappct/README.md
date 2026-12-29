# rappct with the patches of Presswork

[rappct](https://github.com/cpjet64/rappct) starts a program in an app container of Windows. Presswork uses it for the sandbox of the Python tests ([D462](../../docs/src/design/decisions.md)). Presswork uses the official release with a small number of patches. This folder contains the patches and the changed crate.

The folder has the same structure as [the folder for Typst](../typst/README.md), and its rules apply here too ([D447](../../docs/src/design/decisions.md)). The root `Cargo.toml` uses the changed crate in its section `[patch.crates-io]`. The crate here has only its source code, without its tests, its examples, and its documents.

rappct has the MIT License, and `LICENSE` contains its text. A changed file starts with a comment that tells it.

## The patches

| Patch | Effect |
| --- | --- |
| Start a program without capabilities on Windows 11 | The Python tests of a project start on Windows 11. |
| Tell why Windows did not start a program | If the sandbox does not start, the message has the reason that Windows gave. |
| Compile without a warning | A build of Presswork on Windows shows no warning from rappct. |

## Change a patch

1. Clone rappct with the patches. Each patch is one commit:

   ```sh
   bash .github/scripts/typst-patches.sh open rappct ../rappct-presswork
   ```

2. Change the code in the clone, and commit it.
3. Run the tests of rappct in the clone, on a computer with Windows 11. Windows Server accepts some calls that Windows 11 refuses:

   ```sh
   cargo test --lib --test windows_launch
   ```

4. Write the commits into this folder:

   ```sh
   bash .github/scripts/typst-patches.sh save rappct ../rappct-presswork
   ```

5. Run the tests of `presswork-sandbox` on Windows.

## Move to a new version

1. Clone rappct with the patches, as above.
2. Get the new release, and move the patches to it. In this example, the new version is 0.13.4:

   ```sh
   git fetch --depth 1 origin tag rappct-v0.13.4
   git rebase --onto rappct-v0.13.4 rappct-v0.13.3
   ```

3. If rappct now has its own correction, remove the patch with `git rebase --skip`.
4. Run the tests of rappct, then save the patches, as above.
5. Change the version of rappct in the root `Cargo.toml` and in `Cargo.lock`, and run the tests of Presswork.
