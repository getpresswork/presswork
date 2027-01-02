app-title = Presswork

splash-fonts = Fonts
splash-settings = Settings
splash-dictionaries = Dictionaries
splash-pages = Pages

window-minimize = Minimize
window-maximize = Maximize
window-restore = Restore
window-close = Close

tool-hide = Hide

menu-new-project = New project…
menu-new-window = New window
menu-open-folder = Open folder…
menu-share = Put on the server…
menu-connect = Connect to a server…
menu-admin = Administration…
menu-account = Account…
menu-support-bundle = Make a support bundle…
members-role-administrator = Administrator
members-role-member = Member
members-remove = Remove
members-remove-confirm = Remove { $name }
members-invites = Invites that wait
members-no-invites = No invites wait.
members-valid-until = Valid until { $date }
members-revoke = Revoke
members-revoke-confirm = Revoke the invite
members-invite-title = Invite a person
members-email-placeholder = Email address
members-make-invite = Make invite
members-invite-made = Give this invite token to { $email }. It is valid for 7 days and one use.
members-invite-emailed = The server sent this invite token to { $email }. It is valid for 7 days and one use.
members-copy = Copy
members-copy-message = Copy invite message
members-invite-message =
    You have an invite to { $organization } on Presswork.

    1. Install Presswork from getpresswork.github.io/presswork.
    2. Open the invite link below. Presswork starts and fills in the server address and the token.
    3. If the link does not open Presswork, open Presswork. Select Connect to a server…, then Use an invite. Paste this message into Invite token.
    4. Type your name and a password with 12 or more characters. Select Join.

    Invite link: { $link }

    Server address: { $server }
    Invite token: { $token }

    The invite is valid until { $until } and for one use.
admin-title = Administration
account-title = Account
admin-group-account = Account
admin-section-sessions = Sessions
admin-section-tokens = Access tokens
admin-section-password = Password
admin-section-two-factor = Two-factor sign-in
admin-section-email = Email
account-sessions-note = Each device that signs in has a session. Sign out the devices that you do not use or do not know.
account-this-device = This device
account-session-line = Signed in { $created } · last used { $used }
account-session-end = Sign out
account-sign-out = Sign out on this device
account-tokens-note = Scripts and CI systems use personal access tokens. A token has all your rights. Revoke a token that you do not use.
account-token-name = Name of the token, for example CI
account-token-make = Make token
account-token-made = Copy this token for { $name } now. The server does not show it again.
account-token-line = Made { $created } · { $expires } · { $used }
account-token-until = valid until { $date }
account-token-no-end = no end date
account-token-used = last used { $date }
account-token-never = not used yet
account-token-revoke = Revoke
account-token-revoke-confirm = Revoke the token
account-no-tokens = You have no access tokens.
account-expiry-month = 30 days
account-expiry-quarter = 90 days
account-expiry-year = 1 year
account-expiry-never = No end date
account-password-note = A password must have 12 characters or more. When you change your password, your other devices are signed out and your access tokens are revoked.
account-password-current = Current password
account-password-new = New password
account-password-repeat = Type the new password again
account-password-different = The two new passwords are not the same.
account-password-change = Change password
account-password-changed = Your password changed. Your other devices are signed out and your access tokens are revoked.
account-password-wrong = The current password is not correct.
account-summary-note = The server can send you one email with your unread notifications. A notification goes into the email only if it is unread for one hour or more. The server sends these emails only if its administrator turned on email.
account-summary-label = Summary of unread notifications
account-summary-daily = Each day
account-summary-weekly = Each week
account-summary-off = No email
account-summary-old-server = This server cannot send summary emails. Ask the administrator to update it.
account-two-factor-note = With two-factor sign-in, the server asks for a code from an authenticator app on your phone after your password. Then a person who knows your password cannot sign in without your phone.
account-two-factor-set-up = Set up two-factor sign-in
account-two-factor-scan = Scan this QR code with your authenticator app. If you cannot scan it, type the setup key in the app. Then type the code that the app shows.
account-two-factor-key = Setup key
account-two-factor-code = Code from your authenticator app
account-two-factor-turn-on = Turn on
account-two-factor-cancel = Cancel
account-two-factor-on = Two-factor sign-in is on.
account-two-factor-off-note = To turn off two-factor sign-in, type a code from your authenticator app or a recovery code.
account-two-factor-turn-off = Turn off
account-recovery-note = Save these recovery codes in a safe place now. If you do not have your phone, you can sign in with a recovery code. Each code works one time. The server does not show these codes again.
account-recovery-copy = Copy codes
admin-group-organization = Organization
admin-group-server = Server
admin-section-server = Server
admin-section-organizations = Organizations
admin-section-users = Users
admin-section-jobs = Jobs
server-stat-version = Presswork server
server-stat-database = Database version
server-stat-started = Started
server-stat-organizations = Organizations
server-stat-users = Users
server-stat-admins = Server administrators
server-stat-sessions = Sessions used in 30 days
server-stat-files = Library files
server-stat-storage = Library storage
server-stat-queued = Jobs that wait
server-stat-running = Jobs that run
server-stat-failed = Failed jobs
server-backups-title = Backups
server-backups-off = Scheduled backups are off. Set backup_folder in the server settings to make a backup each day.
server-backups-on = A backup each day at { $time } UTC in { $folder }. The server keeps { $keep } files.
server-backups-none = No backup file is in the folder yet.
server-backups-last = { $count ->
    [one] 1 file. It is { $name } ({ $size }, { $date }).
   *[other] { $count } files. The last is { $name } ({ $size }, { $date }).
}
server-offsite-off = Off-site copies are off. Set backup_s3_bucket in the server settings to send each backup to object storage.
server-offsite-on = The server sends a copy of each backup to the bucket { $bucket }.
server-offsite-none = No copy is in the bucket yet.
server-offsite-last = The last copy is { $name } ({ $size }, { $date }).
server-offsite-failed = The last copy failed: { $error }
server-org-new = Make an organization
server-org-name = Name of the organization
server-org-admin = Email address of its first administrator
server-org-make = Make organization
server-org-made = Give this invite token to { $email }, the first administrator of { $name }. It is valid for 7 days and one use.
server-org-emailed = The server sent this invite token to { $email }, the first administrator of { $name }. It is valid for 7 days and one use.
server-org-line = { $members ->
    [one] 1 member
   *[other] { $members } members
} · { $projects ->
    [one] 1 project
   *[other] { $projects } projects
} · { $storage }
server-user-line = { $organizations ->
    [one] 1 organization
   *[other] { $organizations } organizations
}
server-user-admin-line = Server administrator · { $organizations ->
    [one] 1 organization
   *[other] { $organizations } organizations
}
server-user-seen = last seen { $date }
server-user-signed-out = not signed in
server-user-make-admin = Make server administrator
server-user-make-admin-confirm = Make { $name } a server administrator
server-user-remove-admin = Remove server role
server-user-reset = Reset token
server-reset-made = Give this reset token to { $email }. It is valid for 24 hours and one use.
server-reset-emailed = The server sent this reset token to { $email }. It is valid for 24 hours and one use.
server-jobs-none = No jobs failed.
server-job-line = { $kind } · { $attempts ->
    [one] 1 attempt
   *[other] { $attempts } attempts
} · { $time }
admin-close = Close
admin-section-overview = Overview
admin-section-members = Members
admin-section-invites = Invites
admin-section-house-style = House style
house-style-note = Each project on the server uses these rules. A project can add its own rules in the file presswork-style.toml.
house-style-changed = { $name } changed it on { $time }.
house-style-save = Save
house-style-error-file = The text is not valid TOML. { $problem }
house-style-error-missing = Rule { $rule } has no text and no pattern.
house-style-error-both = Rule { $rule } has a text and a pattern. Use only one of them.
house-style-error-empty = Rule { $rule } has an empty text or pattern.
house-style-error-pattern = The pattern of rule { $rule } is not valid: { $problem }.
admin-section-activity = Activity
admin-show-all = Show all
admin-content = Projects and library
admin-stat-invites = Invites that wait
admin-stat-projects = Projects
admin-stat-documents = Documents
admin-stat-open-tickets = Open tickets
admin-stat-works = Library works
admin-stat-files = Library files
admin-stat-storage = Library storage
admin-files-in-progress = { $count ->
    [one] 1 library file waits for OCR.
   *[other] { $count } library files wait for OCR.
}
admin-files-failed = { $count ->
    [one] 1 library file failed. The Research workspace shows the problem.
   *[other] { $count } library files failed. The Research workspace shows the problem of each.
}
members-no-activity = No administration events.
audit-server-command = A server command
audit-role-administrator = administrator
audit-role-member = member
audit-invite-made = { $actor } made an invite for { $subject } as { $role }.
audit-invite-revoked = { $actor } revoked the invite for { $subject }.
audit-invite-accepted = { $subject } accepted an invite as { $role }.
audit-role-changed = { $actor } changed the role of { $subject } to { $role }.
audit-member-removed = { $actor } removed { $subject }.
audit-permission-requested = { $permission ->
    [see_price] { $actor } asked to see the price of one copy of { $project }.
    [use_claude] { $actor } asked to use Claude in { $project }.
   *[other] { $actor } asked for a permission in { $project }.
}
audit-permission-allowed = { $permission ->
    [see_price] { $actor } let { $subject } see the price of one copy of { $project }.
    [use_claude] { $project ->
        [none] { $actor } let { $subject } use Claude.
       *[other] { $actor } let { $subject } use Claude in { $project }.
    }
   *[other] { $actor } gave { $subject } a permission in { $project }.
}
audit-permission-refused = { $permission ->
    [see_price] { $actor } did not let { $subject } see the price of one copy of { $project }.
    [use_claude] { $project ->
        [none] { $actor } did not let { $subject } use Claude.
       *[other] { $actor } did not let { $subject } use Claude in { $project }.
    }
   *[other] { $actor } refused { $subject } a permission in { $project }.
}
audit-project-archived = { $actor } moved the project “{ $subject }” to the archive.
audit-project-deleted = { $actor } deleted the project “{ $subject }”.
audit-project-restored = { $actor } restored the project “{ $subject }”.
audit-package-archived = { $actor } moved the package { $subject } to the archive.
audit-package-deleted = { $actor } deleted the package { $subject } { $versions }.
audit-package-restored = { $actor } restored the package { $subject } { $versions }.
audit-role-made = { $actor } made the role { $subject }.
audit-role-edited = { $actor } changed the role { $subject }.
audit-role-deleted = { $actor } deleted the role { $subject }.
audit-project-assigned = { $actor } assigned “{ $project }” to { $subject }.
audit-project-unassigned = { $actor } removed { $subject } from “{ $project }”.
audit-wiki-page-deleted = { $actor } deleted the wiki page “{ $subject }”.
audit-wiki-page-restored = { $actor } restored the wiki page “{ $subject }”.
audit-isbns-added = { $count ->
    [one] { $actor } added 1 ISBN.
   *[other] { $actor } added { $number } ISBNs.
}
audit-isbn-taken = { $actor } gave the ISBN { $subject } to “{ $project }”.
audit-isbn-freed = { $actor } made the ISBN { $subject } free. “{ $project }” had it.
audit-isbn-removed = { $actor } removed the ISBN { $subject }.
support-title = Make a support bundle
support-intro = The bundle contains this summary and the last log files. Presswork replaced the path of your home folder, the paths of your projects, and email addresses. Look at the content before you send the file to a person.
support-logs = Log files
support-no-logs = No log files.
support-save = Save…
support-cancel = Cancel
support-saved = The support bundle is in { $path }.
support-failed = Presswork cannot write the file.
menu-save = Save
menu-typst = Typst versions and dictionaries
menu-docs = Typst documentation
menu-packages = Typst packages
menu-settings = Settings…
editor-title = Scratchpad
settings-title = Settings
release-with-name = Presswork { $version } “{ $name }”
release-without-name = Presswork { $version }
release-prerelease = Pre-release
release-stage =
    { $stage ->
        [alpha] alpha { $number }
        [beta] beta { $number }
       *[other] release candidate { $number }
    }
settings-scale = Size
settings-colors = Colors
settings-islands = Islands
settings-adwaita = Adwaita
settings-cyanotype = Cyanotype
settings-high-contrast = High contrast
settings-language = Language
settings-language-system = Language of the system
settings-language-english = English
settings-language-spanish = Español
settings-brightness = Light or dark
settings-system = Same as the system
settings-light = Light
settings-dark = Dark
settings-editor = Editor
settings-vim = Use Vim keys
settings-motion = Animate panels and dialogs
settings-busy = Warn me when the computer is busy
settings-autosave = Save text automatically
settings-personal-words = Open personal dictionary
settings-close = Close
settings-appearance = Appearance
settings-spelling = Spelling
settings-dictionaries = Dictionaries…
settings-no-dictionary = No dictionary is installed. Presswork does not check the spelling.
settings-languages = Presswork checks the spelling of: { $languages }.
settings-search = Search the settings
settings-nothing = No setting has these words.
menu-bold = Bold
menu-italic = Italic
menu-comment = Comment the lines, or remove the comment
menu-image = Image…
menu-larger = Make the interface larger
menu-smaller = Make the interface smaller
menu-usual-size = Show the interface at 100%
menu-table = Table…
menu-design = Page design…
menu-math = Equation…

math-title-new = Insert an equation
math-title-edit = Edit the equation
math-hint = Type Typst math, or click a symbol to put it at the cursor.
math-structures = Structures
math-greek = Greek
math-operators = Operators
math-relations = Relations
math-arrows = Arrows
math-sets = Sets and logic
math-block = On its own line
math-no-preview = Presswork cannot show this equation. It can contain a name that is only in your document.
math-cancel = Cancel
math-insert = Insert
math-save = Save
math-changed = A different person changed this equation. Close this window, and open the equation again.

