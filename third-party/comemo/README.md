# comemo with the patches of Presswork

[comemo](https://github.com/typst/comemo) is the library that Typst uses to keep results and to use them again. Presswork uses the official release with a small number of patches. This folder contains the patches and the changed crate. [D420](../../docs/src/design/decisions.md) tells the reason.

The folder has the same structure as [the folder for Typst](../typst/README.md), and its rules apply here too. The root `Cargo.toml` uses the changed crate in its section `[patch.crates-io]`. Presswork does not change the crate `comemo-macros`.

comemo has the MIT License and the Apache License 2.0. Presswork uses it with the Apache License 2.0. A changed file starts with a comment that tells it.

## The patches

| Patch | Effect |
| --- | --- |
| Keep the parts of a result as long as the result | An edit that moves page numbers needs approximately half the time in a long book. |
| Compile without a warning | `cargo build` shows no warning about a type without a use. |

## Change a patch

1. Clone comemo with the patches. Each patch is one commit:

   ```sh
   bash .github/scripts/typst-patches.sh open comemo ../comemo-presswork
   ```

2. Change the code in the clone, and commit it.
3. Run the tests of comemo in the clone:

   ```sh
   cargo test --package comemo --all-features
   cargo rustc --package comemo --lib -- -D warnings
   ```

4. Write the commits into this folder:

   ```sh
   bash .github/scripts/typst-patches.sh save comemo ../comemo-presswork
   ```

5. Run the tests of Typst and of Presswork. The file for Typst tells how.

## Move to a new version

Typst selects the version of comemo. When Presswork moves to a new Typst version, look at the version of comemo in its `Cargo.lock`. If it is different, move these patches first, in the same way as the patches for Typst. The tags of comemo have the form `v0.5.1`.
