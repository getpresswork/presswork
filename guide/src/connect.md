# Connect to a server

A Presswork server keeps the shared projects of an organization. Your administrator runs the server, or you run it yourself. Refer to [Run a server](server.md).

## Get an account

Each account comes from an invite. Your administrator makes an invite for your email address in **Administration…** or with a server command. If the server can send email, you get the token by email. If not, the administrator sends you an invite message with an invite link, the server address, the token, and the steps. The token starts with `pwi_` and is valid for 7 days and one use.

The invite link starts with `presswork://join`. Open the link, for example with a click in your chat app. Presswork starts, or comes to the front if it is open. The server dialog then shows **Join with an invite** with the server address and the token filled in. Type your name and a password with 12 or more characters, and select **Join**.

The link alone does not sign you in or make an account. If you are signed in to a server, the dialog asks you to sign out first. After you sign out, the form with the link data shows.

The Windows installer, the macOS app, the Debian package (DEB), and the Red Hat package (RPM) register the link. With the AppImage, the link does not open Presswork. Then use the steps below.

1. Select **Connect to a server…** in the Presswork menu or on the Home tab.
2. Select **Use an invite**.
3. Type the server address, the invite token, your name, and a password with 12 or more characters. Select **Join**.

You can paste the full invite message or only the invite link into the field of the token. Presswork then fills in the server address and the token.

You are then signed in, and the Home tab shows the projects of the organization. If you have an account on the server already, type the password of that account. If you use two-factor sign-in, Presswork then asks for a code. The invite adds the organization to your account, and your name stays. If you are an administrator of the organization already, you stay one.

## Forgotten password

You need a reset token. The token starts with `pwr_` and is valid for 24 hours and one use.

If the server can send email:

1. In the server dialog, select **Forgotten password**.
2. Type the server address and your email address. Select **Send a reset token**.
3. The server sends the token to your email address. The dialog then shows the form for the new password.

If the server cannot send email, the dialog says so. Then ask your administrator for a reset token. The administrator makes it in **Administration…** or with a server command.

To set the new password:

1. In the server dialog, select **Use a reset token**.
2. Type the server address, the reset token, and a new password with 12 or more characters. Select **Set password**.
3. Sign in with your email address and the new password.

A new password ends all your sessions on other devices.

## Sign in

1. Select **Connect to a server…** in the Presswork menu or on the Home tab.
2. Type the server address, your email address, and your password. Select **Sign in**.
3. The dialog closes. The Home tab shows the projects of your organizations above the projects on this computer.

Presswork keeps your session in the credential store of the system. On Windows, this is Windows Credential Manager. On macOS, it is the Keychain. On Linux, it is the Secret Service, for example KWallet or the keyring of your desktop.

At the next start, Presswork connects again without a sign-in. A session ends 30 days after its last use. Then the server dialog asks you to sign in again.

To end the session, select **Account…** in the Presswork menu, then **Sign out on this device**. Presswork removes the session from the credential store and from the server. An open server project closes, and the scratchpad opens. On a computer that other persons use, sign out before you leave it.

If your session ends in a different way, the status bar shows **Signed out**. This occurs if you sign this computer out from a different device, or if you change your password there. The open project and your text stay. Click the status bar and sign in again. Presswork then sends the changes that the server does not have.

If you use two-factor sign-in, the dialog then asks for a code. Type the 6-digit code from your authenticator app, or one of your recovery codes, and select **Sign in** again.

After 5 wrong passwords or codes in 15 minutes, the server refuses sign-ins for your email address for 15 minutes.

## Server projects

Select a project on the Home tab. It opens with all its text files, images, and fonts, and with the settings in `presswork.toml`, as a project on this computer does. The files panel shows them, and the preview compiles all of them.

- Your changes go to the server while you type. The changes of the other persons come to you, also in the files that you do not look at. You do not have to save.
- Make, rename, and delete files in the files panel. The change is for all persons of the project.
- **Add files…** in the files panel copies images, fonts, and other files from your computer into the project.
- Presswork keeps a copy of the files on this computer for the preview and the exports. To open a server project, you need a connection to the server.

An administrator of an organization can make a project:

- **New project…** has the list **Place**. Select the organization, type the name, and select **Make project**. The project starts with the files of the template.
- To move a project from this computer to the server, open it. Then select **Put on the server…** in the Presswork menu. Presswork copies the files to a new project on the server and opens it. The folder on this computer stays, but later changes do not go into it.

Members ask an administrator for a new project. The project then shows on the Home tab of all persons who can see it. They do not have to open Home again. If the connection stopped, the project shows when the connection is live again.

### Rename a project

An administrator can change the name of a project. On the Home tab, right-click the project and select **Rename**. Type the new name and press Enter. Escape keeps the old name. All persons of the organization see the new name at once.