design-title = Page design
design-hint = These are the set rules at the start of the file. An empty field uses the Typst value.
design-section-document = Document
design-section-page = Page
design-document-title = Title
design-running-head = Running head
design-head-none = None
design-head-chapter = Chapter title
design-head-book = Book title and chapter title
design-section-text = Text
design-section-paragraphs = Paragraphs
design-section-lists = Lists
design-list-marker = Bullet
design-list-indent = Bullet list indent
design-item-numbers = Item numbers
design-item-indent = Numbered list indent
design-section-headings = Headings
design-paper = Paper
design-margin-top = Top margin
design-margin-bottom = Bottom margin
design-margin-inside = Inside or left margin
design-margin-outside = Outside or right margin
design-columns = Columns
design-page-numbers = Page numbers
design-font = Font
design-text-size = Text size
design-language = Language
design-justify = Alignment
design-justify-on = Justify the text
design-leading = Space between lines
design-indent = First line indent
design-heading-numbers = Heading numbers
design-code = Code in the source sets this value.
design-problem-count = Write 1 or more.
design-problem-length = Use 11pt or 0.65em.
design-problem-margin = Use 2cm or 10%.
design-cancel = Cancel
design-save = Save
design-apply = Apply
image-title = Add an image
image-pick = Select an image
image-needs-project = Open a project first. Then Presswork can put the image into its folder.
image-caption = Caption
image-caption-hint = With a caption, the image gets a number, for example Figure 1. The caption can contain Typst markup.
image-caption-problem = A mark or a bracket in the caption has no end.
image-alt = Description
image-alt-hint = Describe the image for readers who cannot see it.
image-width = Width
image-width-automatic = Automatic
image-cancel = Cancel
image-insert = Insert
design-needs-typst = This function changes Typst source. Open a Typst file first.

table-title-new = Insert a table
table-title-edit = Edit the table
table-hint = A cell can contain Typst markup. Push Tab to go to the next cell, or Enter to go to the cell below.
table-row-add = Add a row
table-column-add = Add a column
table-row-remove = Remove the row
table-column-remove = Remove the column
table-header = The first row is the header
table-merge = Merge cells
table-merge-hint = Click two cells to merge the block between them. Click a merged cell to divide it. Click Merge cells again to type.
table-align-left = Align the column to the left
table-align-center = Center the column
table-align-right = Align the column to the right
table-width = The width of the column, for example 4cm, 25%, or 1fr
table-cancel = Cancel
table-insert = Insert
table-save = Save
table-changed = A different person changed this table. Close this window, and open the table again.
table-not-editable = The table builder cannot edit this table, because it has lines, comments, or code. Change the source instead.

vim-normal = Normal
vim-insert = Insert
vim-visual = Visual
vim-visual-line = Visual line
menu-logs = Logs
menu-quit = Quit
menu-close = Close
menu-find = Find…
menu-bar-about = About Presswork
menu-bar-services = Services
menu-bar-hide = Hide Presswork
menu-bar-hide-others = Hide others
menu-bar-show-all = Show all
menu-bar-quit = Quit Presswork
menu-bar-file = File
menu-bar-edit = Edit
menu-bar-format = Format
menu-bar-book = Book
menu-bar-view = View
menu-bar-window = Window
menu-bar-help = Help
menu-bar-undo = Undo
menu-bar-redo = Redo
menu-bar-cut = Cut
menu-bar-copy = Copy
menu-bar-paste = Paste
menu-bar-select-all = Select all
menu-bar-zoom = Zoom
menu-bar-all-to-front = Bring all to front
shortcut = Ctrl+{ $key }
shortcut-mac = Cmd+{ $key }
shortcut-shift = Ctrl+Shift+{ $key }
shortcut-shift-mac = Shift+Cmd+{ $key }

server-title = Connect to a server
server-address = Server address
server-address-placeholder = https://press.example.com
server-email = Email address
server-password = Password
server-sign-in = Sign in
server-signing-in = Signing in…
server-cancel = Cancel
server-close = Close
server-sign-out = Sign out
server-problem-expired = The session ended. Sign in again.
server-signed-in-title = Connected to a server
server-signed-in = You are signed in to { $server } as { $user }.
server-no-projects = No projects. An administrator of the organization can make one.
server-no-projects-admin = No projects. Make the first one with New project.
server-project-no-folder = Presswork did not find a folder for the files of the project.
server-project-problem = The server did not make the change. { $problem }
server-invite-title = Join with an invite
server-reset-title = Set a new password
server-invite-token = Invite token
server-reset-token = Reset token
server-name = Your name
server-new-password = New password
server-invite-hint = Type 12 characters or more. If you have an account on this server, type its password.
server-password-hint = Type 12 characters or more.
server-code = Code from your authenticator app
server-code-hint = Type the 6-digit code from your authenticator app, or one of your recovery codes.
server-join = Join
server-set-password = Set password
server-busy = Wait…
server-have-invite = Use an invite
server-have-reset = Use a reset token
server-forgot = Forgotten password
server-forgot-title = Get a reset token
server-send-reset = Send a reset token
server-reset-sent = If the email address has an account, the server sent a reset token to it. Type the token and a new password.
server-back = Back to sign-in
server-password-changed = Your password is changed. Sign in with the new password.
server-problem-token = The token is not correct. Copy all of the token that your administrator gave you.
server-problem-signed-in = You are signed in. To use the link, sign out.
server-problem-address = The server address must start with http:// or https://.
server-problem-unreachable = Presswork cannot connect to the server. Make sure that the address is correct.
server-problem-status = The server answered with the status { $status }.
server-answer-wrong-credentials = The email address or the password is not correct.
server-answer-wrong-code = The code is not correct.
server-answer-mail-off = This server cannot send email. Ask an administrator for a reset token.
server-answer-forbidden = You do not have the permission for this function.
server-answer-link-not-valid = The link was used, expired, or does not exist.
server-answer-not-found = The item does not exist.
server-answer-internal = The server cannot complete the request.

your-tasks-title = Your tasks
your-tasks-project = Project tasks
your-tasks-empty = You have no open tasks or tickets.
your-tasks-no-tasks = You have no open tasks.
your-tasks-no-ticket-list = This server cannot list your tickets. Update the server to the newest version.
your-tasks-tickets = Tickets
your-tasks-late = Late · { $date }
your-tasks-today = Due today
your-tasks-finish = Mark as done
your-tasks-open-again = Mark as not done
your-tasks-due = Due { $date }
your-tasks-old-server = This server cannot list your tasks. Update the server to the newest version.
tasks-number = Task { $number }
tasks-list = List
tasks-board = Board
tasks-calendar = Calendar
tasks-month-before = Previous
tasks-month-now = This month
tasks-month-after = Next
tasks-no-date = No due date
tasks-more = { $count } more
tasks-empty = This project has no tasks. Add the first task.
tasks-placeholder = New task
tasks-add = Add
tasks-open = Open
tasks-to-do = To do
tasks-in-progress = In progress
tasks-done = Done
tasks-change-text = Change the text
tasks-text-title = Title
tasks-text-description = Description
tasks-text-save = Save
tasks-text-cancel = Cancel
tasks-delete = Delete
confirm-cancel = Cancel
tasks-keep = Keep the task
tasks-confirm-delete = Delete the task and its comments
tasks-assign = Assign to
tasks-nobody = Nobody
tasks-state = State
tasks-due = Due date
tasks-due-today = Today
tasks-due-tomorrow = Tomorrow
tasks-due-week = In a week
tasks-due-remove = Remove
tasks-comments = Comments
tasks-comments-old-server = This server cannot keep comments on tasks. Update the server to the newest version.
tasks-comment-count = { $count ->
    [one] 1 comment
   *[other] { $count } comments
}
tasks-comment-placeholder = Write a comment
tasks-comment = Comment
tasks-due-set = Set
tasks-due-invalid = Write the date as { $form }, for example { $example }. Leave the field empty to remove the date.
tasks-checklist = Checklist
tasks-checklist-count = { $done } of { $count }
tasks-checklist-placeholder = New item
tasks-checklist-add = Add
tasks-checklist-done = Mark as done
tasks-checklist-not-done = Mark as not done
tasks-checklist-change = Change the text
tasks-checklist-delete = Delete
tasks-checklist-by = { $name }, { $time }
tasks-templates = Templates
tasks-start-template = Start with a template

templates-title = Task templates
templates-back = Back to the tasks
templates-ready = From Presswork
templates-own = From your organization
templates-publication = Publication date
templates-publication-note = Presswork calculates the due dates from this date. If the field is empty, the tasks get no due dates.
templates-use = { $count ->
    [one] Add 1 task
   *[other] Add { $count } tasks
}
templates-days = { $days ->
    [0] On the publication date
    [one] 1 day before
   *[other] { $days } days before
}
templates-items = { $count ->
    [one] 1 item
   *[other] { $count } items
}
templates-new = New template
templates-from-project = Template from these tasks
templates-change = Change
templates-copy = Make a copy
templates-delete = Delete
templates-keep = Keep the template
templates-confirm-delete = Delete the template
templates-name = Name
templates-tasks = Tasks
templates-tasks-note = Write each task on its own line. Before the title, write the days before the publication and a colon, for example 90: Copyedit. Start a checklist item with a hyphen, and a line of the description with >.
templates-count = { $count ->
    [one] 1 task
   *[other] { $count } tasks
}
templates-save = Save
templates-cancel = Cancel
templates-taken = A template with this name exists. Write a different name.
templates-old-server = This server cannot keep templates. Update the server to the newest version.

plan-problem-days = Line { $line }: the number of days is too large.
plan-problem-title = Line { $line }: the task has no title.
plan-problem-first = Line { $line }: write a task before its checklist and its description.
plan-book = Book
plan-book-tasks =
    300: Manuscript complete
    - All chapters
    - Permissions for pictures and long quotations
    - Front matter and back matter
    270: Development edit
    210: Copyedit
    - House style
    - Names, dates, and numbers
    - Notes and bibliography
    180: Author answers the queries
    165: Typeset the pages
    - Page design
    - Running heads
    - Contents
    150: First proof
    - Page numbers and cross-references
    - Captions and tables
    - Word divisions and short last lines
    130: Corrections
    125: Index
    120: Cover
    - ISBN and barcode
    - Width of the spine
    - Text on the back
    115: Final proof
    100: Files to the printer
    - Check of the print PDF
    - Proof from the printer
    90: E-book
    - Check with EPUBCheck
    - Descriptions of the pictures
    60: Review copies
    0: Publication
plan-issue = Issue of a periodical
plan-issue-tasks =
    90: Commission the articles
    60: All drafts are in
    45: Edit the articles
    - Facts and names
    - Length
    30: Pictures and captions
    - Permissions
    21: Layout
    - Contents
    - Page numbers
    14: Proof
    10: Approve the pages
    7: Files to the printer
    0: Publication
plan-report = Report
plan-report-tasks =
    60: Draft complete
    45: Review
    30: Edit
    - Numbers and sources
    - Names
    20: Layout
    - Figures and tables
    - Descriptions of the pictures
    10: Proof
    3: Approval
    0: Publication

