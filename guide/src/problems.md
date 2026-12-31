# Problems and logs

## The log panel

The status bar shows the number of errors in the log of Presswork. These are problems of the program, not of your document. Click the number to open the log panel at the bottom of the window. It then shows only the errors. The **Logs** icon at the left edge of the window opens the panel with all entries.

The panel shows the last 1,000 entries live, with the time, the level, the area, and the message. Equal entries side by side are one row. The row shows the time of the last entry and the number of entries, for example **× 63**.

- **All** shows all entries, **Warnings** shows only warnings, and **Errors** shows only errors.
- **Find in the logs** shows only the entries that contain your words.
- The **Copy these entries** icon at the top of the panel copies the rows that the panel shows. The oldest row is first. Paste the text into an issue or an email. To copy only one row, right-click it.
- **Python tests** shows what the tests of the project printed. This tab is there after the first run. Refer to [Python tests](tests.md#run-the-tests).

Presswork also writes its logs to files in the `logs` folder of its data folder. It starts a new file each day and keeps the files of the last 14 days. Refer to [Folders and network access](folders.md). The logs never contain your document text, passwords, or tokens.

To get more details, start Presswork with the environment variable `PRESSWORK_LOG`, for example `PRESSWORK_LOG=debug`. **All** then also shows these details.

## Frequent problems

| Problem | What to do |
| --- | --- |
| Windows shows a SmartScreen warning. | The packages have no digital signatures yet. Select **More info**, then **Run anyway**. |
| macOS does not open Presswork. | Select **Done** in the message. Then open **System Settings** > **Privacy & Security**, and select **Open Anyway** at the end of the page. Refer to [macOS](install.md#macos). |
| The AppImage does not start on Linux. | Make it executable with `chmod +x`. The Linux packages need glibc 2.28 or later. |
| The folder does not open as a project. | If the folder has Typst files, select **Make it a project** in the note. Presswork adds `presswork.toml` and picks the main file. Without Typst files, use **New project…**. |
| The computer or Presswork stopped before you saved. | Start Presswork again. It opens the same windows and files, brings back the text, and shows a note. Save the files to keep it, or select **Use the saved files**. |
| A notice says that other programs keep your computer busy. | Presswork and the tools work, but they are slower. Wait for the other programs, or close them. The X closes the notice for an hour, and **Do not show this again** stops it for good. |
| The status bar shows **Typst needs a long time for the text**. | The compilation is much slower than usual for the project. Examine your last changes for a loop that does not end, and correct the text. Presswork then starts a new compilation. |
| Presswork stopped because of an error. | At the next start, a note offers **Make a support bundle**. The bundle contains the crash report. Add it to an issue. |
| The status bar shows a warning on the Typst version. | The project pins a version that is not installed. Select **Install** in the preview, or install it in the Toolchains panel. |
| Completion, the outline, or the exports are not available. | The project uses a Typst version that is not built in. Refer to [Typst versions](typst-versions.md). |
| No words have a spelling mark. | Download the dictionary for the language of the text, and set `lang` in the document. |
| A package does not download. | Make sure that the computer can connect to `packages.typst.org`. |
| The server document shows **Offline**. | Presswork tries again every 3 seconds. Your changes stay, and go to the server when the connection is live again. |
| The status bar shows **Not compatible**. | One side has a version of Presswork that is too old. The note shows which side. Ask the administrator to update the server, or install the new version of Presswork. Your changes stay on your computer, and go to the server after the update. |
| **To send** shows in red in the status bar. | The server refused a change that waited offline. Click **To send** to see the reason, then send it again or discard it. |
| You forgot your password. | Ask your administrator for a reset token, then select **Use a reset token** in the server dialog. |
| You must sign in again after each start. | Presswork cannot use the credential store of the system. On Linux, install and start a Secret Service, for example KWallet or the keyring of your desktop. The log shows the cause. |
| The server dialog shows **The session ended. Sign in again.** | The session was not used for 30 days, your password changed, or an administrator ended it. Sign in again. |

## Support bundle

Select **Make a support bundle…** in the Presswork menu. The dialog shows a summary with the version of Presswork, the system, the Typst versions, and the server state. It also lists the last 3 log files.

Presswork replaces the path of your home folder with `~`, the paths of your projects with `[project]`, and email addresses with `[email]`. Look at the content, then select **Save…** and select a place for the compressed archive (ZIP). Presswork sends nothing.

## Report a problem

Open an issue on [GitHub](https://github.com/getpresswork/presswork/issues). List the steps that show the problem, and add the support bundle. Do not add document text that is private.
