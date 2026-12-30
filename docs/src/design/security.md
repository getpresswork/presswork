# Security

This chapter describes how Presswork protects documents, accounts, and computers.

## Typst sandbox

- A Typst document can read only the files in its project root and the installed packages.
- A Typst document cannot use the network. Only the toolchain manager downloads packages, from Typst Universe or from the team server.

## Programs of a project

The Python tests of a project are programs, and a project can come from a different person. The crate `presswork-sandbox` limits them (D462). Presswork starts itself again as the launcher, and the launcher starts Python with these limits:

- The program can read the project, its Python packages, the Typst packages, the Python installation, and the system folders with programs. It can write in one temporary folder and in the cache of pytest. It cannot start a program that it wrote.
- It has no network. It cannot use the display, the services of the desktop, or a program outside the sandbox.
- It gets a new environment, without the variables of the person.
- A process has a limit for its memory, except on macOS. On Linux and macOS, it also has limits for its processor time and the size of its files. If a test does not end in ten minutes, Presswork stops the tests.
- If the system cannot give these limits, the program does not start.

| System | Means |
| --- | --- |
| Linux | Landlock for the files, the network, and the signals, and seccomp for the calls to the kernel. Without Landlock, bubblewrap gives the program a view of the disk with only the permitted files. |
| macOS | `sandbox-exec` with rules that permit only the named actions |
| Windows | An app container without capabilities, in a job object |

These limits stay open:

- A program can find out if a file exists, and it can read the size and the time of a file. On Windows, it can do this only for permitted files.
- On Linux before 6.12, a program can send a signal to other programs of the person.
- On macOS, a program can stay after the tests, with the same limits.
- On Windows, the files of the project keep a permission for the container of the project.
- Some versions of Windows refuse the empty device `NUL` to a program in a container. pytest gets an empty file instead, but a program that a test starts does not.
- A fault in the operating system can open the sandbox. So Presswork also asks the person before the first run.

The installation of the Python packages is not in the sandbox, because it needs the network. So it must not start code of the project:

- uv gets `--no-build`, so it installs only packages that are ready to use.
- uv gets `--no-config` and `--no-install-workspace`, so it does not read a settings file, and it does not install the project itself.
- uv uses only the Python versions that it downloaded, not a program that the project names.
- The environment is outside the project.

The new measurements of the tests go into the temporary folder. Presswork copies a file into the project only if it is a JSON object next to its tests.

## Server

- The server keeps password hashes with Argon2id, and token hashes with SHA-256.
- A proof link is open to each person who has it (D296). Its token has 256 random bits and an expiry date. The page has a strict content security policy, sends no address to other sites, and shows all text from persons as plain text.
- The server limits the failed sign-ins for each email address and for each client address (D148). Refer to [Server](server.md).
- Each request handler checks the permission before it does the operation. The default is no access.
- Put the server behind a reverse proxy that uses Transport Layer Security (TLS). Do not let clients connect to the server with plain HTTP.
- optical character recognition (OCR) runs OCRmyPDF, Tesseract, and Ghostscript on the files that members upload (D152). These programs are not in Rust, and a hostile PDF file can attack them. Run the server in a container, or with a user that can write only to the `data` folder. The container image and the systemd unit of the server archive do this (D166). Each OCR run has a time limit of one hour.
- The audit log records all changes.

## Two-factor sign-in

- A user can add a second factor: time-based one-time password (TOTP) codes from an authenticator application, or security keys and passkeys through WebAuthn.
- The user gets recovery codes when they add the second factor.
- An administrator can make a second factor necessary for all members of an organization.

## Sessions and devices

- Each user sees their sessions and their devices, with the time and the place of the last use.
- A user can sign out any session or device.
- When a user removes a device, Presswork also removes the device key from all encrypted projects. Refer to the encrypted projects below.
- An organization can limit sign-in to given IP address ranges. Refer to [Operations](operations.md).

## Encryption at rest

- The server encrypts the blobs, the document updates, and the chat messages before it stores them.
- The operator controls the keys. The server reads the keys from a file or from a key management service.

## Encrypted projects

A project can be end-to-end encrypted. Then only its members can read its content. The server keeps only encrypted data.