library-title = Library · { $organization }
library-add-source = Add a source
library-sort = Sort the works
library-sort-title = By title
library-sort-creator = By creator
library-sort-year = By year
library-find-pages = Find in the pages
library-filter = Filter by title, creator, year, or key
library-count = { $shown } of { $all }
library-no-match = No work has all these words.
library-filter-pages = Find the words in the pages
library-dismiss = Close the message
library-select-hint = Select a work to see its details.
library-back = All works
library-all-quotations = All quotations
library-has-file = Has a PDF file
library-copy-key = Copy the citation key
library-editions = Editions
library-edition-plain = Edition
library-add = Add PDF…
library-add-file = Add its PDF…
library-cite-work = Cite work
library-cite-needs-document = Open a project, then cite the work in it.
library-cite-no-work = The list of works does not have this work. Open the Research workspace again, then cite the work.
library-cite-unreadable = Presswork cannot read library.yml in the project folder, so it did not cite the work. Correct the file, then cite the work again.
library-cite-add-file = Presswork cannot change the bibliography call in { $file }. Add library.yml from the project folder to that call.
library-lookup = Add by DOI or ISBN…
library-lookup-title = Add by DOI or ISBN
library-lookup-placeholder = DOI or ISBN, for example 978-0-88179-206-5
library-lookup-note = Presswork sends only this number, to doi.org for a DOI or to openlibrary.org for an ISBN.
library-lookup-add = Find and add
library-lookup-wait = Presswork asks the service about this number.
library-lookup-invalid = This is not a valid DOI or ISBN. Examine the number, then try again.
library-lookup-missing = The service does not know this number. Examine the number, or add the work yourself.
library-lookup-failed = The lookup failed. Examine the network connection, then try again.
library-import = Import…
library-importing = Presswork adds the works to the library.
library-imported = Works added: { $added }. Works that the library already has: { $skipped }.
library-import-unread = Entries that Presswork cannot read: { $count } ({ $keys }).
library-import-problem = Presswork cannot read the file. { $reason }
library-search-placeholder = Words in the pages
library-search = Find
library-pages-hint = Write words, then press Enter. The server finds the pages that have all the words.
library-searching = The server looks for the words in the pages.
library-works = Works
library-quotations = Quotations
quotations-check-again = Check the quotations again
quotations-checking = The server compares the quotations with the library.
quotations-empty = The document has no quotation from a work in the library. After a quotation, write its citation, for example “Good paper” @field-notes[p. 12].
quotations-select = Select a quotation to compare it with the page.
quotations-count = { $problems } of { $all } need a check
quotation-correct = Correct
quotation-other-words = Different words
quotation-other-page = Different page
quotation-not-found = Not found
quotation-no-text = No text
quotation-correct-detail = The words agree with page { $page }.
quotation-other-words-detail = Some words are different on page { $page }.
quotation-other-page-detail = The words are on page { $page }, not on the cited page.
quotation-not-found-detail = The standard edition does not have these words.
quotation-no-text-detail = The library has no text for this work. Add a file to its standard edition.
quotation-in-document = In the document
quotation-on-page = On page { $page }
quotation-go = Go to the text
quotation-read = Read page { $page }
quotation-use-page = Use page { $page }
quotation-changed = The citation changed after the check. Check the quotations again.
library-try-again = Try again
library-empty = The library has no works. Add the first PDF file.
library-no-hits = No page has all these words.
library-hit-page = p. { $page }
library-show-work = Show the work
library-cite = Cite
library-read = Read
reader-back = Library
reader-not-pdf = Presswork cannot read this PDF file.
picture-not-read = Typst cannot read this picture.
reader-page-count = of { $pages }
reader-page-place = ({ $page } of { $pages })
reader-find = Find in the file
reader-matches = { $current } of { $count }
reader-no-matches = No matches
reader-searching = Searching
reader-highlight = Highlight
reader-comment = Comment
library-source-gone = This source is not in the library now.
reader-notes = Notes
notes-empty = Select text on a page, then click Highlight or Comment. The notes that your team shares show here too.
notes-page = Page { $page }
notes-private = Only you see this note.
notes-write = Write a comment
notes-edit = Edit
notes-open = Open the comment
notes-share = Share with the team
notes-share-new = Share with the team
notes-unshare = Make private
notes-delete = Delete
notes-delete-confirm = Delete the note
notes-cite = Cite
notes-save = Save
notes-cancel = Cancel
notes-placeholder = A comment about this text
notes-reply = Reply
notes-reply-placeholder = Write a reply
notes-reply-delete = Delete the reply
notes-replies = { $count ->
    [one] 1 reply
   *[other] { $count } replies
}
notes-more-replies = { $count ->
    [one] 1 earlier reply
   *[other] { $count } earlier replies
}
reader-beside = Show next to the text
reader-detach = Open in its own window
editor-join-lines = Join the lines
reader-insert = Insert the text
reader-insert-page = Insert the page
reader-no-text = This page has no text to insert.
reader-scan = This page is a picture without text.
reader-recognize = Read the text
reader-recognize-files = Presswork gets the files for the text recognition (12 MB)…
reader-recognizing = Presswork reads the text of the page…
reader-recognize-failed = The text recognition did not start. { $reason }
reader-text = Recognized text
reader-text-page = Text of page { $page }
reader-text-doubts = { $count } to check
reader-text-none = Nothing to check
reader-text-printed = The text of this page is not from a text recognition.
reader-text-previous = Previous doubtful word
reader-text-next = Next doubtful word
reader-text-copy = Copy the text of the page
reader-text-words = Nothing
reader-text-change = Change
reader-text-keep = Keep
reader-text-put-back = Undo
reader-text-changed-by = { $name }, { $day }
reader-text-one-line = Select words in one line to change them.
reader-text-old-server = This server cannot keep corrections. Update the server to the newest version.
reader-text-wrong-file = The file scan-fixes.toml has an error. Correct it, then change the word again.
reader-text-dictionary = Add a dictionary…
reader-text-no-dictionary = Presswork has no dictionary for this language. It finds only wrong digits and signs.
reader-copy = Copy
reader-cite-page = Cite this page
reader-cite-quotation = Cite the quotation
reader-contents = Contents of the file
reader-go-back = Back to page { $page }
reader-go-to-page = Go to page { $page }
reader-zoom-in = Zoom in
reader-zoom-out = Zoom out
reader-fit-width = Fit the width
reader-fit-page = Fit the page
reader-previous-match = Previous match
reader-next-match = Next match
reader-open-link = Open the link
reader-copy-link = Copy the address
reader-lift = Lift a table
reader-lift-hint = Draw a frame around the table, with its title and its notes.
reader-lift-failed = The picture of the table was not made. Draw the frame again.
library-add-edition = Add edition…
library-other-edition = Not the standard edition
library-standard = Standard edition
library-make-standard = Make standard
library-translators = Translated by { $names }
library-page-numbers = Page numbers…
library-page-map-title = Page numbers of { $title }
library-page-map-empty = The page numbers come from the PDF file.
library-correction = PDF page { $page } is printed page { $label }
library-correction-page = PDF page
library-correction-start = Printed page
library-style-arabic = 1, 2, 3
library-style-lower-roman = i, ii, iii
library-style-upper-roman = I, II, III
library-correction-add = Add correction
library-correction-remove = Remove
library-page-map-save = Save
library-pages = { $pages ->
    [one] 1 page
   *[other] { $pages } pages
}, { $text } with text
library-page-count = { $pages ->
    [one] 1 page
   *[other] { $pages } pages
}
library-reading = The server reads the text of the pages.
library-recognizing = The server finds the text of the scanned pages with OCR.
library-failed = The server cannot read the text of the file.
library-no-file = No file
library-form-title = Title
library-form-creators = Creators
library-form-creators-example = Tolstoy, Leo; Maude, Louise
library-form-year = Year
library-form-publisher = Publisher
library-form-language = Language
library-form-translators = Translators
library-form-translators-example = Maude, Louise; Maude, Aylmer
library-form-new-work = Add { $file }
library-form-new-edition = New edition of { $title }: { $file }
library-form-key = Citation key
library-form-add = Add
library-form-cancel = Cancel
library-uploading = Presswork uploads the file and reads its pages.
library-too-large = The file is larger than 64 MiB. Select a smaller file.

chat-toggle = Chat
chat-title = Chat · { $organization } · #{ $channel }
chat-empty = No messages yet. Write the first message.
chat-placeholder = Write a message
chat-send = Send
chat-too-long = { $count ->
    [one] The message is too long. Remove 1 character.
   *[other] The message is too long. Remove { $count } characters.
}
chat-new-channel = Name of the channel
chat-add-channel = Add a channel
chat-make-channel = Add
chat-cancel = Cancel
chat-private = Private
chat-members = Members: { $names }
chat-add-member = Add a person
chat-remove-member = Remove a person
chat-leave = Leave
chat-channels = Channels
chat-direct = Direct messages
chat-message-person = Message a person
chat-title-direct = Chat · { $organization } · { $channel }
chat-reply = Reply
chat-replies = { $count ->
    [one] 1 reply
   *[other] { $count } replies
}
chat-thread-title = Thread in #{ $channel }
chat-thread-back = Back to the channel
chat-thread-placeholder = Write a reply
chat-attach = Attach a file
chat-save-file = Save…
chat-file-too-large = The file is larger than 64 MB. Presswork cannot send it.
chat-file-saved = Presswork saved { $name }.
chat-file-not-saved = Presswork cannot save the file: { $reason }

unsaved-title = Save the changes to { $file }?
unsaved-body = If you do not save, the changes are lost.
unsaved-save = Save
unsaved-discard = Do not save
unsaved-cancel = Cancel

workspace-home = Home
workspace-plan = Plan
workspace-research = Research
workspace-write = Write
workspace-translate = Translate
workspace-review = Review
workspace-typeset = Typeset
workspace-publish = Publish

workspace-home-description = This workspace shows your recent projects and the start of your work.
home-open-folder = Open folder…
home-new-project = New project…
home-connect = Connect to a server…
home-scratchpad = Scratchpad
home-search = Search the projects
home-no-match = No project has these words.
home-on-computer = On this computer
home-on-server = { $organization } · { $server }
home-documents = { $count ->
    [one] 1 document
   *[other] { $count } documents
}
home-no-recent = Make a new project, or open a folder that has Typst files. To try Typst without a project, open the Scratchpad.
archive-open = Archive
archive-title = Archive of { $organization }
archive-empty = The archive is empty.
archive-archived = Archived
archive-deleted = Deleted
archive-draft = Draft
archive-archived-by = { $person ->
    [none] Archived on { $date }
   *[other] Archived by { $person }, { $date }
}
archive-deleted-by = { $person ->
    [none] Kept until { $until }.
   *[other] Kept until { $until }. Deleted by { $person }.
}
archive-restore = Restore
archive-close = Close
archive-old-server = This server has an older version of Presswork, without an archive.
archive-move = Move to the archive
archive-moved = “{ $name }” is in the archive.
archive-delete = Delete…
archive-delete-archived = Delete
archive-delete-project = Delete the project “{ $name }”?
archive-delete-package = Delete the package “{ $name }”?
archive-delete-body = It goes away for each person in { $organization }. An administrator can restore it from the archive until { $until }.
archive-delete-draft = Delete the draft of “{ $name }”?
archive-delete-draft-body = The published versions stay. An administrator can restore the draft from the archive until { $until }.
archive-delete-cancel = Cancel
archive-delete-confirm = Delete
archive-to-trash = Move to the trash…
archive-trash-title = Move “{ $name }” to the trash?
archive-trash-body = The folder { $folder } goes to the trash of the system with all its files. You can restore it from there.
archive-trash-confirm = Move to the trash
archive-trash-error = Presswork cannot move “{ $name }” to the trash. The folder stays in its place.
archive-project-gone = The project “{ $name }” is not on the server anymore. For one year after a deletion, an administrator can restore it.
home-pages = { $count ->
    [one] 1 page
   *[other] { $pages } pages
}
home-missing = The folder is not there.
home-remove = Remove from the list
home-rename = Rename
home-project-name = Name of the project
home-opened-today = Opened today
home-opened = Opened { $date }
home-waiting = For you
home-waiting-all = Show all
home-waiting-none = Nothing waits for you.
home-waiting-problem = Your tasks did not load.
home-unread =
    { $count ->
        [one] 1 unread message
       *[other] { $count } unread messages
    }
home-news = New in Presswork
home-news-in = New in { $version }
home-news-close = Close
home-show-all = Show all { $count } projects
home-tasks =
    { $count ->
        [one] { $done } of 1 task
       *[other] { $done } of { $count } tasks
    }
home-no-tasks = No tasks
home-tickets =
    { $count ->
        [one] 1 ticket
       *[other] { $count } tickets
    }
home-no-changes = Not changed yet
home-changed = { $person }, { $time }
home-folder-missing = Presswork cannot find the folder { $folder }. Remove the project from the list or open the folder again.
start-no-project = The file { $file } is not in a Presswork project. Open the folder of its project.
start-missing = Presswork cannot find { $path }.
start-link-not-valid = The link is not a correct Presswork link. Ask your administrator for a new link.
workspace-plan-description = Connect to a server and open a project to see its tasks.
workspace-research-description = Connect to a server and open a project to see its library.
local-chapters = Chapters
local-no-chapters = The document has no headings.
local-before = Before the first chapter
local-page = Page { $page }
local-sources = Sources
local-no-sources = The project has no PDF files and no bibliography.
local-open-project = Open a project to work without a server.
local-book = Book
local-words = Words
local-pages = Pages
local-chapter-count = Chapters
workspace-write-description = This workspace shows the outline, the editor, and the preview of your project.
workspace-translate-description = This workspace shows the source text and its translation side by side.
workspace-review-description = This workspace shows the proofs, the comments, the tickets, and the suggestions.
workspace-typeset-description = This workspace shows the page design tools, the fonts, and the preflight results.
workspace-publish-description = This workspace shows the export profiles, the validation results, and the releases.

status-no-project = No project open
status-not-saved = Not saved
place-computer = On this computer
place-synced = Synced
place-syncing = Syncing
place-offline = Offline
place-refused = Not synced
place-tip-computer = { $name } is only on this computer. Other persons do not see it.
place-tip-share = { $name } is only on this computer. Other persons do not see it. Select to put it on { $server }.
place-tip-synced = { $server } has all changes to { $name }.
place-tip-syncing = Presswork gets the newest version of { $name } from { $server }.
place-tip-offline = Presswork cannot connect to the server and tries again. Your changes to { $name } wait on this computer.
place-tip-refused = { $server } and this Presswork have versions that do not work together. Your changes to { $name } wait on this computer.
place-tip-signed-out = Your session on { $server } ended. Your changes to { $name } wait on this computer until you sign in again.
status-server-none = Not connected
status-server-live = { $server } · { $user }
status-server-connecting = { $server } · Connecting
status-server-offline = { $server } · Offline
status-server-incompatible = { $server } · Not compatible
status-server-signed-out = { $server } · Signed out
status-server-tip-none = You are not connected to a server. Select to connect.
status-server-tip-live = Connected to { $server } as { $user }. Select to open your account.
status-server-tip-connecting = Presswork connects to { $server } as { $user }. Select to open your account.
status-server-tip-offline = Presswork cannot connect to { $server } and tries again. Your changes wait on this computer. Select to open your account.
status-server-tip-older = Connected to { $server } as { $user }. The server has an older version of Presswork. Select to open your account.
status-server-tip-incompatible = { $server } and this Presswork have versions that do not work together. Your changes wait on this computer. Select to open your account.
status-server-tip-signed-out = Your session on { $server } ended. Your changes wait on this computer. Select to sign in again.
server-is-older = { $server } has an older version of Presswork. Some functions do not work until its administrator updates it.
server-too-old = The version of Presswork on { $server } is too old for this Presswork. Your changes wait on this computer until its administrator updates it.
server-app-too-old = This Presswork is too old for { $server }. Your changes wait on this computer until you update Presswork.
server-try-again = Try again
people-title = Follow the view of
people-more = +{ $more }
people-all = { $count } persons have this file open.
people-follow = Follow the view of { $name }.
people-stop-following = Stop the follow mode for { $name }.
people-follows-you = { $name } follows your view.
tickets-toggle = Tickets
tickets-title = Tickets
tickets-add = Add a ticket
tickets-empty = This file has no open tickets.
tickets-placeholder = Problem or question
tickets-send = Send
tickets-cancel = Cancel
tickets-reply-placeholder = Write a reply
tickets-reply = Reply
tickets-resolve = Resolve
tickets-resolved = Resolved
tickets-reopen = Open again
tickets-next-edition = Move to the next edition
tickets-show-resolved = Show the resolved tickets
tickets-detached = The text of this ticket was deleted: “{ $quote }”
tickets-select-text = Select the text for the ticket first.
tickets-click-page = Click a place on the page.
tickets-assignee = Assigned to { $name }
tickets-assign = Assign to
tickets-nobody = Nobody
tickets-elsewhere = In the other files
tickets-mentioned-in = Mentioned in
related-toggle = Related
related-title = Related
related-section = In { $title }
related-start = Before the first heading
related-tickets = Tickets on this text
related-references = Tasks and tickets in comments
related-citations = Citations
related-empty = Nothing in this part relates to tickets, tasks, or sources yet.
related-not-in-library = Not in the library
related-editions = { $count ->
    [one] 1 edition
   *[other] { $count } editions
}
reference-ticket = #{ $number } · Ticket · { $state }
reference-task = #{ $number } · Task · { $state }
reference-page = #{ $number } · Page
reference-open = Open
reference-resolved = Resolved
reference-to-do = To do
reference-in-progress = In progress
reference-done = Done
reference-assigned = Assigned to { $name }
reference-due = Due { $date }
reference-mentioned = Mentioned in { $tickets }
reference-missing = #{ $number } is not a ticket, a task, or a page of this organization.
history-show-text = Text
history-show-pages = Pages
history-pages-working = Presswork compares the pages.
history-pages-same = The pages did not change.
history-pages-engine = Page compare needs the built-in Typst engine and typeset pages of the document.
history-pages-failed = Presswork cannot typeset the text of this revision.
history-pages-count = Different pages: { $count }
history-page = Page { $page }
history-page-added = Page { $page } (new)
history-page-removed = Page { $page } (removed)
history-page-none = No page
history-revision = Revision
history-now = Now
offline-toggle = To send: { $count }
offline-title = Changes to send
offline-send-now = Send now
offline-discard = Discard
offline-waiting = Waits for the connection.
offline-refused = The server refused the change: { $reason }
offline-new-ticket = New ticket on “{ $quote }”
offline-comment = Reply: { $text }
offline-change-ticket = Change of a ticket
offline-new-task = New task: { $title }
offline-change-task = Change of a task
offline-delete-task = Removal of a task
offline-add-item = New checklist item: { $text }
offline-change-item = Change of a checklist item
offline-delete-item = Removal of a checklist item
offline-task-comment = Comment: { $text }
offline-chat-message = Chat message: { $text }
inbox-toggle = Inbox
inbox-title = Inbox
inbox-empty = You have no notifications.
inbox-read-all = Mark all as read
inbox-assigned = { $name } gave a ticket to you
inbox-mentioned = { $name } wrote your name in a ticket
inbox-replied = { $name } wrote a reply
inbox-chat-mentioned = { $name } wrote your name in the chat
inbox-chat-replied = { $name } answered in a thread of the chat
inbox-note-replied = { $name } replied to a note in the library
inbox-note-mentioned = { $name } wrote your name in a note in the library
inbox-proof-commented = { $name } wrote a comment on a proof
inbox-proof-place = { $project } · { $proof }, page { $page }
inbox-task-assigned = { $name } gave a task to you
inbox-task-mentioned = { $name } wrote your name in a task
inbox-task-commented = { $name } wrote a comment on a task
inbox-permission-requested = { $permission ->
    [see_price] { $name } wants to see the price of one copy
    [use_claude] { $name } wants to use Claude
   *[other] { $name } asks for a permission that this version of Presswork does not know
}
inbox-permission-day = { $permission ->
    [see_price] { $name } lets you see the price of one copy for a day
    [use_claude] { $name } lets you use Claude for a day
   *[other] { $name } gave you a permission for a day
}
inbox-permission-week = { $permission ->
    [see_price] { $name } lets you see the price of one copy for a week
    [use_claude] { $name } lets you use Claude for a week
   *[other] { $name } gave you a permission for a week
}
inbox-permission-refused = { $permission ->
    [see_price] { $name } does not let you see the price of one copy
    [use_claude] { $name } does not let you use Claude
   *[other] { $name } refused a permission
}
inbox-allow-day = Allow for a day
inbox-allow-week = Allow for a week
inbox-refuse = Refuse
inbox-answered-day = Allowed for a day.
inbox-answered-week = Allowed for a week.
inbox-answered-refused = Refused.
inbox-project-gone = The project is not on the server, or you cannot see it.