### Archive and delete projects

An administrator can take a project out of the lists. Right-click the project on the Home tab:

- **Move to the archive** is for a project that is complete. The project leaves the lists of all persons, together with its tasks and tickets. A person who has it open can continue to work.
- **Delete…** asks first. Then the project goes away for all persons, and it closes for each person who has it open. The server keeps it for one year.

To get a project back, select **Archive** at the end of the name of the organization, on the Home tab or in the Packages tab. The list shows who archived or deleted each project and package, and how long the server keeps it. Select **Restore**. The project comes back with all its files, tasks, and comments.

Members can see the archived items, but only administrators can restore them. Members do not see the deleted items.

For a project on this computer, right-click it on the Home tab. **Remove from the list** does not change the folder. **Move to the trash…** asks first, and then moves the folder to the trash of your system.

## Your account

Select **Account…** in the Presswork menu. The item shows while a server connection is open. The panel takes the place of the workspace. Select **Close** or a workspace to go back.

- **Sessions** lists each device that signed in to your account, with the time of the sign-in and of the last use. **This device** marks the computer that you use now. Select **Sign out** to end the session of a different device, for example a lost laptop or a device that you do not know. The device then gets no more texts and messages. **Sign out on this device** ends the session of this computer.
- **Access tokens** are for scripts and CI systems that use the server API. Type a name, select how long the token is valid, and select **Make token**. Select **Copy** and keep the token in a safe place. The token shows only one time. A token has almost all your rights, so select **Revoke** for each token that you do not use. A token cannot change a password or make a reset token.
- **Password** changes your password. Type the current password, then the new password two times. A password must have 12 or more characters. Select **Change password**. The other devices are signed out and all your access tokens are revoked. This device stays signed in. If you do not know the current password, use a reset token (see [Forgotten password](#forgotten-password)).
- **Two-factor sign-in** adds a code from an authenticator app on your phone to each sign-in. Then a person who knows your password cannot sign in without your phone. See [Two-factor sign-in](#two-factor-sign-in).
- **Email** sets the summary of your unread notifications: **Each day**, **Each week**, or **No email**. Refer to [Tickets and the inbox](tickets.md#the-inbox). On an older server, this section says that the server cannot send summaries.

## Two-factor sign-in

You need an authenticator app on your phone, for example Google Authenticator, Microsoft Authenticator, Aegis, or 2FAS.

1. Select **Account…** in the Presswork menu, then **Two-factor sign-in**.
2. Select **Set up two-factor sign-in**.
3. Scan the QR code with the authenticator app. If you cannot scan it, type the setup key in the app.
4. Type the 6-digit code that the app shows. Select **Turn on**.
5. Presswork shows 10 recovery codes. Select **Copy codes** and keep the codes in a safe place, for example a password manager. The server does not show them again.

At each sign-in, the server dialog then asks for a code after your password. A recovery code works one time in place of a code. Your other devices stay signed in.

To turn off two-factor sign-in, open **Two-factor sign-in**, type a code or a recovery code, and select **Turn off**. To get new recovery codes, turn off two-factor sign-in and set it up again.

If you lose your phone and your recovery codes, ask the administrator of the server. The administrator can turn off two-factor sign-in for your account with a server command.

## Where your project is

You can be signed in to a server and work in a project that is only on your computer. The top bar shows the name of the open project and where it is:

| Top bar | Meaning |
| --- | --- |
| Laptop, **On this computer** | The project is a folder on your computer. Other persons do not see it. |
| Cloud with a check mark, **Synced** | The project is on the server. Your changes go there at once, and the changes of the other persons come to you. |
| Arrows, **Syncing** | Presswork gets the newest version of the project from the server. |
| Yellow cloud with a line, **Offline** | The project is on the server, but the connection stopped. Presswork tries again every 3 seconds. Your changes stay on your computer and go to the server when the connection is live again. |
| Red cloud with a mark, **Not synced** | The server and your Presswork have versions that do not work together. Your changes stay on your computer until then. |

If you are an administrator, click **On this computer** to put the project on the server. In a narrow window, only the symbol shows. Move the pointer onto it to see the name and the meaning.

## The connection

The right end of the status bar always shows the server connection, also on the Home tab and in local projects:

| Status bar | Meaning |
| --- | --- |
| **Not connected** and a gray cloud with a line | You are not signed in to a server. |
| Green cloud, the server and your name, for example **press.example.com · Ann** | You are signed in, and the connection is live. |
| Yellow arrows, **Connecting** | Presswork connects to the server. |
| Yellow cloud, the server and your name | The connection is live, but the server has an older version of Presswork. Some functions do not work until its administrator updates it. |
| Red cloud with a line, **Offline** | You are signed in, but Presswork cannot connect to the server. Presswork tries again. |
| Red cloud with a mark, **Not compatible** | The server and your Presswork have versions that do not work together. A note shows which of them needs an update. Your changes stay on your computer until then. |

Without a connection, select it to sign in. With a connection, select it to open your account. In a narrow window, only the symbol shows. Move the pointer onto it to see the server and your name.

If you open a local project, it takes the place of the server project. The connection, the chat, and the inbox stay open.

## Administration

If you are an administrator of an organization or of the server, select **Administration…** in the Presswork menu. The item shows while a server connection is open. The panel takes the place of the workspace. Select **Close** or a workspace to go back.

![The members of an organization with their roles](../images/members.png)

- **Overview** shows the numbers of members, administrators, waiting invites, projects, documents, open tickets, and library works and files, and the storage of the library files. It also shows if library files wait for optical character recognition (OCR) or failed.
- **Members** lists the members with their email addresses. Select a role in the list of a member to change it. **Remove** asks again, then removes the person from the organization. The live connections of that person close. An organization keeps one administrator or more, so the server refuses to remove the last administrator or to change the role.
- **Invites**: type the email address, select the role, and select **Make invite**. If the server can send email, it sends the token to the person. If not, select **Copy invite message**, and send the message to the person, for example in a chat app. The message has the steps, the invite link, the server address, the token, and the end date. **Copy** copies only the token. The token shows only one time. The list below shows the invites that are not used. **Revoke** makes an invite not valid.
- **ISBNs** has the International Standard Book Numbers (ISBN) of your publisher. Refer to [The ISBNs of an organization](#the-isbns-of-an-organization).
- **House style** has the rules that all projects of the organization use. Refer to [The rules of an organization](spelling.md#the-rules-of-an-organization).
- **Claude** has the limit for the costs of each month in US dollars, and the costs of this month. Select the persons who can use Claude. An administrator can always use it. For each person, the list shows the number of tables and their cost in this month. A limit of zero turns Claude off. Refer to [Lift a table](tasks-chat-library.md#lift-a-table).
- **Activity** lists the last 200 changes: invites, revokes, accepted invites, role changes, removals, archived, deleted, and restored projects and packages, deleted and restored pages of the wiki, added, used, free, and removed ISBNs, and requests for a permission with their answers. Each change has the person and the time.

If you administer more organizations, select the organization in the list at the top of the panel.

If you are a server administrator, the panel also has the group **Server**:

- **Server** shows the version, the start time, the numbers of organizations, users, sessions, and library files, the library storage, the jobs, and the backups. If the backups are off, it shows how to turn them on.
- **Organizations** lists all organizations. To make one, type its name and the email address of its first administrator, and select **Make organization**. Give the invite token to that person.
- **Users** lists all users. **Make server administrator** and **Remove server role** change the role. The server keeps one server administrator or more. **Reset token** makes a password reset token for the user.
- **Jobs** lists the jobs that failed, for example OCR, with their errors.

The panel of an administrator also has the group **Account**. Refer to [Your account](#your-account).

### The ISBNs of an organization

An ISBN agency assigns a group of numbers to a publisher. Presswork keeps them in one list, so that no number goes to two books.

![The list of the used ISBNs with the book, the form, the person, and the date](../images/isbns.png)

1. In **Administration…**, select **ISBNs**, and click **Add numbers…**.
2. Paste the list of your agency. Presswork ignores the other columns of the list. If all your numbers start with the same 8 to 11 digits, type only these digits. Presswork then adds all numbers after them.
3. Examine the number of ISBNs below the field, and click **Add**.

Presswork examines the last digit of each number, and refuses a list with a wrong one. An organization can have 10,000 numbers.

To change between the two lists, click **used** or **free**. The field at the top finds a number or a title. Click a row to open it:

- If a book outside Presswork has a free number, type the title, select the form, and click **Mark as used**.
- **Remove** removes a free number from the list, for example if it belongs to a different publisher.
- **Make free** makes a used number free, for example after a mistake. Do this only if no copy of the book has the number.

## Work offline

Your text changes stay in the document while you are offline, and go to the server when the connection is live again. Presswork keeps them also when you close it. They go to the server after the next start, when you are signed in with the same account.

Tickets, replies, tasks, and chat messages can also wait. If Presswork cannot reach the server when you send one, it keeps the change and empties the field. The status bar then shows **To send** with the number of waiting changes. Presswork keeps them also when you close it.

- When the connection is live again, Presswork sends the waiting changes in sequence. A change that is already on the server does not come a second time.
- If the server refuses a change, for example because your permission changed, **To send** shows in red. Click it to see each change and the reason.
- **Send now** (the round arrow in the header) sends the changes again. **Discard** removes a change.