- Each encrypted project has a project key. Presswork encrypts the Loro updates, the files, the chat messages, and the names in the project with XChaCha20-Poly1305.
- Each device of a member has a device key pair (X25519). Presswork encrypts the project key for each device of each member.
- To add a member or a device, the desktop of a current member encrypts the project key for the new device.
- If a member leaves, Presswork makes a new project key. New content uses the new key.
- The server sees only metadata, such as the members, the sizes, and the times of changes.

In an encrypted project, the server cannot do these things:

- Compile, render, or export documents.
- Run OCR or search.
- Run routines.
- Show the project in the web portal.
- Put content into summary emails.

The desktop does these jobs. A member can select one desktop to run the routines of the project when it is online.

Before the first release with encrypted projects, an external security audit examines the encryption design and its code.

## Packages from Git

A project can name the Git repository of a package (D489). A repository, and the project that names it, can come from a person with bad intentions. So these rules apply:

- Presswork connects to a repository only after the person permits its address. The address must start with `https://` or `ssh://`, or have the form `user@host:path`.
- Git gets `GIT_ALLOW_PROTOCOL`, so a server cannot send it to a folder or to a program of the computer.
- Git starts no hook and no file watcher, gets no submodule, and writes a link as a file with text.
- Git does not ask for a password in a window that the person does not see. The download stops instead.
- Presswork reads the files of the tag as a package, with the limits of a package, and keeps only these files. A package is Typst source, and Typst cannot start a program.
- Git has ten minutes for each step. There is no limit for the size of the download itself, so a repository that the person permits can fill the disk until then.

## Downloads

- The toolchain manager downloads only through secure HTTP (HTTPS).
- The toolchain manager compares the SHA-256 digest of each file with the published digest before it extracts the file.
- The toolchain manager does not unpack paths outside of the target folder.
- The two model files of the ocrs engine have fixed SHA-256 digests in the `presswork-ocr` crate. The engine does not load a model file with a different digest (D154).
- The release workflow downloads WiX and the AppImage tools at fixed versions. `package-tools.sh` compares each file with a fixed digest, and a different digest stops the build (D158).
- The server image uses Ubuntu 24.04 at a fixed digest. OCRmyPDF and Tesseract come from the Ubuntu archive, and apt checks the signatures of the archive. The Compose file uses PostgreSQL 17 at a fixed digest. Dependabot opens update requests for new digests of the two images (D165 and D168).

## Updates

- The release workflow signs the checksum file of each release with an Ed25519 key. The private key is a secret of the CI system.
- The updater of the desktop application contains the public key. It checks the digital signature and the checksum before it installs an update.
- The update check sends no data except the request for the release list.

## Credentials on the desktop

The desktop application keeps tokens in the credential store of the operating system:

- Windows Credential Manager on Windows.
- Keychain on macOS.
- Secret Service on Linux.

## Supply chain

- In CI, `cargo deny` examines the licenses, the security advisories, and the sources of all dependencies. It examines the dependency graph of the six release targets, because only these dependencies go into a release.
- A vulnerability in any dependency stops the build. An unmaintained crate stops the build only if a Presswork crate uses it directly. For the other unmaintained crates, the upstream projects must replace them.
- An exception for a vulnerability is permitted only if no fixed release exists. Each exception in `deny.toml` shows the cause and the condition that removes it.
- CI workflows pin each third-party action to a commit hash.
- Dependabot opens update requests each week.

### Current exceptions

| Advisory | Cause | Risk | Removal |
| --- | --- | --- | --- |
| RUSTSEC-2026-0194 and RUSTSEC-2026-0195 | Typst 0.15.1 uses `quick-xml` 0.38 through `hayagriva` and `citationberg`. These crates have no fixed release. | A hostile Citation Style Language (CSL) style file can make a compilation slow or use much memory. On the desktop, only the document with the file is affected. | Remove the exceptions when Typst uses `quick-xml` 0.41 or later. |

The project owner reviewed these exceptions on 2026-11-15. The other option was a fork of `quick-xml` 0.38 with the fix.

## Vulnerability reports

Refer to the `SECURITY.md` file in the repository root.