open-folder = Open folder…
open-folder-title = Open a project folder
new-project-title = Select or make a folder for the new project
new-project-heading = New project
new-project-hint-here = Presswork writes the files in { $folder }. The name of the folder is the title.
new-project-hint = Presswork writes the files in a folder that you select. The name of the folder is the title.
new-project-cancel = Cancel
new-project-folder = Select a folder…
new-project-place = Place
new-project-computer = On this computer
new-project-name = Name
new-project-tasks = Tasks
new-project-no-tasks = No tasks
new-project-tasks-missing = The project is on the server, but its tasks are not. Open Plan and add them from a template.
new-project-hint-server = Presswork makes the project on the server. All persons of the organization can open it.
new-project-make = Make project
new-project-busy = Wait…
share-heading = Put the project on the server
share-hint = Presswork copies the files to a new project on the server and opens it. All persons of the organization can open it. The folder on this computer stays, but later changes do not go into it.
share-put = Put on the server
share-refused = These files did not go to the server: { $files }. Add them again with Add files…
template-empty = Empty
template-empty-description = One file with a heading.
template-book = Book
template-book-description = A5 pages, a title page, a table of contents, and one file for each chapter.
template-article = Article
template-article-description = A4 pages, an abstract, numbered sections, and a list of works.
template-report = Report
template-report-description = A4 pages, a title page, a table of contents, and a numbered table.

project-error-no-manifest = { $folder } is not a Presswork project. A project folder contains a presswork.toml file.
project-error-no-typst = This folder has no Typst files. Use New project to start a project in it.
project-adopt = This folder has Typst files but no presswork.toml. Presswork can add the file with { $main } as the main file.
project-adopt-button = Make it a project
crash-notice = Presswork stopped because of an error the last time. A support bundle helps to find the cause.
crash-support-bundle = Make a support bundle
recovery-notice = Presswork stopped before you saved { $files }. The unsaved text is back. Save it to keep it.
recovery-use-saved = Use the saved files
recovery-delete-question = This deletes the unsaved text of { $files }. You cannot undo it.
recovery-delete = Delete the unsaved text
update-available = Presswork { $version } is available.
update-open-page = Open the release page
project-error-invalid-manifest = Presswork cannot open { $folder }. Its presswork.toml file is not correct: { $problem }
project-error-main-outside = The main file must be in the project folder.
project-error-main-missing = The main file { $file } does not exist.
project-error-read = Presswork cannot read { $file }: { $reason }.
project-error-not-text = { $file } is not UTF-8 text. Save it as UTF-8 in a different editor, then open { $folder } again.
project-open-manifest = Open presswork.toml
project-make-here = Make a project in it
save-error = Presswork cannot save { $file }.
save-error-full = Presswork cannot save { $file }. The disk is full.
save-error-refused = Presswork cannot save { $file }. You do not have the right to change this file.
save-error-other = Presswork cannot save { $file }: { $reason }
outside-files-changed = Another program changed { $files }. Your text is not saved now. To replace the text on the disk with your text, save it. Presswork keeps the text of the other program as an earlier version.
outside-file-gone = Another program removed { $file } or gave it a different name. Your text is not saved now. To write the file again, save it.
outside-use-disk = Use the text on the disk

busy-computer = Other programs keep your computer busy. Your projects and the tools can be slower.
busy-hide = Do not show this again
suggestions-moved = The suggestions of { $file } do not agree with the file, because the file changed outside Presswork. Presswork moved them to { $path }.
suggestions-read-error = Presswork cannot read the suggestions of { $file }. { $error }
suggest-toggle = Suggest
suggest-toggle-tip = Record your changes as suggestions ({ $shortcut })
suggestion-accept = Accept the suggestion
suggestion-reject = Reject the suggestion
suggestion-accept-all = Accept all suggestions
suggestion-reject-all = Reject all suggestions
suggestion-accept-detail = Presswork keeps the inserted text and removes the deleted text.
suggestion-reject-detail = Presswork removes the inserted text and keeps the deleted text.
suggestion-insertion-tip = Insertion from { $author } · { $time }
suggestion-deletion-tip = Deletion from { $author } · { $time }
suggestion-unknown-author = an unknown author
status-position = Line { $line }, column { $column }
status-words = { $count ->
    [one] { $words } word
   *[other] { $words } words
}
status-words-selected = { $selected } of { $words } words
status-compiled = Compiled in { $milliseconds } ms
status-not-compiled = { $count ->
    [one] Not compiled: 1 error
   *[other] Not compiled: { $count } errors
}
status-compile-runs = Typst compiles the text…
status-compile-slow = Typst needs a long time for the text
status-compile-slow-note = The preview shows the earlier text. This compilation is much slower than usual. Examine your last changes for a loop that does not end. Presswork starts a new compilation after your next change.

preview-empty = The preview shows the pages after the first compilation.
preview-error = Line { $line }: { $message }
preview-error-in-file = { $file }, line { $line }: { $message }
preview-error-without-line = { $message }
preview-old-pages = The pages are from the last correct text.
preview-page-list = Show the page list
preview-spreads = Two pages side by side
preview-guides = Show the guides
preview-problem-marks = Show the layout problems
preview-smaller = Smaller
preview-larger = Larger
preview-fit-width = Fit the width
preview-detach = Open the preview in its own window
preview-attach = Put the preview back beside the text
preview-menu-source = Go to the text
preview-menu-comment = Comment here
preview-menu-lock = Lock this page
preview-menu-unlock = Unlock this page
preview-needs-typst = This project needs Typst { $pin }, which is not installed.
preview-invalid-pin = The Typst pin in presswork.toml is not valid. Correct the pin to see the preview.
preview-program-error = Presswork cannot run the Typst program. { $error }
preview-jump-other-file = The text is in the file { $file }. Open the project to edit it.
preview-jump-needs-engine = A click on the pages goes to the text only with the built-in Typst engine. This project uses a different Typst version.
definition-other-file = The definition is in the file { $file }. Open the project to edit it.
definition-in-library = { $name } is part of the Typst library.
definition-in-python = { $name } is part of Python or of an installed package.
definition-local-package = { $package } is not on this computer.
window-title = { $file } · { $name } – Presswork
preview-window-title = Preview · { $name }
preview-window-title-scratch = Preview

label-kind-heading = Heading
label-kind-figure = Figure
label-kind-table = Table
label-kind-code = Code
label-kind-equation = Equation
label-kind-other = Labeled element
completion-label-page = { $kind }, page { $page }
completion-label-text = { $place }: { $text }

find-placeholder = Find
replace-placeholder = Replace
find-count = { $current } of { $total }
find-total = { $total ->
    [one] 1 result
   *[other] { $total } results
}
find-none = No results
find-invalid = Invalid pattern
find-match-case = Match case
find-whole-word = Whole word
find-pattern = Regular expression
find-previous = Previous result (Shift+Enter)
find-next = Next result (Enter)
find-close = Close (Escape)
find-toggle-replace = Show or hide Replace
replace-one = Replace
replace-all = Replace all

files-title = Files
tool-needs-server = This tool window needs a document on a server.
files-toggle = Files
files-open = Open
files-new = New file
files-add = Add files…
files-add-title = Add files to the project
files-name-placeholder = Path, for example chapters/two.typ
files-rename = Rename
files-delete = Delete
files-delete-title = Delete { $file }?
files-delete-body = Presswork moves the file to the trash of the system. You can restore it from there.
files-delete-body-shared = The file goes away for each person in the project.
files-delete-confirm = Delete
files-cancel = Cancel
files-path-invalid = Presswork cannot use { $file } as a file name. Use a path in the project folder, for example chapters/two.typ.
files-exists = A file with the name { $file } is already in the project.
files-make-error = Presswork cannot make { $file }.
files-read-error = Presswork cannot read { $file }.
files-not-text = { $file } is not text in UTF-8, so the editor cannot show it. Save it as UTF-8 in a different program.
files-from-library = Presswork makes { $file } from the library of the organization. Change the works in Research.
files-only-on-server = { $file } is a file on the server and not a shared text. You can read it here, but you cannot change it.
files-rename-error = Presswork cannot rename { $file }.
files-paths-changed = Presswork changed the paths in { $count ->
    [one] 1 file
   *[other] { $count } files
}.
files-delete-error = Presswork cannot move { $file } to the trash. The file stays in the project.

pane-preview = Preview
pane-preview-of = Preview of { $file }
pane-source = Source
pane-docs = Docs
pane-packages = Packages
pane-history = History
history-placeholder = Describe this revision, for example "First proofs".
history-save = Save revision
history-empty = This project has no revisions. Save the first revision.
history-changes = Changes since { $message }
history-no-changes = The document has no changes since this revision.
history-counts = { $added ->
    [one] 1 line added
   *[other] { $added } lines added
}, { $removed ->
    [one] 1 line removed
   *[other] { $removed } lines removed
}
history-back = Back
history-edits = Edit history
history-edits-empty = The document has no stored edits.
history-step = Step { $step } of { $count }
history-earlier = Earlier
history-later = Later
history-restore = Restore this text as suggestions
history-step-no-changes = This step changed no lines.
versions-empty = This file has no earlier versions. Presswork keeps the first one when you change the text.
versions-of = Versions of { $file } on this computer
versions-more-words = { $count ->
    [one] 1 word more than now
   *[other] { $count } words more than now
}
versions-fewer-words = { $count ->
    [one] 1 word fewer than now
   *[other] { $count } words fewer than now
}
versions-changes = Changes since { $time }
versions-no-changes = The text has no changes since this version.
versions-unreadable = Presswork cannot read this version.
pane-preview-in-window = The preview is in its own window.

packages-search = Search the Typst packages
packages-unavailable = The list of packages is not available.
packages-failed = Presswork cannot get the list of packages: { $error }
packages-retry = Try again
packages-count = { $found } of { $total }
packages-more = The list shows the first { $shown }. Type more words to find a package.
packages-authors = Authors
packages-license = License
packages-compiler = Typst
packages-compiler-version = { $version } or later
packages-versions = Versions
packages-tested = Test
packages-works = Works in Typst { $typst }
packages-other-pages = Works in Typst { $typst }. Some pages are different from the official Typst.
packages-fails = Does not work in Typst { $typst }
packages-not-tested = Not tested in Typst { $typst }
packages-insert = Insert import
packages-copy = Copy import
packages-repository = Repository
packages-own = Your packages
packages-add-folder = Add a package folder
packages-remove-folder = Remove from the list
packages-folder-broken = This folder is not a package now: { $error }
packages-not-a-package = { $folder } is not a Typst package: { $error }
packages-folders-not-saved = Presswork cannot save your package folders: { $error }
packages-readme-missing = The package has no README file.
packages-readme-failed = Presswork cannot get the README: { $error }
packages-team-failed = Presswork cannot get the packages of the team: { $error }
packages-publish = Publish to { $team }
packages-team-none = No packages.
packages-team-has-version = { $team } has this version.
packages-version-taken = The team had this version before with different files. Give the package a new version number in typst.toml.
packages-published = Published
packages-published-by = { $date } by { $name }
packages-delete = Delete this version
packages-keep = Keep the package
packages-confirm-delete = Delete version { $version } for the team
packages-edit = Edit
packages-use = Use in this book
packages-draft = There is a draft of the next version.
packages-delete-draft = Delete the draft…
packages-git = Packages from Git
packages-add-git = Add a package from Git
packages-git-address = Address of the repository
packages-git-example = https://example.org/press/letterhead
packages-git-add = Add
packages-git-get = Download
packages-git-newest = Get the newest version
packages-git-runs = Presswork gets the package.
packages-git-remove = Remove from the project
packages-git-no-project = The project file names the packages from Git. Open a project first.
git-package-asks = This project uses { $packages } from { $places }.
git-package-get = Download
git-package-failed = Presswork did not get { $packages } from { $places }. { $problem }
git-package-unsaved = Save presswork.toml first. Presswork writes the package into this file.
git-package-not-written = Presswork cannot write the package into presswork.toml: { $error }
git-not-installed = Git is not on this computer. Install it, then try again.
git-no-access = The repository does not exist, or it is private and Git cannot sign in to it.
git-too-slow = The repository did not answer in time.
git-refused = Git reports: { $error }.
git-no-versions = The repository has no tag with a version, for example v1.0.0.
git-no-version = The repository has no version { $version }. Its newest version is { $newest }.
git-other-package = The tag { $tag } has the package { $name } { $version }.
git-not-a-package = The repository is not a Typst package: { $error }.
git-not-saved = Presswork cannot save the package: { $error }.
git-no-answer = The download stopped before its end.
git-address-protocol = The address must start with https:// or ssh://.
git-address-form = This is not the address of a repository.
git-address-password = Remove the name and the password from the address. Git asks for them when you use it.
package-no-manifest = The folder has no typst.toml file.
package-manifest = The typst.toml file is not correct: { $detail }
package-name = “{ $detail }” is not a correct package name. Use lowercase letters, digits, and hyphens.
package-version = “{ $detail }” is not a correct version. Use three numbers, for example 1.0.0.
package-no-entrypoint = typst.toml names the file { $detail } as the start of the package, but the file is not there.
package-exclude = The exclude list in typst.toml has an error: { $detail }
package-too-large = The package is too large. The limits are 10,000 files and 256 MB.
package-not-read = Presswork cannot read the package: { $detail }

