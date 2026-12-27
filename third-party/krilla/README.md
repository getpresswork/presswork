# krilla with the patches of Presswork

[krilla](https://github.com/LaurenzV/krilla) is the library that Typst uses to write PDF files. Presswork uses the official release with a small number of patches. This folder contains the patches and the changed crate. [D376](../../docs/src/design/decisions.md) tells the reason.

The folder has the same structure as [the folder for Typst](../typst/README.md), and its rules apply here too. The root `Cargo.toml` uses the changed crate in its section `[patch.crates-io]`.

krilla has the MIT License and the Apache License 2.0. Presswork uses it with the Apache License 2.0. A changed file starts with a comment that tells it. `NOTICE.md` has the notices of krilla for its parts from other projects.

## The patches

| Patch | Effect |
| --- | --- |
| Write PDF/X-4 files | krilla can write files for printers with the standard PDF/X-4. |
| Do not use deprecated constants | The Rust compiler gives no warnings. |

## Change a patch

1. Clone krilla with the patches. Each patch is one commit:

   ```sh
   bash .github/scripts/typst-patches.sh open krilla ../krilla-presswork
   ```

2. Change the code in the clone, and commit it.
3. Run the tests of krilla in the clone:

   ```sh
   cargo test --workspace
   ```

4. Write the commits into this folder:

   ```sh
   bash .github/scripts/typst-patches.sh save krilla ../krilla-presswork
   ```

5. Run the tests of Typst and of Presswork. The file for Typst tells how.

## Move to a new version

Typst selects the version of krilla. When Presswork moves to a new Typst version, look at the version of krilla in its `Cargo.lock`. If it is different, move these patches first, in the same way as the patches for Typst. The tags of krilla have the form `krilla-v0.8.2`.
