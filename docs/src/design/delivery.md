# Delivery

This chapter describes how a commit becomes a release.

## Platforms

| Program | Platform | Architectures | Packages |
| --- | --- | --- | --- |
| Desktop | Windows 10 and 11 | x86_64, aarch64 | Windows Installer (MSI) file, compressed archive (ZIP) |
| Desktop | macOS 13 or later | aarch64, x86_64 | disk image (DMG) with an app bundle, archive |
| Desktop | Linux | x86_64, aarch64 | AppImage, Debian package (DEB), Red Hat package (RPM), archive |
| Typst with the patches of Presswork (`typst-pw`) | Linux | x86_64, aarch64 | Debian package (DEB), Red Hat package (RPM), archive |
| Typst with the patches of Presswork (`typst-pw`) | macOS | aarch64, x86_64 | archive |
| Server | Linux | x86_64, aarch64 | Container image, archive |

`cargo-linux.sh` builds all Linux programs in a container of AlmaLinux 8. So they need glibc 2.28 or later, and one package is sufficient for all distributions. A check in the build fails when a program needs a newer glibc (D442).

Each release contains the archives and the installers of the desktop application, and the archives of the server. The release workflow also publishes the container image of the server. Refer to [Deployment](server.md#deployment).

## Installers

The build workflow makes the installers with the standard tool of each platform (D157):

| Package | Tool | Contents |
| --- | --- | --- |
| MSI | WiX 6 | `presswork.exe`, `LICENSE.txt`, and `NOTICE.txt` in `Program Files\Presswork`, a Start menu shortcut, **Open with** for `.typ` files, and **Open with Presswork** for folders (D220). The installation is for all users (D159). |
| DMG | `hdiutil` | `Presswork.app`, a link to the Applications folder, and the layout of the window (D514). |
| DEB and RPM | `dpkg-deb` and `rpmbuild` | `/usr/bin/presswork`, the desktop file, the media types for `.typ` and `presswork.toml` files (D220), the icons in the `hicolor` theme, and the license files. |
| AppImage | `appimagetool` | The files of the DEB package in one file, which runs without an installation. |

The templates are in the `packaging` folder. The scripts are in `.github/scripts`:

- `package-tools.sh` downloads WiX or the AppImage tools and checks their digests (D158).
- `package-linux.sh`, `package-macos.sh`, and `package-windows.ps1` make the packages in the `dist` folder.
- `check-linux-packages.sh`, `check-macos-package.sh`, and `check-windows-package.ps1` install and remove the packages, and examine their files.

Three workflows make the packages: `build.yml` for Windows and Linux, `build-macos.yml` for macOS, and `server.yml` for the server. A maintainer can start each one by hand. It then makes its packages without a release.

## Fedora and AlmaLinux repository

`https://getpresswork.github.io/presswork/rpm` is a repository for `dnf` and `rpm-ostree` with the packages `presswork` and `typst-pw` (D425, D440, D442).

- `build-typst.sh` builds the command-line program of Typst with the patches in `third-party/typst`. `package-typst.sh` makes its archives, and its RPM and DEB packages. The version of a package is the version of Typst, and its release number is the version of Presswork.
- `rpm-repository.sh` signs the packages and the data about them. The data are on the website. The packages stay at the release on GitHub.
- The release workflow puts the data into the file `presswork-v<version>-rpm-repository.tar.gz` of the release. Then it starts the Pages workflow, where `site-repositories.sh` puts them on the website. `site-repositories.sh` takes the newest release, and before 1.0.0 the newest prerelease.
- `distribution-versions.sh` asks each distribution which versions its project maintains. In each build, also in the nightly build, `check-rpm-repository.sh` installs the packages in a container of each version of Fedora and AlmaLinux, and with `rpm-ostree` in the newest Fedora Silverblue. As a result, a new version gets the check without a change in Presswork.
- The packages have files only in `/usr`, and no scripts. They need no package that Silverblue does not have. The check fails if this changes.

## Ubuntu and Linux Mint repository

`https://getpresswork.github.io/presswork/apt` is a repository for `apt` with the packages `presswork` and `typst-pw` (D441, D442). Linux Mint is only for x86_64. Ubuntu is also for aarch64.

- `apt-repository.sh` makes the data about the packages and signs them. The data have the checksum of each package. The release workflow puts them into the file `presswork-v<version>-apt-repository.tar.gz` of the release, and `site-repositories.sh` puts them on the website.
- `apt` cannot take a package from a different website than the data. So the repository is a list of mirrors with two addresses: the website for the data, and the releases on GitHub for the packages. The list stays the same for all releases, because the path of each package contains the tag of its release.
- In each build, also in the nightly build, `check-apt-repository.sh` installs the packages in a container of each maintained version of Ubuntu and of the newest version of each Linux Mint series. The site of this check has TLS, and it sends the packages from a different address, as GitHub does.

After each release, the Pages workflow also does the two checks with the repositories on the website.

The two checks also start Presswork in each container, with `check-start.sh`. The container has only the packages that Presswork asks for. So the check fails if the package does not name a library that Presswork loads at the start.

## Homebrew tap

The repository [`getpresswork/homebrew-tap`](https://github.com/getpresswork/homebrew-tap) has a cask for Presswork and a formula for `typst-pw` (D446). They install the files of the release: the DMG file on macOS, the AppImage on Linux, and the archives of `typst-pw`.

- The workflow **Update** of the tap looks for a new release each three hours. The script `update.sh` writes the cask and the formula from templates, with the digests in the `SHA256SUMS` file of the release. Before 1.0.0, it takes the newest prerelease. It ignores a release that does not have its packages for macOS yet.
- The workflow **Test** then installs, starts, and removes `typst-pw`, and installs and removes Presswork. It does this on macOS and Linux, for the two architectures.
- The release workflow does not write to the tap, so Presswork needs no key for a different repository.

## Scoop manifest

`https://getpresswork.github.io/presswork/scoop/presswork.json` is a manifest for Scoop on Windows (D506). It has the addresses and the digests of the two ZIP files of the release.

- `scoop-manifest.py` writes the manifest from the `SHA256SUMS` file of a release. `site-repositories.sh` starts it, so the manifest has the same release as the repositories for Linux.
- `scoop-install.ps1` and `scoop-uninstall.ps1` in `packaging/windows` add and remove the same entries in the registry as the MSI file. They are a part of the manifest.
- In each build, also in the nightly build, `check-scoop.ps1` installs an older version, updates it, starts Presswork, and removes it. It does this on `x86_64` and on Arm. After each release, the Pages workflow does the check with the manifest on the website.

## Key of the repositories

The two repositories have one key, which signs only them. To make it, run `packaging/linux/make-rpm-key.sh` one time on your computer. It needs `gpg` and `gh`. The private key stays in a file on your computer, and it goes to the secret `RPM_SIGNING_KEY` of the repository on GitHub. Without the secret, a release has no repositories.

The application icon comes from `crates/presswork/icons/presswork.svg` (D160). After a change to the SVG file, write the PNG, Windows icon (ICO), and Apple icon image (ICNS) files again with the ignored test `render_icons`:

```sh
cargo test --workspace --lib -- --ignored render_icons
```

## Server packages

On the two Linux runners, the build workflow also builds the server (D162 and D163):

- `package-server.sh` makes the server archive. `check-server-archive.sh` examines its files and the version, and examines the systemd unit with `systemd-analyze verify`.
- On the x86_64 runner, `check-server-service.sh` installs the server archive with systemd, as the [server chapter](server.md#server-archive) describes. It uses the PostgreSQL of the runner. It examines the ready check, the user of the service, the data folder, the `create-organization` command, optical character recognition (OCR), and the stop.
- `server-image.sh` builds the container image from `packaging/server/Dockerfile`. `check-server-image.sh` starts the image and PostgreSQL with the Compose file. It examines the version, the user, the OCR tools, the ready check, the `create-organization` command, and the stop with `SIGTERM`.
- For OCR, `check-server-library.sh` accepts the invite, uploads a scanned page, and finds its text with the library search. Ghostscript makes the scanned page from `crates/presswork-ocr/fixtures/typst.pdf`.
- In the release workflow and the nightly workflow, `push-server-image.sh` pushes the checked image of each architecture to GitHub Container Registry (GHCR). Then `publish-server-image.sh` joins the two images under the tags of the release. `server-image-tags.sh` gives these tags.

## Continuous integration

Each push to `main` and each pull request runs these jobs:

| Job | Platforms | Command |
| --- | --- | --- |
| Format | Linux | `cargo fmt --all --check` |
| Lint and test | Windows, Linux, macOS | `cargo clippy` with all warnings as errors, then `cargo test --workspace` |
| Database tests | Linux | `cargo test --package presswork-server` with PostgreSQL |
| OCR tests | Linux | `cargo test --package presswork-ocr` with OCRmyPDF and the ocrs models |
| Dependencies | Linux | `cargo deny check` |
| Scripts | Linux | The tests of the scripts in `.github/scripts` |
| Documentation | Linux | `.github/scripts/build-site-test.sh`: builds the website and checks its pages and links |

### Smoke test against a real server

`crates/presswork-client/tests/smoke.rs` drives a running server like a team. It makes an invite, a second person, a project, and a document. It sends a live edit to the other person, a chat message, and a ticket with a mention in the inbox. It also makes a revision, reads the organization overview, the audit log, and the server pages, and removes a member. It does not run in CI. Before a release, start a server with a new database, make an organization and accept its invite, give the server role, then run:

```sh
PRESSWORK_SMOKE_SERVER=http://127.0.0.1:8080 PRESSWORK_SMOKE_EMAIL=ann@example.com PRESSWORK_SMOKE_PASSWORD=<password> \
  cargo test --package presswork-client --test smoke -- --ignored
```
## Release train

The release train makes a release every two weeks. A commit does not bump the version.

1. On the Monday of each even week, the release train workflow starts.
2. It looks for `feat`, `fix`, and `perf` commits since the last release. If there are none, it stops.
3. The workflow calculates the next version. Refer to [Versions](#versions).
4. The workflow sets the version in the root `Cargo.toml`, updates `Cargo.lock`, and writes `CHANGELOG.md`.
5. It commits these files to `main` with the message `chore(release): <version>`. Then it makes a tag through the GitHub API, for example `v0.2.0`.
6. It starts the release workflow for the tag.
7. The release workflow builds the server and all packages at the same time. It publishes them in a fixed order (D497):
   1. The server. The Fly server gets the new version before the release is public.
   2. Windows and Linux. The workflow makes a GitHub release with these packages, a SHA-256 checksum file, and the release notes. It also starts the update of the repositories for Linux.
   3. macOS. `add-to-release.sh` puts these packages and their checksums into the release.

A maintainer can start the release train by hand, for example for an urgent correction. A dry run calculates the next version but changes nothing. A maintainer also starts the first beta release, the first release candidate, and the release itself by hand. Refer to [Prereleases](#prereleases).

## Nightly builds

Each night, the nightly workflow looks for new commits on `main`. If there are new commits, it builds the packages for all platforms. It puts them into the `nightly` prerelease on GitHub, in place of the previous nightly packages. It also publishes the server image with the tag `nightly`. The order is the same as in a release: the server first, then Windows and Linux, and macOS last (D497). Testers use the nightly builds. The updater does not install them unless the user selects the nightly builds.

## Versions

Presswork uses Semantic Versioning. All crates have the same version.

### Prereleases

Before a major release, the release train makes prereleases (D405). For example, `1.0.0-alpha.2` comes after `1.0.0-alpha.1`. The [Roadmap](roadmap.md) gives the content of the release.

| Prerelease | Condition |
| --- | --- |
| alpha | New functions come, and functions can change. |
| beta | All functions of the release are there. Only corrections come. |
| rc | A release candidate. It becomes the release if testers find no serious fault. |

- Each release of the release train bumps only the number of the prerelease.
- A maintainer gives the version for the next kind, for example `1.0.0-beta.1`.
- The notes of the release contain the changes of all its prereleases.
- GitHub marks each prerelease. The server image of a prerelease does not get the tag `latest`.
- The update check of a release does not offer a prerelease. The update check of a prerelease does.
- DEB and RPM packages have the version `1.0.0~alpha.1`, because these systems put it before `1.0.0`. An MSI file has only the numbers, `1.0.0`.

### Names

Each major release has the name of a great thinker (D404). The file `crates/presswork/release-names.txt` has one line for each major version. The GitHub release and the Settings dialog show the name. The release train stops if a major version has no name.

### After 1.0

After 1.0, git-cliff calculates the version from the commit types:

| Commits since the last release | Version change |
| --- | --- |
| A change that is not compatible | Major |
| `feat` | Minor |
| `fix` or `perf` | Patch |

The `.github/scripts/next-version.sh` script applies these rules. CI runs its tests.

## Updates

The desktop application has an updater that checks digital signatures:

1. At start, the updater asks GitHub for the release list. It sends no other data. A release without a package for the platform does not count, because the packages for macOS come later than the others.
2. If a newer release exists, the application shows the release notes.
3. The updater downloads the package for the platform. It checks the Ed25519 digital signature and the SHA-256 checksum.
4. The update installs when the application starts the next time.

Users can turn off the update check. Installations from package managers do not use the updater. Refer to [Security](security.md) for the key of the digital signatures.

## Digital signatures of packages

The release workflow signs the packages for Windows and macOS when the repository has the secrets for the signatures. Without the secrets, the build makes the same packages without signatures, and the checks do not look for signatures. The nightly build does not get the secrets, so its packages have no signatures.

The current releases have no digital signatures, because the project does not have the accounts yet. Windows SmartScreen shows a warning before the installation. The macOS app has only an ad hoc signature. So macOS opens it only after the user approves it in System Settings, in Privacy & Security.

### Windows

Azure Artifact Signing (before, Trusted Signing) signs `presswork.exe` before the build puts it in the ZIP and MSI files. Then it signs the MSI file. The `Azure/artifact-signing-action` action does the two steps with a time stamp from Microsoft. `check-windows-package.ps1 -Signed` makes sure that the MSI file and the installed program have a valid signature with a time stamp.

The action does not support Windows Arm runners. So the build on the Arm runner makes packages without signatures. Then the `sign-windows-arm` job runs on an x64 runner. It takes `presswork.exe` from the ZIP file and signs it. It makes the ZIP and MSI files again, signs the MSI file, and replaces the artifact. The `check-windows-arm` job installs the signed MSI file on an Arm runner and does the checks.

To set up the signatures:

1. Make an Artifact Signing account in Azure, and do the identity validation for a public certificate profile.
2. Make an app registration in Microsoft Entra ID with a client secret. Give it the role *Artifact Signing Certificate Profile Signer* on the certificate profile.
3. In the repository settings, add these secrets: `AZURE_TENANT_ID`, `AZURE_CLIENT_ID`, and `AZURE_CLIENT_SECRET`.
4. Add these variables: `AZURE_SIGNING_ENDPOINT` (for example `https://eus.codesigning.azure.net/`), `AZURE_SIGNING_ACCOUNT`, and `AZURE_CERTIFICATE_PROFILE`.

The signing starts when `AZURE_CLIENT_SECRET` and `AZURE_SIGNING_ENDPOINT` both have a value.

### macOS

`macos-keychain.sh` puts the Developer ID Application certificate into a temporary keychain. `package-macos.sh` signs the app with this identity, the hardened runtime, and a time stamp. Then it signs the DMG file.

`notarize-macos.sh` sends the DMG file to the Apple notary service with an App Store Connect API key. It waits for the result and staples the ticket to the DMG file. If Apple does not accept the file, the script shows the log of the notary service. `check-macos-package.sh` makes sure that the app has a Developer ID signature with the hardened runtime and a time stamp. It also makes sure that the DMG file has the ticket and that Gatekeeper accepts it.

To set up the signatures:

1. Join the Apple Developer Program.
2. Make a Developer ID Application certificate. Export it with its private key as a `.p12` file with a password.
3. In App Store Connect, make a team API key with the Developer role. Download the `.p8` file.
4. In the repository settings, add these secrets:
   - `MACOS_CERTIFICATE`: the `.p12` file as base64 text, from `base64 -i certificate.p12`.
   - `MACOS_CERTIFICATE_PASSWORD`: the password of the `.p12` file.
   - `APPLE_API_KEY`: the text of the `.p8` file.
   - `APPLE_API_KEY_ID` and `APPLE_API_ISSUER`: the key ID and the issuer ID from App Store Connect.

The signing starts when `MACOS_CERTIFICATE` has a value. The notarization starts when `APPLE_API_KEY` also has a value. The `.tar.gz` archive for macOS keeps the signature of the linker only.

These steps did not run before the project had the accounts. After the first release with signatures, make sure that each package has a valid signature. Then change the notes about signatures in the README, the home page, and the user guide.

## Documentation site

The website at <https://getpresswork.github.io/presswork/> has three parts:

| Path | Source | Content |
| --- | --- | --- |
| `/` | `site` | The home page: HTML and Cascading Style Sheets (CSS) without scripts, and screenshots from the `render_screens` scenes in `site/images`. |
| `/guide/` | `guide` | The user guide, an mdBook book. |
| `/book/` | `docs` | This design book. |

- `.github/scripts/build-site.sh` builds the two books and puts the three parts into one folder. The pages of the design book were at the root before. For each of them, the script writes a page at the old path that sends the reader to the new path.
- The two books use the colors and the fonts of the application from `site/presswork.css`. mdBook copies a style file only from the folder of the book, so `docs/presswork.css` and `guide/presswork.css` are copies. The script stops if a copy is different.
- After each push to `main` that changes the website, the Pages workflow runs the script and publishes the result to GitHub Pages.
- The user guide describes only the functions of the current release, in ASD-STE100. When a change adds a function for users, also change the guide.

To update all screenshots, run these two commands. The second command needs ImageMagick:

```sh
ICED_TEST_BACKEND=tiny-skia cargo test --package presswork --lib render_screens -- --ignored
bash .github/scripts/site-images.sh target/screens
```

The list in `site-images.sh` contains the scene of each picture. The script stops if a picture is not in the list, so no picture stays old. Do this before each release, and compare the pictures with the text of the guide.
