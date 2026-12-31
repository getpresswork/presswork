# Presswork

Presswork is a typesetting and publication workbench for [Typst](https://typst.app). It has a desktop application for Windows, Linux, and macOS, and a server for publishing teams.

> **Status:** Prereleases of Presswork 1.0 “Diderot” are available for tests. They are not ready for production use. The list below also has functions that are not complete. The [roadmap](https://getpresswork.github.io/presswork/book/design/roadmap.html) shows what is ready.

## Functions

- **Typst workbench.** Edit Typst sources with a live preview, diagnostics, completion, and jumps between the source and the pages. Detach the preview to a second screen.
- **Toolchains.** Install Typst versions and pin one version for each project. Import manuscripts with Pandoc. Validate PDF/A and PDF/UA files with veraPDF.
- **Team library.** Keep works, editions, and files with optical character recognition (OCR). Set the standard editions for quotations. Check each quotation against its edition.
- **Live collaboration.** Edit the same document with your team at the same time, with suggestion mode. Edit offline and sync later.
- **Production management.** Use tickets, tasks, schedules, roles, checklists, workflows, routines, budgets, and reports for books, periodicals, technical documentation, and academic publications.
- **Editorial tools.** Use spelling and house style checks, a termbase, back-of-book index tools, and a translation workspace.
- **Production.** Make PDF, electronic publication (EPUB), covers, ONline Information eXchange (ONIX) metadata, and print-ready files. Control assets and clearances.
- **Typesetting tools.** Use the style panel, table and math builders, a QA report for bad breaks, soft proofs, and copyfitting. Lift charts and tables from PDF files into Typst.
- **Team chat.** Use channels, direct messages, and comments on each object, with links between all parts.
- **AI assistance.** Turn on AI tools and an assistant that only proposes changes, through Claude or a local model, with a policy, an audit log, and quotas. AI assistance is off by default.
- **Logs.** Find problems quickly with structured logs, build reports, and support bundles.
- **Workspaces.** Each role gets a clear layout: Plan, Research, Write, Translate, Review, Typeset, and Publish.
- **No lock-in.** A Presswork project is a normal Typst project.

## Documentation

The website is <https://getpresswork.github.io/presswork/>. It has:

- The [user guide](https://getpresswork.github.io/presswork/guide/): how to install and use Presswork, and how to run a server.
- The [design book](https://getpresswork.github.io/presswork/book/): how Presswork operates, the decisions, the roadmap, and the contribution guide.

## Install

Download a package of the desktop application from the [releases](https://github.com/getpresswork/presswork/releases):

| Platform | Packages |
| --- | --- |
| Windows 10 and 11 | Windows Installer (MSI) file, compressed archive (ZIP) |
| macOS 13 or later | Disk image (DMG), archive |
| Linux | AppImage, Debian package (DEB), Red Hat package (RPM), archive |

Fedora, AlmaLinux, Ubuntu, and Linux Mint have a [repository](https://getpresswork.github.io/presswork/guide/install.html#linux) with Presswork, so new releases come with the updates of the system. On macOS and Linux, `brew install --cask getpresswork/tap/presswork` installs Presswork with Homebrew. On Windows, `scoop install https://getpresswork.github.io/presswork/scoop/presswork.json` installs it with Scoop.

Use the `x86_64` packages for Intel and Advanced Micro Devices (AMD) processors, and the `aarch64` packages for Arm processors, for example Apple silicon. The packages have no digital signatures yet. Windows shows a SmartScreen warning before the installation. macOS stops the first start. Select **Done**, and then **Open Anyway** in System Settings, in Privacy & Security.

For the server, use the container image `ghcr.io/getpresswork/presswork-server` or the server archive from the releases. Refer to [Run a server](https://getpresswork.github.io/presswork/guide/server.html).

The packages do not contain the command-line tool `presswork-cli`. To use it, build it from the source code. Refer to [Build from source](#build-from-source).

## Build from source

1. Install Rust with [rustup](https://rustup.rs).
2. Clone the repository.
3. Run the desktop application:

   ```sh
   cargo run --package presswork
   ```

4. To build and check projects without a window, install the command-line tool:

   ```sh
   cargo install --locked --path crates/presswork-cli
   ```

   Then run `presswork-cli build` or `presswork-cli check` in a project folder.

## Contribute

Read [CONTRIBUTING.md](CONTRIBUTING.md).

## License

Presswork is available under the [Apache License 2.0](LICENSE).