draft-title = Draft of “{ $package }”
draft-version = Version
draft-publish = Publish
draft-publishing = Publishing…
draft-published = { $package } { $version } is published.
draft-try = Preview in a book…
draft-about = Each book keeps its version of the package until a person changes it.
draft-about-member = An administrator publishes the draft as the next version.
draft-newer = Version { $version } was published without the changes in this draft. The draft does not have the changes of that version.
draft-other-name = typst.toml has a different package name. This draft can only publish “{ $detail }”.
draft-old-server = This server has an older version of Presswork, without drafts.
draft-wait = The texts of the project still come from the server. Try again when they are here.
draft-books-title = Preview “{ $package }” in a book
draft-books-none = There is no book to show.
draft-books-here = This computer
draft-books-cancel = Cancel
draft-in-book = This book uses the draft of “{ $package }”.
draft-stop = Stop
draft-no-export = The pages use a draft. Click Stop in the notice about the draft, then export.
draft-new-version = { $package } { $version } is published. This book uses { $used }.
draft-use-version = Use the new version
draft-version-used = The book uses { $package } { $version } now.

docs-title = Typst documentation
docs-intro = This is the reference of Typst { $version }, the version in Presswork. Select a page, or search for a function or a type.
docs-search = Search the documentation
docs-back = Back
docs-forward = Forward
docs-contents = Contents
docs-none = No page agrees with the search.
docs-kind-function = Function
docs-kind-type = Type
docs-kind-module = Module
docs-parameters = Parameters
docs-members = Definitions
docs-returns = Returns { $types }
docs-default = Default: { $value }
docs-required = Required
docs-positional = Positional
docs-variadic = Variadic
docs-settable = Settable
docs-category-foundations = Foundations
docs-category-model = Model
docs-category-text = Text
docs-category-math = Math
docs-category-symbols = Symbols
docs-category-layout = Layout
docs-category-visualize = Visualize
docs-category-introspection = Introspection
docs-category-data-loading = Data loading
docs-category-pdf = PDF
docs-category-html = HTML
docs-category-svg = SVG
docs-category-png = PNG
docs-category-bundle = Bundle

menu-focus = Focus mode
focus-leave = Push { $shortcut } to leave focus mode.
menu-rename-label = Rename the label…
menu-format = Format the file
menu-lock-pages = Lock pages…
menu-correction = Add to the next edition
lock-title = Lock pages
lock-note = Lock the pages that are correct. If an edit changes a locked page, the edit stays, and a notice shows the page.
lock-hint = Type page numbers, for example 1-48, 52.
lock-not-valid = Type page numbers from { $first } to { $last }, for example 1-48, 52.
lock-lock = Lock
lock-unlock = Unlock
lock-close = Close
lock-none = No page is locked.
lock-pages = Locked: { $pages }
lock-changed = { $count ->
    [one] Page { $pages } is locked, and it changed.
   *[other] Pages { $pages } are locked, and they changed.
}
lock-edited = { $count ->
    [one] The last edit changed page { $pages }.
   *[other] The last edit changed pages { $pages }.
}
lock-notice = { $count ->
    [one] The locked page { $pages } changed.
   *[other] The locked pages { $pages } changed.
}
lock-renew = Lock them as they are now
lock-undo = Undo the edit
lock-show = Show the page
gap-figure = { $name }
gap-figure-without-name = The next figure
gap-heading = The heading “{ $name }”
gap-table = The next table
gap-equation = The next equation
gap-list = The next list
gap-code = The next code block
gap-other = The next block
gap-block = { $next } needs { $need } mm, and { $left } mm are free.
gap-block-with-heading = { $next } and the heading “{ $heading }” must be on the same page. They need { $need } mm, and { $left } mm are free.
gap-block-unknown = { $next } does not fit. { $left } mm are free.
gap-rest = { $next } continues on the next page, because its next part does not fit. { $left } mm are free.
gap-line = The next line needs { $need } mm, and { $left } mm are free.
gap-lines = The next lines must stay together. They need { $need } mm, and { $left } mm are free.
gap-lines-with-heading = The heading “{ $heading }” must be on the same page as the text after it. They need { $need } mm, and { $left } mm are free.
gap-footnote = The next line has a footnote, and the line and the footnote do not fit together. { $left } mm are free.
gap-floats = The figures before this place must come first, and they do not fit. The source has a flush here.
gap-column-break = The source has a column break here.
gap-page-break = The next page starts because of a page break. The break can also come from the template, for example before a chapter.
gap-document-end = This is the end of the document.
gap-show = Show it in the source
lock-needs-project = To lock pages, open a project that has pages in the preview.
format-other-file = Presswork can format only Typst files and Python files.
format-error = Presswork cannot format a file with a syntax error. Correct the error first.
format-same = The file already has the standard format.
format-suggestions = Presswork cannot format a file with suggestions. Accept or reject them, and stop suggestion mode first.
menu-cover = Cover of the book…

book-details-open = Book details…
book-details-title = Details of the book
book-details-hint = E-books, the cover, and shops use these details. Presswork writes them to presswork.toml.
book-details-publisher = Publisher
book-details-isbn = ISBN of the printed book
book-details-isbn-hint = The barcode on the cover uses this number.
book-details-ebook-isbn = ISBN of the e-book
book-details-ebook-isbn-hint = Most shops need a different number for the e-book.
book-details-published = Date of publication
book-details-published-hint = A year, a month, or a day.
book-details-subjects = Subjects
book-details-subjects-hint = Put a comma between two subjects.
book-details-description = Description
book-details-description-hint = Shops show this text next to the book.
book-details-rights = Rights
book-details-problem-isbn = This ISBN is not correct. Compare its 13 digits.
book-details-problem-same = The e-book needs its own number. Use a different ISBN.
book-details-problem-date = Write the date as 2027, { $month }, or { $day }.
book-details-shops = For shops
book-details-subtitle = Subtitle
book-details-persons = Persons
book-details-persons-hint = One person in each line. For a person who is not an author, put the role first, for example “editor: Ann Field”.
book-details-thema = Thema codes
book-details-thema-hint = The subject codes for shops in most countries. Put a comma between two codes.
book-details-bisac = BISAC codes
book-details-bisac-hint = The subject codes for shops in the United States and Canada.
book-details-prices = Price of the printed book
book-details-prices-hint = An amount and a currency code for each country.
book-details-ebook-prices = Price of the e-book
book-details-problem-thema = A code has capital letters and digits.
book-details-problem-bisac = A code has three letters and six digits.
book-details-problem-price = Write each price as 24.00 EUR or 26.00 USD.
book-details-problem-role = The roles are author, editor, translator, illustrator, photographer, foreword, introduction, and afterword.
book-details-failed = Presswork cannot write the details. { $error }
book-details-needs-project = Open a project first. The details of the book are in its presswork.toml.
book-details-take = Take a number
book-details-none-free = The organization has no free ISBN.
book-details-cancel = Cancel
book-details-save = Save

cover-dialog-title = Cover of the book
cover-dialog-hint = Presswork writes these values into { $file }. For a different design, change that file in the editor.
cover-title = Title
cover-subtitle = Subtitle
cover-author = Author
cover-blurb = Text on the back
cover-blurb-hint = The text can have Typst markup.
cover-isbn = ISBN
cover-isbn-hint = The back gets a barcode with this number.
cover-price = Price code
cover-price-hint = For North America. 51999 is 19.99 US dollars.
cover-width = Page width
cover-height = Page height
cover-bleed = Bleed
cover-paper = Paper
cover-paper-own = Different paper
cover-paper-kdp-white = Amazon KDP, white
cover-paper-kdp-cream = Amazon KDP, cream
cover-paper-kdp-color = Amazon KDP, premium color
cover-paper-lulu = Lulu, paperback
cover-paper-ingram-white-50 = IngramSpark, white 50 lb
cover-paper-ingram-white-70 = IngramSpark, white 70 lb
cover-paper-ingram-creme = IngramSpark, creme
cover-paper-ingram-groundwood = IngramSpark, groundwood
cover-paper-ingram-color-50 = IngramSpark, standard color 50 lb
cover-paper-ingram-color-70 = IngramSpark, standard color 70 lb
cover-paper-ingram-premium = IngramSpark, premium color
cover-paper-ingram-ultra = IngramSpark, ultra premium color
cover-paper-pages = IngramSpark does not print a book with this number of pages on this paper. Select a different paper.
cover-sheet = Sheet thickness
cover-sheet-hint = Ask the printer. One sheet has two pages.
cover-extra = Extra width
cover-extra-hint = Some printers add this width to each spine for the cover itself.
cover-colors = Colors
cover-colors-own = Colors of the file
cover-colors-blue = Blue
cover-colors-green = Green
cover-colors-red = Red
cover-colors-yellow = Yellow
cover-colors-black = Black
cover-colors-white = White
cover-problem-title = The cover needs a title.
cover-problem-blurb = A bracket or a mark in this text has no partner.
cover-problem-isbn = This ISBN is not correct. Compare its 13 digits.
cover-problem-price = The price code has five digits.
cover-problem-length = Use 3mm or 0.125in.
cover-problem-file = The cover file has an error. Close this dialog and correct the file in the editor.
cover-spine = The spine is { $width } mm wide.
cover-pages = The book has { $pages ->
    [one] 1 page
   *[other] { $pages } pages
}. Each export measures the spine again.
cover-cancel = Cancel
cover-save = Save
cover-profile-name = Cover
cover-needs-project = Open a project first. The cover is a file of the project.
cover-file-taken = The dialog cannot read the file cover.typ of the project. Change the cover in the editor. For a new cover, rename that file, then open the dialog again.
rename-title = Rename the label { $name }
rename-places = Places: { $places }. Files: { $files }.
rename-not-valid = Use only letters, digits, and the characters - _ : and .
rename-end = Do not put : or . at the end.
rename-taken = The document already has the label { $name }.
rename-save = Rename
rename-cancel = Cancel
rename-needs-label = Put the cursor on a label, for example <paper>, or on a reference to it.
rename-citation = { $name } is a citation key. Change it in the library or in the bibliography file.
corrections-title = Next edition
corrections-add = Add a correction
corrections-empty = Add a mistake that you find in the printed book. It stays here until the next edition.
corrections-for-reprint = For a reprint
corrections-for-new-edition = For a new edition
corrections-reprint = Reprint
corrections-new-edition = New edition
corrections-to-reprint = Move to the reprint
corrections-to-new-edition = Move to the new edition
corrections-page = p. { $page }
corrections-page-label = Page
corrections-words-label = Words in the book
corrections-text-label = Correction
corrections-save = Add
corrections-save-change = Save
corrections-cancel = Cancel
corrections-edit = Edit
corrections-delete = Delete
corrections-done = Mark as corrected
corrections-not-done = Mark as not corrected
corrections-hide-done = Hide the corrected ones
corrections-added = { $name }, { $day }
corrections-wrong = Line { $line } of next-edition.toml is not correct, so the list cannot show.
corrections-open-file = Open the file
corrections-copied = The comment is now in the list for the next edition.
corrections-needs-project = Open a project first. The list for the next edition is a file of the project.

errata-open = Errata sheet
errata-title = Errata
errata-of-book = Errata: { $book }
errata-words = In the book
errata-language = en
errata-line = { $place ->
    [page] Page { $page }: { $text }
    [words] “{ $words }”: { $text }
   *[both] Page { $page }, “{ $words }”: { $text }
}
errata-copy = Copy
errata-save = Save PDF…
errata-close = Close
errata-saved = The errata sheet is in { $file }.
errata-failed = Presswork cannot save the errata sheet: { $reason }

index-title = Book index
index-toggle = Book index
menu-index = Mark for the book index
index-mark = Mark the selected words
index-print = Put the index at the end of the document
index-empty = Select words in the text, then mark them for the book index. Presswork puts a mark in the source, and the index shows the page.
index-see = see { $terms }
index-rename = Change the name of the term
index-needs-project = Open a project first. The book index is a file of the project.
index-needs-words = Select the words for the index first.
index-file-taken = The project has a different file with the name index.typ. Rename that file, then mark the words again.
index-needs-engine = The book index is available only with the built-in Typst engine.
outline-title = Structure
outline-toggle = Structure
outline-empty = The document has no headings and no figures.
outline-errors = The structure shows when the document has no errors.
outline-needs-engine = The structure is available only with the built-in Typst engine.
outline-figure = Figure
outline-table = Table
outline-listing = Listing
outline-equation = Equation

