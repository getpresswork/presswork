# Install Presswork

The [Download](../#download) part of the home page shows the newest version. It has a button for your system and a link to each package. You can also download the packages from the [releases on GitHub](https://github.com/getpresswork/presswork/releases). Each release has packages for two processor types:

- `x86_64` for Intel and Advanced Micro Devices (AMD) processors.
- `aarch64` for Arm processors, for example Apple silicon or a Windows computer with a Snapdragon processor.

Presswork 1.0 has the name “Diderot”. Its prereleases have versions such as `1.0.0-alpha.1`. They can have faults, so keep a copy of your work. **Settings** shows the version that you use.

> **Note:** The packages have no digital signatures yet. Your operating system warns you before the first start. The steps below tell what to do.

## Windows

Presswork needs Windows 10 or Windows 11.

1. Download the file that ends with `pc-windows-msvc.msi`.
2. Open the file. If Windows SmartScreen shows a warning, select **More info**, then **Run anyway**.
3. Follow the steps of the installer. The installer puts Presswork in `Program Files\Presswork` for all users. It also adds Presswork to the Start menu.

The installer adds Presswork to the **Open with** list of `.typ` files. It does not change the default program of `.typ` files. It also adds **Open with Presswork** to the context menu of folders.

To use Presswork without an installation, download the `.zip` file, extract it, and start `presswork.exe`.

To remove Presswork, go to **Settings** > **Apps** > **Installed apps**, and remove Presswork.

## macOS

Presswork needs macOS 13 or later.

1. Download the file that ends with `apple-darwin.dmg`. For Apple silicon, use the `aarch64` file.
2. Open the file, and drag **Presswork** into the **Applications** folder.
3. Start Presswork. macOS stops the first start, because the app has no notarization yet.
4. Open **System Settings** > **Privacy & Security**. Find the message about Presswork, and select **Open Anyway**.

## Linux

The Linux packages need glibc 2.35 or later, for example Ubuntu 22.04, Debian 12, or Fedora 36.

| Package | Use |
| --- | --- |
| AppImage | Runs without an installation. Make the file executable with `chmod +x`, then start it. |
| Debian package (DEB) | For Debian and Ubuntu: `sudo apt install ./presswork-v<version>-x86_64-unknown-linux-gnu.deb` |
| Red Hat package (RPM) | For Fedora and openSUSE: `sudo dnf install ./presswork-v<version>-x86_64-unknown-linux-gnu.rpm` |
| Archive | Extract the `.tar.gz` file and start `presswork`. |

The DEB and RPM packages put `presswork` in `/usr/bin`, add Presswork to the application menu, and tell the desktop that Presswork can open `.typ` files and `presswork.toml` files.

## Check a download

Each release has the file `SHA256SUMS` with the SHA-256 digest of each package. To check a package on Linux or macOS, put it in the same folder as `SHA256SUMS`, and run:

```sh
sha256sum --check --ignore-missing SHA256SUMS
```

On Windows, run `Get-FileHash <file>` in PowerShell, and compare the result with the line of the file in `SHA256SUMS`.

## The command-line tool

The packages do not contain the command-line tool `presswork-cli`. To use it, install [Rust](https://rustup.rs), clone the repository, and run this command in the repository folder:

```sh
cargo install --locked --path crates/presswork-cli
```

Refer to [Export and preflight](export.md#the-command-line-tool).

## Updates

At each start, Presswork asks GitHub for the newest release. If a newer release is available, a note shows its version. Select **Open the release page** to open the release in your browser.

Presswork does not update itself yet. To install a new release, download and install its package. Your projects, settings, and dictionaries stay.

To stop the check, set the environment variable `PRESSWORK_UPDATE_CHECK=off`.
