# Install Presswork

The [Download](../#download) part of the home page shows the newest version. It has a button for your system and a link to each package. You can also download the packages from the [releases on GitHub](https://github.com/getpresswork/presswork/releases). Each release has packages for two processor types:

- `x86_64` for Intel and Advanced Micro Devices (AMD) processors.
- `aarch64` for Arm processors, for example Apple silicon or a Windows computer with a Snapdragon processor.

Presswork 1.0 has the name “Diderot”. Its prereleases have versions such as `1.0.0-alpha.1`. They can have faults, so keep a copy of your work. **Settings** shows the version that you use.

> **Note:** The packages have no digital signatures yet. Your operating system warns you before the first start. The steps below show what to do.

## Windows

Presswork needs Windows 10 or Windows 11.

1. Download the file that ends with `pc-windows-msvc.msi`.
2. Open the file. If Windows SmartScreen shows a warning, select **More info**, then **Run anyway**.
3. Follow the steps of the installer. The installer puts Presswork in `Program Files\Presswork` for all users. It also adds Presswork to the Start menu.

The installer adds Presswork to the **Open with** list of `.typ` files. It does not change the default program of `.typ` files. It also adds **Open with Presswork** to the context menu of folders.

To use Presswork without an installation, download the `.zip` file, extract it, and start `presswork.exe`.

To remove Presswork, go to **Settings** > **Apps** > **Installed apps**, and remove Presswork.

> **Note:** Presswork up to 1.0.0-alpha.5 needs the libraries of Visual C++. A new Windows does not have them. If Windows cannot find `VCRUNTIME140.dll`, install the [Visual C++ Redistributable](https://learn.microsoft.com/en-us/cpp/windows/latest-supported-vc-redist) of Microsoft, and start Presswork again.

### Scoop

[Scoop](https://scoop.sh) installs programs from the command line and keeps them up to date. It installs Presswork only for you, so it does not need the password of an administrator:

```powershell
scoop install https://getpresswork.github.io/presswork/scoop/presswork.json
```

Scoop adds Presswork to the Start menu. It also adds the same entries as the installer to the **Open with** list and to the context menu of folders.

To install a new release, close Presswork, and run `scoop update presswork`. To remove Presswork, run `scoop uninstall presswork`. Before 1.0, Scoop also installs the prereleases.

## macOS

Presswork needs macOS 13 or later.

1. Download the file that ends with `apple-darwin.dmg`. For Apple silicon, use the `aarch64` file.
2. Open the file, and drag **Presswork** into the **Applications** folder.
3. Start Presswork. macOS stops the first start, because the app has no notarization yet. Select **Done**. Do not select **Move to Trash**, because that removes the app.

   ![The message of macOS with the buttons Move to Trash and Done](../images/macos-first-start.png)

4. Open **System Settings** > **Privacy & Security**, and go to the end of the page. Next to the message about Presswork, select **Open Anyway**. macOS shows this button for about one hour after step 3.

   ![The message about Presswork in Privacy & Security, with the button Open Anyway](../images/macos-open-anyway.png)

5. Confirm the question of macOS, and type your password. The next starts come without a question.

You can open a `.typ` file from the Finder. To open a project, right-click its folder, and select **Open With** > **Presswork**.

## Linux

The Linux packages need glibc 2.28 or later, for example Ubuntu 20.04, Debian 11, or AlmaLinux 8. Fedora, AlmaLinux, Ubuntu, and Linux Mint have a repository, so each new release comes with the updates of the system. [Homebrew](#homebrew) also works on Linux.

| Package | Use |
| --- | --- |
| AppImage | Runs without an installation. Make the file executable with `chmod +x`, then start it. |
| Debian package (DEB) | For Debian: `sudo apt install ./presswork-v<version>-x86_64-unknown-linux-gnu.deb` |
| Red Hat package (RPM) | For openSUSE: `sudo zypper install ./presswork-v<version>-x86_64-unknown-linux-gnu.rpm` |
| Archive | Extract the `.tar.gz` file and start `presswork`. |

The DEB and RPM packages put `presswork` in `/usr/bin`, add Presswork to the application menu, and register Presswork as a program that can open `.typ` files and `presswork.toml` files.

### Fedora and AlmaLinux repository

The repository has Presswork for all versions of Fedora and AlmaLinux that their projects maintain. These are Fedora 44 and 45, and AlmaLinux 8, 9, and 10. It starts with Presswork 1.0.0-alpha.2. Add it one time:

```sh
sudo curl -fsSL -o /etc/yum.repos.d/presswork.repo https://getpresswork.github.io/presswork/rpm/presswork.repo
```

Then install Presswork:

| System | Command |
| --- | --- |
| AlmaLinux, Fedora Workstation, KDE, and the other editions with `dnf` | `sudo dnf install presswork` |
| Fedora Silverblue, Kinoite, and the other atomic desktops | `rpm-ostree install presswork`, then start the computer again |

At the first installation, `dnf` shows the key of the repository and asks you to accept it. The correct key has the fingerprint `E5F0 8AB9 64D4 5390 3E7B EF36 419B 8FA3 993C 0B2F`. After that, each new release comes with the updates of the system.

### Ubuntu and Linux Mint repository

The repository has Presswork for all versions of Ubuntu and Linux Mint that their projects maintain. These are Ubuntu 22.04, 24.04, 26.04, and 26.10, Linux Mint 21, 22, and 27, and Linux Mint Debian Edition (LMDE) 7. It starts with Presswork 1.0.0-alpha.2. Add the key and the repository one time:

```sh
sudo wget -O /etc/apt/keyrings/presswork.asc https://getpresswork.github.io/presswork/apt/presswork.asc
sudo wget -O /etc/apt/sources.list.d/presswork.list https://getpresswork.github.io/presswork/apt/presswork.list
```

Then install Presswork:

```sh
sudo apt update
sudo apt install presswork
```

After that, the Software Updater of Ubuntu and the Update Manager of Linux Mint show each new release. To remove the repository, delete the two files.

Before 1.0, the two repositories have the prereleases. After 1.0, they have only the releases.

## Homebrew

On macOS and Linux, [Homebrew](https://brew.sh) can install Presswork and keep it up to date:

```sh
brew install --cask getpresswork/tap/presswork
```

On macOS, approve Presswork at its first start, as steps 3 to 5 of [macOS](#macos) describe. On Linux, Homebrew installs the AppImage and adds Presswork to the application menu.

To install a new release, run `brew upgrade`. Before 1.0, Homebrew also installs the prereleases.

## Typst with the corrections

The repositories and Homebrew also have `typst-pw`, the command-line program of Typst with the [corrections](typst-versions.md) of Presswork. It does not need Presswork:

| System | Command |
| --- | --- |
| Fedora with `dnf`, and AlmaLinux | `sudo dnf install typst-pw` |
| Fedora Silverblue and the other atomic desktops | `rpm-ostree install typst-pw` |
| Ubuntu and Linux Mint | `sudo apt install typst-pw` |
| macOS and Linux, with Homebrew | `brew install getpresswork/tap/typst-pw` |

Then compile a document with `typst-pw compile book.typ`.

The command has its own name, so the official Typst can stay on the computer. `typst-pw` makes the same pages as Presswork. To get the pages of the official Typst, add `--corrections off`.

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

Presswork does not update itself yet. To install a new release, download and install its package. With a repository, it comes with the updates of the system: `sudo dnf upgrade` on Fedora and AlmaLinux, `rpm-ostree upgrade` on an atomic desktop, the Software Updater on Ubuntu, the Update Manager on Linux Mint, and `brew upgrade` with Homebrew. With Scoop on Windows, run `scoop update presswork`. Your projects, settings, and dictionaries stay.

To stop the check, set the environment variable `PRESSWORK_UPDATE_CHECK=off`.
