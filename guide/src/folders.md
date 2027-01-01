# Folders and network access

## Data folders

Presswork keeps its data in these folders:

| System | Folder |
| --- | --- |
| Windows | `%APPDATA%\getpresswork\Presswork\data` and `%LOCALAPPDATA%\getpresswork\Presswork\data` |
| macOS | `~/Library/Application Support/io.github.getpresswork.Presswork` |
| Linux | `~/.local/share/presswork` |

| Data | File or folder |
| --- | --- |
| Your personal dictionary | `personal-words.txt` |
| The scratchpad | `scratchpad.typ` |
| The recent projects | `recent-projects.json` |
| The open windows, for the start after a crash | `open-windows.json` |
| The size and the position of the window of each project | `window-places.json` |
| The color scheme | `appearance.json` |
| The tickets, tasks, and messages that wait for the server | `offline-queue.json` |
| The text changes that wait for the server | `unsent-texts` |
| The installed Typst versions | `toolchains` |
| The downloaded dictionaries | `dictionaries` |
| veraPDF, EPUBCheck, and their Java runtime | `checkers` |
| The files for the text recognition | `text-recognition` |
| uv, which installs Python for the tests | `uv` |
| The Python package of Presswork for the tests, and the Python packages of each project | `python` |
| The projects whose tests you trust | `trusted-projects.json` |
| The folders with your own packages | `package-folders.json` |
| The log files | `logs` |

If one of these files has an error, Presswork keeps it with the end `.bad`, for example `recent-projects.json.bad`, and starts with an empty file. The Logs panel then shows the path.

Your server session is not in these folders. Presswork keeps it in the credential store of the system, with the name `io.github.getpresswork.Presswork`. Refer to [Connect to a server](connect.md#sign-in).

On Windows, the personal dictionary and the scratchpad are in the `%APPDATA%` folder. The other data is in the `%LOCALAPPDATA%` folder.

uv keeps the Python versions and the Python packages in its own folders. On Linux, these are `~/.local/share/uv` and `~/.cache/uv`. The [guide of uv](https://docs.astral.sh/uv/reference/storage/) shows them for each system.

Typst packages go into the standard Typst package folders. So the Typst command-line tool uses the same packages.

## Network access

The desktop application connects to the network only for these actions:

| Server | When |
| --- | --- |
| `api.github.com` | Presswork starts and looks for a new release. Refer to [Updates](install.md#updates). |
| `api.github.com` and `github.com` | You open the Toolchains panel, or install a Typst version. |
| `raw.githubusercontent.com` | You download a dictionary. |
| `github.com` and `software.verapdf.org` | You click **Download and check** below an export for the first time. |
| `packages.typst.org` | A document imports a package that is not on your computer, or you use the Packages tab. |
| `ocrs-models.s3-accelerate.amazonaws.com` | You click **Read the text** for a scan for the first time. |
| `files.pythonhosted.org`, `pypi.org`, and `github.com` | You set up or run [Python tests](tests.md), and uv, Python, or a Python package is not on your computer. |
| Your Presswork server | You sign in to a server. |

The requests contain no personal data. They identify the application as "Presswork" with its version. The Typst documentation is built in and does not use the network.