proofs-title = Proof links
proofs-title-of = Proof links of { $project }
proofs-note = A proof link shows the typeset pages in a web browser. The reader does not need Presswork or an account, and can comment on each page.
proofs-name = Name of the proof
proofs-open-for = Open for
proofs-days = { $count } days
proofs-make = Make a link
proofs-sending = Presswork sends the pages to the server.
proofs-no-pages = The document has errors. Correct the errors, then make the link again.
proofs-render-failed = Presswork cannot make the images of the pages. Make the link again.
proofs-old-server = This server cannot make proof links. Update the server to the newest version.
proofs-link-ready = The link is ready. Copy it now, because Presswork does not show it again. Each person with the link can read the pages.
proofs-copy = Copy the link
proofs-empty = This project has no proof links.
proofs-open = { $person } · { $pages ->
    [one] { $pages } page
   *[other] { $pages } pages
} · Open until { $date }
proofs-closed = { $person } · { $pages ->
    [one] { $pages } page
   *[other] { $pages } pages
} · Closed
proofs-comments = { $count ->
    [one] { $count } comment
   *[other] { $count } comments
}
proofs-close = Close the link
proofs-close-confirm = Close the link and delete its pages
proofs-page = Page { $page }

readiness-title = Before you publish
readiness-none = The checks found no problems.
readiness-errors = { $count ->
    [one] 1 error stops the export
   *[other] { $count } errors stop the export
}
readiness-print = { $count ->
    [one] 1 problem for the export profiles
   *[other] { $count } problems for the export profiles
}
readiness-more = { $count ->
    [one] 1 more problem
   *[other] { $count } more problems
}
readiness-fewer = Show fewer problems
readiness-all-pages = All pages
readiness-pages = { $count ->
    [one] 1 page
   *[other] { $count } pages
}
readiness-layout = { $count ->
    [one] 1 problem in the layout
   *[other] { $count } problems in the layout
}
readiness-words = { $count ->
    [one] 1 place to check for spelling and house style
   *[other] { $count } places to check for spelling and house style
}
readiness-source = { $count ->
    [one] 1 problem in the Typst source
   *[other] { $count } problems in the Typst source
}
readiness-tests = { $count ->
    [one] 1 Python test failed
   *[other] { $count } Python tests failed
}
readiness-quotations = { $count ->
    [one] 1 quotation does not agree with its source
   *[other] { $count } quotations do not agree with their sources
}
readiness-tickets = { $count ->
    [one] 1 ticket is open
   *[other] { $count } tickets are open
}
readiness-isbn = The book has a cover and no ISBN
readiness-cover = The book has an ISBN and no cover

price-title = Price of one copy
price-paperback = Paperback
price-hardcover = Hardcover
price-black = Black and white
price-standard-color = Standard color
price-premium-color = Premium color
price-us-dollar = US dollar
price-euro = Euro
price-pound-sterling = Pound sterling
price-canadian-dollar = Canadian dollar
price-australian-dollar = Australian dollar
price-no-kind = Not in this color and binding
price-no-size = Not in this page size
price-few-pages = { $limit } pages or more
price-many-pages = { $limit } pages or fewer
price-no-currency = Not in this currency
price-no-pages = The prices need the pages of the book.
price-needs-engine = The prices are available only with the built-in Typst engine.
price-basis = { $pages } pages, { $width } × { $height } mm. Without shipping and tax. Rates of { $date }.
price-until = You can see the price until { $time }.
price-locked = Only administrators see the price. You can ask for it.
price-reason = Reason (optional)
price-ask = Ask an administrator
price-asked = An administrator has your request. The answer comes to your inbox.
price-old-server = Only administrators see the price. This server is too old for a request.

publish-title = Export
publish-problems-above = { $count ->
    [one] 1 problem
   *[other] { $count } problems
}
publish-program-note = Typst { $version } does the export for this project. Presswork does not do the preflight checks with this version.
publish-no-project = Open a project to export it.
publish-export = Export
publish-exporting = Exporting…
publish-exported = { $count ->
    [one] Presswork wrote { $file } and the build report { $report }.
   *[other] Presswork wrote { $count } files in { $folder } and the build report { $report }.
}
publish-project-folder = the project folder
publish-needs-engine = Presswork cannot export this project, because the Typst version of the project is not installed. Install that version, then export again.
publish-no-pages = The document has errors. Correct the errors, then export again.
publish-changed-pages = { $count ->
    [one] Page { $pages } changed after the last complete export.
   *[other] Pages { $pages } changed after the last complete export.
}
publish-export-changed = Export only these pages
publish-no-changes = No page changed after the last complete export.
publish-stopped = The export stopped before the end. Export again.
publish-outside = The file { $path } is outside the project folder. Presswork writes export files only in the project folder.
publish-failed = Presswork cannot export the document. { $error }
publish-write-failed = Presswork cannot write { $path }. { $error }
publish-check-offer = { $program } can check if this file agrees with { $standards }. The download has { $size } MB.
publish-check-download = Download and check
publish-check-loading = Download of { $program }: { $percent }%
publish-check-running = { $program } checks the file…
publish-check-agrees = { $program } { $version } checked the file. It agrees with { $standards }.
publish-check-faults = { $program } { $version } checked the file. It does not agree with { $standards }.
publish-check-missing = The file does not say that it is { $standards }.
publish-check-fault = { $count ->
    [0] { $message } ({ $rule })
    [one] Page { $pages }: { $message } ({ $rule })
   *[other] Pages { $pages }: { $message } ({ $rule })
}
publish-check-fault-place = { $place }: { $message } ({ $rule })
publish-check-more = { $count ->
    [one] The build report has 1 more problem.
   *[other] The build report has { $count } more problems.
}
publish-check-failed = { $program } did not check the file. { $error }
publish-check-again = Check again
publish-check-epub = EPUB 3
publish-format-pdf = PDF
publish-format-png = PNG, { $ppi } ppi
publish-format-svg = SVG
publish-format-epub = EPUB
publish-add = Add profile
publish-export-all = Export all
publish-open = Open
publish-show = Show in folder
publish-open-failed = The system did not open { $file }.
publish-cover = Cover…
publish-edit = Edit
publish-remove = Remove
publish-keep = Keep
publish-confirm-remove = Remove { $profile }
publish-profiles-unsaved = presswork.toml has changes that you did not save. Save the file in the Write workspace, then change the profiles.
publish-profiles-changed = The profiles in presswork.toml were different. The list shows them now. Make your change again.
publish-profiles-failed = Presswork cannot write the profiles. { $error }

export-form-add-title = Add an export profile
export-form-edit-title = Edit the export profile
export-form-cancel = Cancel
export-form-save = Save
export-form-name = Name
export-form-name-hint = For example print or screen. The build report has this name.
export-form-no-name = Write a name for the profile.
export-form-name-used = A different profile has this name. Write a different name.
export-form-format = Format
export-form-format-pdf = PDF, one file
export-form-format-png = PNG, one image for each page
export-form-format-svg = SVG, one drawing for each page
export-form-format-epub = EPUB, for e-book readers
export-form-main = Document
export-form-main-hint = For example cover.typ. Empty: the main file.
export-form-main-problem = The document must be in the project folder.
export-form-cover = Cover image
export-form-cover-hint = An image file in the project folder, or cover.typ for the front of the print cover. Empty: no cover.
export-form-cover-problem = The cover image must be in the project folder.
export-form-output = File
export-form-output-hint = Empty: the file goes next to the main file.
export-form-output-pages-hint = {"{p}"} is the page number. {"{0p}"} has zeros at the start.
export-form-output-outside = This path is outside the project folder. Write a path in the project folder.
export-form-output-name = This is not a correct file name. Do not use < > : " | ? * and end with a name.
export-form-output-extension = The name of the file must end with .{ $extension }.
export-form-output-shared = The profile { $profile } writes this file too. Each export replaces the file of the other profile.
export-form-ppi = Resolution
export-form-ppi-hint = In pixels for each inch. Usual: 144 for the screen, 300 for print.
export-form-ppi-problem = Write a whole number from 1 to 65535.
export-form-printer = Print standard
export-form-printer-on = Make a file for a printer (PDF/X-4)
export-form-printer-hint = Use this if your printer asks for PDF/X. The file has no links.
export-form-icc = ICC profile
export-form-icc-hint = Get this file from your printer. Put it in the project folder.
export-form-icc-missing = PDF/X-4 needs the ICC profile of your printer.
export-form-icc-problem = The ICC profile must be in the project folder.
export-form-archive = Archive standard
export-form-archive-none = No archive standard
export-form-archive-hint = PDF/A files stay readable for a long time. PDF/A-2b is the usual choice, if your printer or library asks for PDF/A.
export-form-accessible = Accessibility
export-form-accessible-on = Make a file for screen readers (PDF/UA-1)
export-form-accessible-hint = Each image must have an alternative text.
export-form-version = PDF version
export-form-version-any = Automatic
export-form-standards-problem = These PDF standards do not agree. Select a different standard or a different PDF version.
export-form-standards-dropped = Presswork does not know these PDF standards: { $standards }. Save removes them.
export-form-checks = Checks before the export
export-form-checks-hint = Presswork shows a warning for each page, image, or color that is different. An empty field makes no check.
export-form-page-size = Trim size
export-form-page-size-hint = After the cut, for example 148mm x 210mm or 6in x 9in.
export-form-bleed = Bleed
export-form-bleed-hint = The smallest bleed on each side of each page. Empty: no check.
export-form-safe-margin = Safety margin
export-form-safe-margin-hint = The smallest distance from text to the edge. Empty: no check.
export-form-ink = Ink limit
export-form-ink-hint = In percent. Many printers permit 240. Empty: no check.
export-form-ink-problem = Write a number between 100 and 400.
export-form-bleed-problem = Use 3mm or 0.125in.
export-form-page-size-problem = Use 148mm x 210mm.
export-form-image-ppi = Lowest image resolution
export-form-image-ppi-hint = In pixels for each inch. Printers usually ask for 300.
export-form-colors = Permitted colors
export-form-colors-any = All colors
export-form-colors-cmyk = CMYK, gray, and spot colors
export-form-colors-gray = Gray only
typeset-title = Typesetting QA
typeset-empty = Presswork found no problems in the layout.
typeset-needs-engine = The QA report is available only with the built-in Typst engine.
typeset-margins = Text in the margins
typeset-widows = Last lines alone on a page
typeset-orphans = First lines alone on a page
typeset-short-lines = Short last lines
typeset-hyphens = Hyphens in sequence
typeset-loose-lines = Wide word spaces
typeset-grid = Lines off the baseline grid
typeset-other = Other problems
typeset-page = Page { $page }
typeset-measure-page = { $measure } · page { $page }
typeset-characters = { $count ->
    [one] 1 character
   *[other] { $count } characters
}
typeset-lines = { $count } lines
typeset-show = Show on the page
typeset-source = Show the source in the Write workspace
typeset-repair = Try other letterspacings for this paragraph
typeset-room-after-italics = Add room after italic letters
typeset-setting-error = Presswork cannot write the setting. { $error }
repair-starts = Presswork prepares the versions…
repair-tries = Presswork tries version { $number } of { $count }…
repair-before = As it is now
repair-normal = Normal letterspacing
repair-change = Letterspacing { $change }
repair-pages = { $count ->
    [one] Only page { $page } changes
   *[other] { $count } pages change, from page { $page }
}
repair-none = No letterspacing from −1% to +1% corrects this paragraph without a new problem. Change some words.
repair-no-source = The text of this paragraph comes from code, so Presswork cannot change it.
repair-use = Use this version
repair-cancel = Cancel
repair-close = Close
picture-text-changed = The text of the picture changed, so the picture keeps its size. Try again.
repair-text-changed = The text changed, so Presswork did not use the new letterspacing. Try again.
typeset-count = { $count ->
    [one] 1 problem in the layout
   *[other] { $count } problems in the layout
}

problem-on-page = Page { $page }: { $problem }
problem-in-profile = Export profile “{ $profile }”: { $problem }
problem-resolution = The image has { $ppi } ppi. The profile needs { $minimum } ppi.
problem-alt = The image has no alternative text.
problem-heading-level = A heading of level { $level } comes after a heading of level { $previous }. Screen readers use the levels to move through the document.
problem-pdf-image = This image is a PDF file. A PDF/X-4 file cannot contain it. Change the image to an SVG file.
problem-epub = The EPUB file does not have this { $element }. Put it in html.frame() to add it as an image.
problem-table-header = The table has no header row. Add table.header() with the names of the columns.
problem-font = The font family { $family } is not available. Typst uses a different font.
problem-glyphs = No font has these characters: { $characters }
problem-page-size = The page is { $width } × { $height } { $unit }. The profile needs { $needed_width } × { $needed_height } { $unit }.
problem-color = The document uses the color { $color }. The profile permits only { $permitted }.
problem-gradient = A gradient uses the color space { $space }. The profile permits only { $permitted }.
problem-bleed = The page has a bleed of { $bleed } { $unit }. The profile needs { $needed }.
problem-near-edge = The text is { $distance } { $unit } from the edge of the page. The profile needs { $needed }.
problem-ink = The color has { $percent }% of ink. The profile permits { $maximum }%.
problem-widow = The last line of a paragraph is alone at the top of a page or column.
problem-orphan = The first line of a paragraph is alone at the bottom of a page or column.
problem-hyphens = { $lines } lines in sequence end with a hyphen.
problem-short-line = The last line of a paragraph has only { $characters ->
    [one] 1 character
   *[other] { $characters } characters
}.
problem-loose-line = The word spaces in this line are { $spacing }% of their normal width.
problem-outside-margins = This text goes { $distance } mm into the margin.
problem-grid = The baseline of this line is { $offset } { $unit } { $direction ->
    [above] above
   *[below] below
} the baseline grid.
colors-cmyk = CMYK, gray, and spot colors
colors-gray = gray colors

proofreading-spelling = The word “{ $word }” is not in the dictionary for { $language }.
proofreading-style = The house style does not permit “{ $text }”.
proofreading-shared-rule = This is a rule of the organization.
proofreading-replacement = Push { $shortcut } to change the text to “{ $replacement }”.
proofreading-suggestions = Push { $shortcut } to show the corrections.
source-unused-variable = Nothing uses “{ $name }”.
source-unused-import = This file imports “{ $name }” and does not use it.
source-unused-figure = The text has no reference to “{ $name }”.
source-repeated-label = More than one place has the label “{ $name }”. A reference to it is an error.
source-rule-without-effect = This rule changes nothing. No content comes after it in its block or in its file.
source-heading-without-space = This line is not a heading. A heading has a space after “{ $name }”.
source-space-before-footnote = This space puts a gap between the text and the number of the footnote.
source-lost-character = Typst reads “{ $name }” as markup, so the document does not show it.
source-lost-label = “<{ $name }>” is a label, so the document does not show it.
source-comment-in-text = “{ $name }” starts a comment, so the document does not show the text after it.
source-accidental-list = This line starts with “{ $name }”, so it becomes an item of a list.
source-quotes-in-string = In a string, quotation marks stay straight and hyphens do not become dashes. Use square brackets.
source-apostrophe-at-start = Typst shows an opening quotation mark here, and not an apostrophe.
source-space-from-function = The line break at this edge of “{ $name }” puts a space next to a word.
source-repeated-supplement = The reference shows its own word, so the text has “{ $name }” two times.
source-typed-reference = “{ $name }” is typed by hand. It stays the same when the numbers change.
source-figure-without-caption = This figure has no caption, but it counts, so the captions skip a number. Set its numbering to none, or write a caption.
source-typed-heading-number = This heading gets a number from Typst, so it shows two numbers.
source-rule-without-number = This rule shows only “{ $name }”, so the headings lose their numbers.
source-page-rule-in-text = This rule starts a new page.
source-paragraph-rule-in-text = This rule divides the paragraph. A rule for paragraphs applies only to full paragraphs.
source-hidden-name = This name hides the function “{ $name }” of Typst, and the file uses the function.
source-manual-layout = This space or this break can be at a wrong place after the next change.
source-hyphen-as-dash = This is a hyphen. A dash is “--”.
source-space-before-unit = A line can end between the number and the unit in “{ $name }”.
source-correct-heading-without-space = Make the line a heading
source-correct-space-before-footnote = Remove the space
source-correct-lost-character = Show the sign
source-correct-lost-label = Show the text
source-correct-comment-in-text = Show the text
source-correct-accidental-list = Keep the line in the paragraph
source-correct-quotes-in-string = Use square brackets
source-correct-apostrophe-at-start = Use an apostrophe
source-correct-space-from-function = Remove the line break
source-correct-repeated-supplement = Remove the word
source-correct-typed-reference = Use a reference
source-correct-typed-heading-number = Remove the typed number
source-correct-hyphen-as-dash = Use a dash
source-correct-space-before-unit = Keep the number and the unit together
source-ignore = Stop this check in the project
source-ignore-detail = Presswork adds the check to the ignore list in presswork.toml.
source-ignore-error = Presswork cannot change presswork.toml. { $error }
source-ignore-unsaved = presswork.toml has changes that you did not save. Save the file, then stop the check.
proofreading-no-corrections = Presswork has no corrections for the text at the cursor.

data-unknown-key = Presswork does not know the key “{ $name }”.
data-unknown-key-similar = Presswork does not know the key “{ $name }”. The key “{ $similar }” is similar.
habit-unit = Python has no units. Write { $text }.
habit-argument = Python writes this argument as { $text }.
habit-value = Python writes this value as { $text }.
habit-dictionary = Python writes the names in quotation marks, and { "{ }" } around them.
habit-content = Python has no text in square brackets. Put the text in quotation marks, as the first argument.
habit-let = Python has no “let”. Write only the name.
habit-comment = A comment in Python starts with #.
habit-block = Python has no { "{ }" } around a block. End the line with a colon, and indent the lines below it.
python-import = Import { $name }

key-project = The name and the main file of the project.
key-project-name = The name of the project. This key is necessary.
key-project-main = The path of the main Typst file. The default is main.typ.
key-project-typst = The Typst version that the project needs.
key-project-typst-corrections = false selects the pages of the official Typst. The default is true.
key-export = One export profile.
key-export-name = The name of the profile. This key is necessary.
key-export-format = The format of the file. The default is pdf.
key-export-main = A different Typst file of the project, for example cover.typ.
key-export-output = The path of the file in the project folder. In PNG and SVG files, {"{"}p{"}"} is the page number.
key-export-standards = The PDF standards of the file.
key-export-cover = The cover image of an e-book.
key-export-icc-profile = The color profile of your printer. The standard x-4 needs it.
key-export-ppi = The resolution of PNG files. The default is 144.
key-export-image-ppi = The check before export reports images with a lower resolution.
key-export-page-size = The check before export reports pages with a different size, for example 6in x 9in.
key-export-colors = The check before export reports other colors. cmyk also permits gray and spot colors.
key-export-bleed = The check before export reports pages with less bleed, for example 3mm.
key-export-safe-margin = The check before export reports text that is nearer to the edge of the page.
key-export-max-ink = The check before export reports colors with more ink, in percent.
key-publication = The details of the book for shops and e-book readers.
key-publication-publisher = The name of the publisher.
key-publication-isbn = The ISBN of the printed book, with 13 digits.
key-publication-ebook-isbn = The ISBN of the e-book, with 13 digits.
key-publication-published = The date of publication: a year, a month, or a day, for example 2027-03-01.
key-publication-subjects = The subjects of the book.
key-publication-description = The text about the book for shops.
key-publication-rights = The copyright line of the book.
key-publication-subtitle = The subtitle of the book.
key-publication-thema = The Thema codes of the book, for shops in most countries.
key-publication-bisac = The BISAC codes of the book, for shops in the United States and Canada.
key-publication-prices = The prices of the printed book, each with a currency code, for example 24.00 EUR.
key-publication-ebook-prices = The prices of the e-book, each with a currency code.
key-publication-contributor = A person who has a part in the book. Without this table, the persons are the authors of the document.
key-publication-contributor-name = The name of the person.
key-publication-contributor-role = The part of the person in the book. Without a role, the person is an author.
key-publication-binding = The binding of the printed book. The price of one copy depends on it.
key-publication-ink = The ink of the pages. The price of one copy depends on it.
key-publication-currency = The currency for the price of one copy.
key-pages = The settings for the look of the pages.
key-pages-room-after-italics = true adds room after an italic letter that leans into the next character.
key-typeset = The limits of the typesetting report.
key-typeset-baseline-grid = The distance between two lines of the grid, for example 13pt. It starts the grid check.
key-typeset-baseline-start = The distance of the first grid line from the top of the page or from the margin.
key-typeset-baseline-from = The edge from which the grid starts. The default is page.
key-typeset-margins = Whether the report shows text in the margins. The default is true.
key-typeset-widows = Whether the report shows the last line of a paragraph alone at the top of a page. The default is true.
key-typeset-orphans = Whether the report shows the first line of a paragraph alone at the end of a page. The default is true.
key-typeset-stacked-hyphens = The largest number of hyphenated lines in sequence. The default is 3.
key-typeset-short-last-line = The smallest number of characters in the last line of a paragraph. The default is 5.
key-typeset-loose-spacing = The widest word space in percent of its normal width. The default is 150.
key-source = The settings for the checks of the Typst source.
key-source-ignore = The checks that the project does not use.
key-source-use = The checks that are off without this list.

key-rule = One rule of the house style.
key-rule-text = The words that the rule finds. Small letters also find capital letters.
key-rule-pattern = A regular expression that the rule finds.
key-rule-replacement = The text that replaces the words. $1 is the first group of the pattern.
key-rule-message = The text that Presswork shows at the words.

key-work = One work. Your text cites it with this name.
key-work-type = The type of the work.
key-work-title = The title.
key-work-author = The authors, for example “Hamilton, Linda”.
key-work-date = The date of publication: a year, a month, or a day, for example 2021-03-01.
key-work-parent = The work that contains this one, for example the journal of an article.
key-work-publisher = The publisher.
key-work-editor = The editors.
key-work-affiliated = Other persons, with their role.
key-work-edition = The edition.
key-work-volume = The number of the volume.
key-work-volume-total = The number of all volumes.
key-work-issue = The number of the issue.
key-work-chapter = The number of the chapter. A chapter with a title is a work with the type chapter.
key-work-page-range = The pages of the work in its parent, for example 812-847.
key-work-page-total = The number of all pages.
key-work-serial-number = A number of the work, for example its DOI or its ISBN.
key-work-url = The address of the work on the web.
key-work-language = The language of the work as a code, for example en or de-CH.
key-work-genre = The kind of the work, for example “Doctoral dissertation”.
key-work-organization = The organization for which the authors made the work.
key-work-location = The place of the work or of the event.
key-work-archive = The archive or the collection that has the work.
key-work-archive-location = The place of the archive.
key-work-call-number = The number of the work in the archive.
key-work-time-range = The time of the part in a recording, for example 00:57-06:21.
key-work-runtime = The length of the recording, for example 01:42:21.
key-work-note = A text at the end of the entry in the bibliography.
key-work-abstract = The abstract.
key-person-name = The family name.
key-person-given-name = The given name.
key-person-prefix = The words before the family name, for example von.
key-person-suffix = The words after the name, for example Jr.
key-person-comma-suffix = Whether a comma is before the suffix.
key-person-alias = A different name of the person, for example a user name.
key-role = What the persons did.
key-role-names = The persons.
key-publisher-name = The name of the publisher.
key-publisher-location = The city of the publisher.
key-url-value = The address.
key-url-date = The day on which you read the page.
key-serial-doi = The Digital Object Identifier.
key-serial-isbn = The number of the book.
key-serial-issn = The number of the journal.
key-serial-pmid = The number in PubMed.
key-serial-pmcid = The number in PubMed Central.
key-serial-arxiv = The number in arXiv.
key-serial-serial = A number of a different kind.
key-serial-other = A number of a different kind.
proofreading-add-word = Add “{ $word }” to the word list
proofreading-add-word-detail = Presswork adds the word to the file presswork-words.txt in the project folder.
proofreading-add-word-error = Presswork cannot write presswork-words.txt. { $error }
proofreading-add-personal = Add “{ $word }” to the personal dictionary
proofreading-add-personal-detail = Presswork adds the word to your personal dictionary. The word is then correct in all your projects.
proofreading-add-personal-error = Presswork cannot write your personal dictionary. { $error }
proofreading-personal-unavailable = Presswork has no folder for your personal dictionary on this computer.
proofreading-personal-error = Presswork cannot make your personal dictionary. { $error }
proofreading-personal-open-error = Presswork cannot open your personal dictionary. Open { $path } in a text editor.
style-error-file = The house style file { $file } is not valid. { $problem }
style-error-missing = Rule { $rule } in { $file } has no text and no pattern.
style-error-both = Rule { $rule } in { $file } has a text and a pattern. Use only one of them.
style-error-empty = Rule { $rule } in { $file } has an empty text or pattern.
style-error-pattern = The pattern of rule { $rule } in { $file } is not valid: { $problem }.

logs-toggle = Logs
logs-errors = { $count ->
    [one] 1 error in the logs
   *[other] { $count } errors in the logs
}
logs-warnings = { $count ->
    [one] 1 warning in the logs
   *[other] { $count } warnings in the logs
}
logs-title = Logs
logs-tab-all = All
logs-tab-warnings = Warnings
logs-tab-errors = Errors
logs-copy = Copy these entries
logs-copy-output = Copy the output
logs-column-time = Time
logs-column-level = Level
logs-column-area = Area
logs-column-message = Message
logs-find = Find in the logs
logs-empty = No log entries agree with the filter.

status-typst = Typst { $version }
status-typst-official = Typst { $version }, official pages
status-typst-missing = Typst { $pin } is not installed
status-typst-invalid = The Typst pin is not valid

toolchains-title = Typst versions and dictionaries
toolchains-installed = Installed
toolchains-available = Available on GitHub
toolchains-built-in = With corrections
toolchains-built-in-official = Official pages
toolchains-use = Use for this project
toolchains-remove = Remove
toolchains-checkers = Checkers of export files
toolchains-python = Python
toolchains-checker-error = Presswork cannot remove { $program }. { $error }
toolchains-install = Install
toolchains-installing = Installing { $percent }%
toolchains-load-error = Presswork cannot get the list of versions. { $error }
toolchains-retry = Try again
toolchains-all-installed = All available versions are installed.
toolchains-size = { $megabytes } MB
toolchains-project-none = Open a project to select its Typst version.
toolchains-project-built-in = This project uses the built-in Typst { $version } with the corrections of Presswork for footnotes and split tables.
toolchains-project-official = This project uses the built-in Typst { $version }. Its pages are the same as with the official Typst.
toolchains-project-managed = This project uses Typst { $version } for the preview. The exports, completion, and other editor help need the built-in Typst { $embedded }.
toolchains-project-missing = This project pins Typst { $pin }. Install a version that agrees with the pin.
toolchains-project-invalid = The Typst pin "{ $pin }" in presswork.toml is not valid.
toolchains-install-error = Typst { $version } is not installed. { $error }
toolchains-remove-error = Typst { $version } is not removed. { $error }
toolchains-pin-error = Presswork cannot write the pin. { $error }
toolchains-no-folder = Presswork cannot find a folder for the Typst versions.

dictionaries-title = Dictionaries
dictionaries-install = Download
dictionaries-remove = Remove
dictionaries-install-error = Presswork cannot download the { $language } dictionary. { $error }
dictionaries-remove-error = Presswork cannot remove the { $language } dictionary. { $error }
dictionary-en-US = English (United States)
dictionary-en-GB = English (United Kingdom)
dictionary-de-DE = German (Germany)
dictionary-de-AT = German (Austria)
dictionary-de-CH = German (Switzerland)
dictionary-fr-FR = French (France)
dictionary-es-ES = Spanish (Spain)
dictionary-it-IT = Italian (Italy)
dictionary-nl-NL = Dutch (Netherlands)
dictionary-pt-BR = Portuguese (Brazil)
dictionary-pt-PT = Portuguese (Portugal)
dictionary-pl-PL = Polish (Poland)
dictionary-ru-RU = Russian (Russia)
dictionary-da-DK = Danish (Denmark)
search-toggle = Find in the project
search-title = Find in the project
search-placeholder = Find in all files
search-replace-all = Replace all
search-replace-count = { $count ->
    [one] Replace 1 result
   *[other] Replace { $count } results
}
search-delete-count = { $count ->
    [one] Delete 1 result
   *[other] Delete { $count } results
}
search-count = { $total ->
    [one] 1 result
   *[other] { $total } results
} in { $files ->
    [one] 1 file
   *[other] { $files } files
}
search-more = The list shows only the first results. The button changes all of them.
search-replaced = Presswork replaced { $total ->
    [one] 1 result
   *[other] { $total } results
} in { $files }. You can undo the change in each file.
search-deleted = Presswork deleted { $total ->
    [one] 1 result
   *[other] { $total } results
} in { $files }. You can undo the change in each file.
file-list-more = { $files } and { $count ->
    [one] 1 more file
   *[other] { $count } more files
}

preview-comment = Comment on the page
preview-comment-picture = Picture
preview-comment-no-text = This page has no text or picture from your files.

search-everywhere = Search everywhere
search-everywhere-tip = Search everywhere (Shift two times or { $shortcut })
search-everywhere-placeholder = Type the name of a file, a heading, a command, or a project
search-files = Files
search-structure = Structure
search-page = Page { $page }
search-commands = Commands
search-projects = Recent projects
search-wiki-pages = Wiki
search-wiki-texts = In the text of the wiki
search-nothing = Nothing found
search-line = Go to line { $line }
search-line-hint = Type the number of a line.
search-workspace = Workspace
tab-close = Close the tab
tab-menu-close = Close
tab-menu-close-others = Close the others
text-menu-cut = Cut
text-menu-copy = Copy
text-menu-paste = Paste
text-menu-select-all = Select all
text-menu-comment = Comment the lines
text-menu-definition = Go to the definition
text-menu-index = Mark for the index
text-menu-ticket = New ticket
text-menu-correction = Add to the next edition
right-click-open = Open
right-click-go = Go to this place
right-click-copy = Copy the text
right-click-copy-path = Copy the path
right-click-show-folder = Show in folder
search-recent-files = Recent files
search-recent-placeholder = Type the name of a recent file
books-title = Books
books-tab = Books
books-empty = The organization has no projects yet.
books-old-server = This server does not keep the stages of books. Update the server.
books-details = Details
books-stage = Stage
books-open = Open the project
books-copy-name = Copy the name
wiki-tab = Wiki
wiki-pages = Pages
wiki-empty = The wiki has no pages.
wiki-old-server = This server does not have a wiki. Update the server.
wiki-new = New page
wiki-new-below = New page below
wiki-name = Title
wiki-rename = Rename
wiki-move = Move…
wiki-move-title = Move “{ $name }”
wiki-move-below = Below
wiki-move-top = No page, at the top
wiki-move-confirm = Move
wiki-move-cancel = Cancel
wiki-edit = Edit
wiki-done = Done
wiki-back = Pages
wiki-history = History
wiki-restore = Restore this text
wiki-changed = { $person ->
    [none] Changed { $date }
   *[other] Changed by { $person }, { $date }
}
wiki-mentioned-in = Mentioned in
wiki-problem = The text has an error: { $message }
wiki-copy-name = Copy the title
wiki-copy-text = Copy the text
wiki-delete-title = Delete the page “{ $name }”?
wiki-delete-body = { $below ->
    [yes] The pages below it stay. You can restore the page from the archive until { $until }.
   *[no] You can restore the page from the archive until { $until }.
}
stage-manuscript = Manuscript
stage-editing = Editing
stage-typesetting = Typesetting
stage-proofs = Proofs
stage-printing = At the printer
stage-published = Published
notifications-title = Notifications
notifications-toggle = Notifications
notifications-empty = No notifications yet.
notifications-clear = Clear

tests-title = Python tests
menu-tests = Python tests
tests-empty = Python tests measure the pages of the project, for example the position of a line or the page of a heading. Presswork writes the first tests for you.
tests-set-up = Set up the tests
tests-size = The setup downloads uv, Python, and pytest: { $size } MB.
tests-trust = The tests of this project are programs. They can read the files of the project, but not your other files, and they cannot change a file or use the network. Run them only if you trust the project.
tests-run = Run the tests
tests-stop = Stop the tests
tests-running = The tests run…
tests-running-one = { $number } of { $count }: { $name }
tests-line = Line { $line }: { $message }
tests-other-line = { $file }, line { $line }: { $message }
tests-moved = { $count ->
    [one] 1 measurement changed
   *[other] { $count } measurements changed
}
tests-stopped = The tests stopped before their end.
tests-output = Show the output
tests-open = Open the test
tests-loading = Download of uv: { $percent }%
tests-passed = { $count ->
    [one] 1 test passed.
   *[other] { $count } tests passed.
}
tests-failed = { $failed } of { $count } tests failed.
tests-none = Presswork found no tests in the folder “tests”.
tests-save = Save the new measurements
tests-error = The tests did not run.
tests-before-export = Run the tests before each export
tests-setting-error = Presswork cannot write the setting. { $error }
tests-needs-project = Open a project first. The Python tests are files in the folder of a project.
tests-wait = The texts of the project still come from the server. Run the tests again when they are here.
tests-no-program = Presswork has no Python for this computer.
tests-export-waits = The tests run before the export…
tests-export-stopped = { $failed } of { $count } tests failed, so Presswork did not export the files.
tests-export-error = The tests did not run, so Presswork did not export the files.
tests-show = Show the tests
tests-export-anyway = Export without the tests
tests-page = The page that the test measured
tests-show-page = Show the measured page
tests-add = Add a test
tests-add-words = Select a test. Presswork writes it in your test file, and you change its words and numbers.
test-example-the-chapter-starts-on-a-right-hand-page = A chapter starts on a right-hand page
test-example-the-heading-is-on-its-page = A heading is on its page
test-example-the-table-stays-on-one-page = A table stays on one page
test-example-the-figure-is-on-its-page = A figure is on its page
test-example-the-headings-have-the-same-space-above = The headings have the same space above them
test-example-no-line-goes-into-the-margin = No line goes into the margin
test-example-the-text-has-one-font = The text has only one font
test-example-the-pages-fill-complete-sheets = The pages fill complete sheets
test-example-a-quotation-has-an-indent = A quotation has an indent
test-example-the-text-has-its-font = The text has its font
test-example-the-page-has-its-width = The page has its width
test-example-the-heading-has-its-space = A heading has its space below

finding-line = “{ $words }” on page { $page }
finding-line-only = “{ $words }”
finding-of-page = Page { $page }
finding-page-number = page { $page }
finding-quoted = “{ $words }”
finding-next-line = the next line
finding-left = { $it } starts { $value } from the left edge of the page.
finding-right = { $it } ends { $value } from the left edge of the page.
finding-center = The middle of { $it } is { $value } from the left edge of the page.
finding-top = The top of { $it } is { $value } from the top edge of the page.
finding-bottom = The bottom of { $it } is { $value } from the top edge of the page.
finding-baseline = The baseline of { $it } is { $value } from the top edge of the page.
finding-width = { $it } is { $value } wide.
finding-height = { $it } is { $value } high.
finding-indent = { $it } has an indent of { $value }.
finding-space-above = The space above { $it } is { $value }.
finding-size = { $it } has a type size of { $value }.
finding-font = { $it } has the font { $value }.
finding-weight = { $it } has the font weight { $value }.
finding-style = { $it } has the font style { $value }.
finding-color = { $it } has the color { $value }.
finding-number = { $it } is page { $value } of the file.
finding-label = { $it } has the page number { $value }.
finding-page = { $it } is on { $value }.
finding-space = The space between { $it } and { $other } is { $value }.
finding-words = { $is ->
    [yes] { $it } has the words { $wanted }.
   *[no] { $it } does not have the words { $wanted }.
}
finding-is-right-hand = { $is ->
    [yes] { $it } is a right-hand page.
   *[no] { $it } is not a right-hand page.
}
finding-is-empty = { $is ->
    [yes] { $it } is empty.
   *[no] { $it } is not empty.
}
finding-is-first = { $is ->
    [yes] { $it } is the first line of its paragraph.
   *[no] { $it } is not the first line of its paragraph.
}
finding-is-last = { $is ->
    [yes] { $it } is the last line of its paragraph.
   *[no] { $it } is not the last line of its paragraph.
}
finding-is-hyphenated = { $is ->
    [yes] { $it } ends with a hyphen.
   *[no] { $it } does not end with a hyphen.
}
finding-value = { $it } is { $value }.
finding-wants-equal = The test wants { $wanted }.
finding-wants-different = The test wants a different value.
finding-wants-more = The test wants more than { $wanted }.
finding-wants-at-least = The test wants { $wanted } or more.
finding-wants-less = The test wants less than { $wanted }.
finding-wants-at-most = The test wants { $wanted } or less.
finding-and-wants = { $finding } { $wish }
key-tests = The settings for the Python tests.
key-tests-before-export = true runs the Python tests before each export. If a test fails, Presswork asks before it exports.
key-packages = The packages that this project gets from Git repositories.
key-packages-name = A package. An import of “@local/name:1.2.0” gets the tag “v1.2.0” or “1.2.0” of its repository.
key-packages-git = The address of the Git repository. It starts with https:// or ssh://.

lift-title = Lift a table
lift-original = Original
lift-result = Your table
lift-before = Claude gets this picture through your server. One table usually costs less than a cent.
lift-before-text = Claude gets this picture and the text in it through your server. One table usually costs less than a cent.
lift-read = Read the table
lift-reads = Claude reads the table…
lift-again = Read again with { $reader }
lift-again-cost = Costs about { $cents } cents
lift-retry = Try again
lift-insert = Insert
lift-copy = Copy the code
lift-close = Close
lift-lines = Lines as in the original
lift-cite = Cite the source
lift-cost = Cost: { $cents } cents
lift-correct = All words and numbers are as on the page.
lift-no-words = This page has no text for a check. Compare each cell with the picture.
lift-doubts = Compare these cells with the original. Enter confirms a cell.
lift-place = Row { $row }, column { $column }
lift-caption = Compare the title and the notes with the original.
lift-missing = { $more ->
    [0] On the page, but not in the table: { $words }
   *[other] On the page, but not in the table: { $words }. There are { $more } more.
}
lift-cell-correct = This cell is correct
lift-no-preview = Presswork cannot show this table.
lift-no-table = Claude found no table in the picture.
lift-too-long = The table is too long for one picture. Draw a frame around a part of it.
lift-refused = Claude did not read this picture.
lift-over-limit = The money for this month is not sufficient for this table. An administrator can change the limit.
lift-busy = Claude does not answer now. Try again in a few minutes.
lift-account = Claude did not accept the key of the server, or its account has no money. Speak to the person who runs the server.
lift-failed = The table was not read. Try again.
lift-not-permitted = An administrator decides who can use Claude. Ask for it, or open a project of the server to send a request.
lift-not-permitted-ask = An administrator decides who can use Claude. You can ask for it.
lift-asked = An administrator has your request. The answer comes to your inbox.
lift-no-key = This server has no key for Claude. The person who runs the server can add one.
lift-off = Claude is off in your organization. An administrator can set a limit for each month.
lift-old-server = This server is too old to read tables.
lift-needs-server = Claude reads tables through a server. Sign in to your server first.

admin-section-claude = Claude
claude-no-key = This server has no key for Claude. The person who runs the server can add one.
claude-off = Claude is off, because the limit is zero.
claude-old-server = This server is too old for Claude.
claude-limit = Limit for each month
claude-limit-hint = In US dollars. Claude stops before the costs of a month are more than the limit.
claude-save = Save
claude-spent = Used this month
claude-people = These persons can use Claude
claude-used = { $tables ->
    [one] 1 table, { $cents } cents
   *[other] { $tables } tables, { $cents } cents
}

# The ISBNs of an organization
admin-section-isbns = ISBNs
isbn-search = Number or title
isbn-taken-count = { $count } used
isbn-free-count = { $count } free
isbn-add = Add numbers…
isbn-add-list = Add
isbn-add-note = Paste the list of your ISBN agency, or the first digits that are the same in all your numbers.
isbn-found = { $count ->
    [one] 1 number
   *[other] { $number } numbers
}
isbn-added = { $count ->
    [one] 1 number is new.
   *[other] { $number } numbers are new.
}
isbn-known = { $count ->
    [one] 1 number was in the list before.
   *[other] { $number } numbers were in the list before.
}
isbn-added-and-known = { $added } { $known }
isbn-wrong = “{ $number }” is not an ISBN.
isbn-nothing = The text contains no ISBN.
isbn-too-many = One list can have at most { $most } numbers.
isbn-none-taken = No book has a number.
isbn-none-free = No number is free.
isbn-more = Show more
isbn-form-print = Print
isbn-form-ebook = E-book
isbn-mark = Mark as used
isbn-mark-title = Title of the book
isbn-make-free = Make free
isbn-make-free-note = Only one book can ever have an ISBN. Make this number free only if no copy of the book has it.
isbn-remove = Remove
isbn-old-server = This server is too old for a list of ISBNs.

menu-python-cover = New cover with Python
python-cover-title = Cover
python-cover-build = Build
python-cover-stop = Stop
python-cover-building = The script draws the cover…
python-cover-trust = The script of this cover is a program of the project. It can read the files of the project and write the cover, but it cannot read your other files or use the network. Run it only if you trust the project.
python-cover-run = Run the script
python-cover-built = Presswork wrote the cover in { $folder }.
python-cover-failed = The script stopped: { $words }
python-cover-not-built = The cover is not built.
python-cover-not-recorded = These files are not recorded. Record the cover that goes to the printer.
python-cover-recorded = The files are the recorded ones.
python-cover-record = Record
python-cover-pages = Pages in the record: { $recorded }. Pages of the book: { $now }. Build the cover again.
python-cover-trim = The page size of the book changed after the record. Build the cover again.
python-cover-file = { $file } is not the recorded file.
python-cover-needs-pages = Presswork must typeset the book before it can build the cover.
python-cover-there = This project already has a script for the cover.
python-cover-record-failed = Presswork did not write the record: { $error }
shop-data-title = Data for shops
shop-data-format = ONIX 3.0
shop-data-written = Presswork wrote { $file }.
shop-data-missing = The data for shops needs { $details }. Complete the details of the book.
shop-data-gap-isbn = an ISBN
shop-data-gap-title = a title
shop-data-gap-publisher = the publisher
shop-data-gap-published = the date of publication
shop-data-no-pages = The document has errors. Correct the errors, then export again.
readiness-python-cover = The cover is not the recorded one
