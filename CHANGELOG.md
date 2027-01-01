# Changelog
## 1.0.0-alpha.7 (2027-01-01)

### New functions
- **app:** list the notices with a button in Notifications
- **server:** add roles with switches and hidden projects
- **app:** print the version with --version
- **app:** color persons and books, and use the width of each page
- **ui:** add one line for each message about a state
- **app:** use one form for state messages and one for boards
- **app:** mark the changes of the server with its symbol
- **app:** open a page of the library with a click on its result
- **app:** show the pages and the words of each book on Home
- **app:** show the columns of the books while they load
- **project:** keep the corrections for the next edition in a file
- **i18n:** write a date in its short form
- **typst:** typeset an errata sheet
- **app:** keep a list for the next edition of a book
- **app:** show the facts of a package as names and values
- **app:** open the form for a new channel with a plus


### Corrections
- **app:** do not remove a member with a double click
- **app:** do not remove an export profile with a double click
- **app:** cut the results of a project search between words
- **app:** align the local versions with the title of their panel
- **app:** put the titles of Administration at one height
- **app:** put the mark of a problem at its first line
- **app:** end Spanish sentences with one period after a time
- **app:** show each new project of other persons at once
- **project:** keep the words of titles together in new projects
- **ui:** start a page with only a short text at the left
- **typst:** show plain text in the help of the editor
- **ui:** keep the middle of a wide page in view
- **ui:** make the tabs soft where more of them continue
- **ui:** wait for a pause before a field shows its problem
- **ui:** start the content below a title with two lines
- **app:** show a place for the mark while the members load
- **editor:** open no help box below a pointer that does not move


### Code structure
- **app:** build all dialogs and forms from shared parts


### Documentation
- record the decision on the first part of the roles
- add the design language
- add the rules for pages, persons, and books
- **guide:** describe the colors of persons and the task templates
- add the rules for state messages and boards
- **guide:** describe the board of books with its details
- add the rules for late problems and wide pages
- **site:** renew the pictures for the next release
- **app:** add the news of 1.0.0-alpha.7


### Tests
- **server:** check the report of a new project


### Build and CI
- update zbus to the versions without a deadlock


### Other changes
- **toolchain:** update the results of the package tests

## 1.0.0-alpha.6 (2026-12-31)

### New functions
- **app:** put the work first and the books below it on Home
- **app:** write dates and times in the form of the country
- **server:** write the dates of a proof as the reader does
- **ocr:** give the words of an area of a page
- **typst:** keep the lines and all header rows of a table
- **ai:** read a table with Claude and check each cell
- **server:** let selected persons use Claude within a limit
- **app:** lift a table out of a book with Claude
- install Presswork on Windows with Scoop
- **site:** show the font Goussier on the front page
- archive projects and packages, and restore a deletion for a year
- **package:** make the draft of the next version of a package
- **typst:** try a package before it has its version
- **server:** keep one draft for each package
- **app:** edit a package of the server and publish its next version
- **app:** add the menu bar, file types, and links of macOS
- show the app and the Applications folder in the DMG window
- zoom pages with a pinch or the wheel, Control+click on macOS


### Corrections
- **server:** keep claude off until an administrator sets a limit
- **lift:** put merged heads in the middle and at the bottom
- **app:** remove a corrected word from the missing words
- put the C library into the programs for Windows
- **app:** give buttons next to each other one height
- **app:** use the sign-in of an open window in a new one
- **app:** patch winit for the Dock, files, links, and menus of macOS
- **app:** follow a change to dark mode on macOS
- **app:** close the About window on macOS with Cmd+W
- move a new window aside on a small Mac screen
- keep the place of the window after focus mode on macOS
- **app:** open each window at its own place
- **app:** center the top bar and remove its menu on macOS
- **app:** give the traffic lights the distance of a tall title bar
- **app:** keep the traffic lights in place on resize and full screen


### Documentation
- add the decision D503
- add the decision D504
- renew the pictures with dates
- **site:** show the new heads in the picture of a lifted table
- **guide:** explain how to change a package on the server
- **guide:** show how to approve the first start on macOS
- **site:** renew the pictures for the next release
- **app:** add the news of 1.0.0-alpha.6


### Tests
- **app:** check the notice for a faulty project file at the start
- **app:** make no menu bar in the tests on macOS
- **app:** end the title bar test of winit after its last step
- **app:** expect the centered top bar on macOS


### Build and CI
- name only the Scoop steps that ran
- drive the app on a Mac and take pictures
- push keys with a modifier in the old Bash of macOS
- say why the Mac app needs folders, and use less power


### Other changes
- **toolchain:** update the results of the package tests
- **toolchain:** update the results of the package tests
- **toolchain:** update the results of the package tests
- **toolchain:** update the results of the package tests
- **release:** 1.0.0-alpha.6

## 1.0.0-alpha.5 (2026-12-30)

### New functions
- **app:** open a source in its own window
- **editor:** show a gray note after a line
- **python-text:** find forms of Typst in Python code
- explain failed Python tests and help to write them
- **app:** show the open tickets below the project tasks
- **price:** calculate the print cost of one copy
- show the price of one copy, and let a member ask for it
- **ui:** separate the panels and the text with more levels of color
- **app:** show one button for more than three persons
- **server:** give the state of all books in one answer
- **app:** give each action a time limit
- **app:** show the state of each book and the news on Home


### Corrections
- **app:** offer only an update that has files for the system


### Performance
- **text:** keep remote changes in layers of the undo history
- **sync:** take a remote change from the event of the import


### Documentation
- **site:** add the picture of the price and draw the inbox again
- **site:** draw all pictures again with the new colors
- add the decisions D500 to D502


### Tests
- **server:** let 20 persons edit the same files


### Build and CI
- release the server first and the packages for macOS last
- refresh the package list before the check of the server service
- give the nightly build the order of a release


### Other changes
- **release:** 1.0.0-alpha.5

## 1.0.0-alpha.4 (2026-12-30)

### New functions
- **app:** mark a pre-release on the splash screen
- **app:** color the code examples in the documentation
- **ui:** add the color scheme Cyanotype
- **app:** use packages from folders of the person
- **app:** show the test that runs and copy its message
- **app:** tell in the top bar where the open project is
- **app:** show the output of the python tests in the logs
- **ocr:** read the links and the table of contents of a PDF file
- **library:** reply to notes, and follow links in the reader
- **app:** separate the groups and the rows in the Packages tab
- show the tickets of a person in Your tasks
- **app:** add Spanish and a setting for the language
- **app:** minimize the window with Cmd+M
- **app:** type a number for the size and the zoom
- **editor:** move with the Ctrl keys of macOS
- **server:** keep the Typst packages of an organization
- **app:** use and publish the packages of a team
- **cli:** get and publish the packages of a team
- **toolchain:** get the packages of a project from Git
- **app:** add packages from a Git repository to a project
- **app:** change the size of a picture on the page
- **app:** add a menu to all text fields and rows of lists
- **ui:** show when a button is pressed
- add checklists to tasks, and task templates for a new book


### Corrections
- **app:** move the preview after each click in the structure
- **app:** keep the state of the window when it is maximized
- **typst:** give an error for a very long text and do not stop
- **app:** report a compile thread that stops, and wait for no engine
- **library:** show an ellipsis for long titles in the contents
- **server:** end live connections with the session, and guard invites
- **live:** find a dead connection with pings on both sides
- send each change one time and lose no chat message
- **server:** load a document without a stop for the others
- **app:** leave nothing of a project in the scratchpad
- keep a copy of an own file that has an error
- **server:** put proof comments and note replies in summary emails
- **app:** show only the answer to the newest question in a list
- **app:** show all tools of the PDF reader in a narrow window
- **app:** measure the labels of the top bar to keep the project state
- **app:** give the subtitle and author full width
- **editor:** delete to the line ends on macOS
- **app:** write all macOS shortcuts in one form
- **app:** end long quotations with an ellipsis
- **typst:** keep letters and line starts correct after an edit
- **app:** leave focus mode with Ctrl+Cmd+F
- **app:** name the keys of focus mode in the Spanish text
- **ui:** make the selected text of a field stand out
- **app:** make markdown headings semibold and smaller than titles
- **app:** put the close button of a task in line with its title
- **app:** align the rows of the bottom panels with their titles
- **app:** put the details of the tasks in columns
- **editor:** fit the correction list to its words in the UI font
- **app:** show a mark on unread notifications, not a selection
- **app:** keep the spaces next to inline code clear
- **app:** make the date column of the tasks fit its longest date
- **app:** say that an older server cannot list your tickets


### Performance
- **editor:** keep the shaped text when the width changes
- **app:** do less work on the thread of the window after an edit
- **editor:** wrap a long text in parts at a new width
- **editor:** read only the lines that a key press changes


### Code structure
- use exact verbs in place of tell in texts and comments


### Documentation
- close the list of functions for release 1.0
- let administrators typeset on their computer or the server
- set the conditions for persons with different roles
- add the library to the switches of a role
- add analytics and roles with assigned projects to 1.0
- **site:** draw the pictures again with the new top bar
- **design:** plan the view of an administrator as another role
- plan the pages for readers and the rules of a server
- show the new lists of tickets and packages in the guide
- **design:** set the limits of a server and the screenshot notice
- **site:** draw the screenshots again with the language setting
- **site:** draw the pictures of the current program again
- use exact verbs in place of tell
- **site:** draw the pictures with checklists and new package pages


### Tests
- **app:** use the font of the app to look for labels in the bar


### Build and CI
- pass the package tests if only fonts are missing
- update the install action and the database image
- **deps:** update zbus and zvariant for two security advisories
- **deps:** update lzma-rust2, loro, tokio, and seven others
- bump taiki-e/install-action


### Other changes
- **toolchain:** update the results of the package tests
- **toolchain:** merge the new results of the package tests
- **toolchain:** update the results of the package tests
- **toolchain:** update the results of the package tests
- **release:** 1.0.0-alpha.4

## 1.0.0-alpha.3 (2026-12-29)

### New functions
- **python-ide:** complete and check Python files with ty and Ruff
- **app:** help with Python files in the editor
- **python:** write Typst with Python classes in the tests
- **app:** open a menu with a right-click on files and tabs
- **app:** open a menu with a right-click in the text
- **app:** open a menu with a right-click on a page
- **app:** open a menu with a right-click on tasks and sources
- **sandbox:** limit a program to its own files
- **python:** run the tests of a project in a sandbox
- **python:** list the files that the tests write
- **app:** run the tests of a project on a server


### Corrections
- **typst:** read two table cells that touch as two lines
- **python-ide:** shorten long types and show code as plain words
- **ui:** keep the characters of shortcuts out of text fields
- **ui:** keep one mark in a right-click menu and dark words
- **toolchain:** permit two installations at the same time
- **sandbox:** keep the exit code and the error on Windows
- **sandbox:** show all reasons of an error
- **sandbox:** give Windows the variables that a container needs
- **app:** keep the texts of two compilations apart
- **sandbox:** show why Windows did not start a program
- **sandbox:** start the tests of a project on Windows 11
- **sandbox:** keep the changed crate free of other line ends
- **python:** run tests where Windows refuses the empty device
- **cli:** show what the Python tests write on Windows
- **sandbox:** give Python its temporary folder on Windows
- **python:** let two test runs write the package at once
- **python:** end the tests if a program stays behind


### Documentation
- describe the menus of a right-click
- tell the limit of the empty device on Windows


### Tests
- **sandbox:** look for the message that a program sends
- **python-ide:** permit the names that only Windows has
- **sandbox:** look at the output of a system program
- **cli:** stop the Python tests that do not end
- **sandbox:** tell why a second program does not start


### Build and CI
- permit the license of the Unicode data in the Python parser


### Other changes
- **toolchain:** update the results of the package tests
- **toolchain:** update the results of the package tests
- **toolchain:** update the results of the package tests
- **release:** 1.0.0-alpha.3

## 1.0.0-alpha.2 (2026-12-29)

### New functions
- **toolchain:** install and run veraPDF and EPUBCheck
- **cli:** check export files with their reference programs
- **app:** check export files against their standards
- **typst:** keep the text of placed elements in e-books
- **app:** show one skeleton while data loads
- **app:** open a task with a click on its row
- **typst:** add room between italic and upright characters
- **app:** add the room after italic letters as a setting
- **app:** make the film with one command
- **typst:** make the comparison film with one command
- **app:** select a version or a proof with a click on its row
- **data:** read toml and yaml text that has errors
- **project:** describe and check the keys of the manifest
- **language:** describe and check the keys of a style file
- **library:** describe and check the keys of a bibliography
- **editor:** color and fold toml and yaml files
- **app:** complete, explain, and check keys of data files
- **ui:** scroll as far as other applications, with a glide
- **typst:** let a package set the command name
- **app:** use all controls of a dialog with the keyboard
- **app:** show a picture next to the text
- **app:** change and close the file tabs with the keyboard
- **app:** open the first result of the documentation with Enter
- **typst:** find text that prints wrong without a message
- **typst:** explain the error from a price in dollars
- **toolchain:** install uv for the Python of a project
- **typst:** tell where each line of a document is
- **python:** test the pages of a project with pytest
- **cli:** run the Python tests of a project
- **toolchain:** tell the version of uv and remove it
- **app:** run the Python tests of a project in a panel
- **app:** show a splash screen while Presswork starts
- **app:** hold the splash screen and show what loads
- **typst:** find the source of a comment on a page
- **server:** tell the members about new comments on a proof
- **app:** connect to an older server and show when it is not compatible
- **app:** add settings and light or dark to the left strip
- **app:** move dialogs, confirm each copy, and limit the logs
- **app:** change the sizes of the panes with the pointer
- **editor:** add a scroll bar
- **app:** tell when other programs keep the computer busy
- **app:** tell whether a Typst package works in Presswork


### Corrections
- **typst:** accept page settings in an e-book
- **app:** show only one dialog at a time
- **preview:** keep the page and its picture on a busy computer
- **typst:** take five corrections from the next typst version
- **typst:** compile comemo without a warning
- **ui:** center the content of the top bar and the status bar
- write each file in one step
- **text:** read letters after a group number as text
- **editor:** keep the position of the text
- **app:** show only versions of the open project
- **app:** keep the keyboard in the field or the text
- keep the line breaks of a file in pastes and in the format
- **typst:** keep figure captions out of the lines of a paragraph
- **app:** read the project again when the window gets the focus
- **preview:** stay at the text and zoom from the size in view
- **app:** tell why a project does not open and offer the next step
- **app:** take back a notice when its problem is gone
- **app:** show the printed page number in all places
- **ui:** keep the look of buttons while a list glides
- write a space between a length and its unit in sentences
- **app:** open and close the rows of the problem list
- **app:** list only bibliographies as sources
- **app:** tell that a tool window needs a server
- **app:** hide the paths of all projects in the support bundle
- **app:** ask one clear question before the unsaved text goes
- **app:** import only the index function that a file uses
- **app:** keep forms still when a value is wrong
- **app:** keep the find field in place while you type
- **app:** show only icons in the bar of the scratchpad
- **app:** keep the active tab in view after a resize
- **app:** remove the mark in files when a picture closes
- **app:** tell why the structure panel is empty
- **app:** lead from a profile and a running head to the problem
- **app:** put the button of a notice below its text
- **app:** make the rows of the layout report equal
- **app:** remove repeated words from the settings
- **app:** start the image dialog in the project folder
- **app:** hide the tooltips above an open name field
- **editor:** remove empty marks with a second push
- **editor:** start a long word next to its indentation
- **log:** keep the messages of the window library out of the log
- **typst:** remove reference marks from the function hints
- **app:** change the tab with Ctrl+Tab on macOS
- **typst:** give a caption line its source
- **python:** save measurements only for new tests
- **log:** print no error at the first start
- **editor:** show the full name of a person at the start of a line
- **app:** keep the system dialogs above the window
- **app:** keep a comment on the text that a person clicks
- **app:** start dark on a dark Linux desktop with a patch for iced
- **sync:** stop the log error for the place of an unknown operation
- **typst:** move all lines of a title to the next page
- **ui:** keep the scroll handle large enough to grab
- **app:** find a package that a person installs later
- **ui:** scroll without a jerk and stay in the same pane


### Performance
- **typst:** keep the pixels of photos only while they are drawn
- **typst:** use more of the earlier results
- **typst:** find line breaks with less work


### Code structure
- **project:** share page lists and the names of standards
- **toolchain:** share the downloads with fixed versions


### Documentation
- **design:** plan the next functions for release 1.0
- describe the Python tests and the splash screen
- draw all pictures again and correct the guide
- show the fingerprint of the package key
- list the repositories on the home page
- tell how to install Presswork with Homebrew
- **site:** show the new panes and buttons in the pictures


### Tests
- **cli:** build the archive manifest only where a test uses it
- **typst:** keep hanging punctuation as in typst 0.15.1
- **typst:** expect the centered text of one test with corrections
- **typst:** give each patch its own tests
- **ui:** expect the touchpad distance of each system
- **typst:** use a picture name that Windows permits
- **typst:** correct the column of a caption
- **app:** draw the page locks and the source checks


### Build and CI
- add an rpm repository for fedora
- run the Python tests of a book on each platform
- install the rpm packages on fedora silverblue
- use one repository file for dnf and rpm-ostree
- use the Silverblue image of the Fedora project
- make a DEB package of typst-pw
- add a package repository for Linux Mint
- add repositories for AlmaLinux and Ubuntu
- start Presswork on Silverblue with its own session bus
- check the second architecture only with our package list
- make archives of typst-pw for macOS and Linux


### Other changes
- **release:** 1.0.0-alpha.2

## 1.0.0-alpha.1 (2026-12-28)

### New functions
- show the number of words and paste images into the text
- check quotations by themselves only in server projects
- start each new note in a library PDF as private
- use the JetBrains keys for copies and the next place
- open the same windows again after a crash
- change the text of a task and delete a task
- list the export problems before an export
- take the title and the authors from a pdf file
- show the chapters and the sources without a server
- **typst:** correct and speed up Typst with patches
- **typst:** stop a compilation that takes too long
- find text in the margins and show the text area
- export pdf/x-4 files for printers
- **preview:** show each error with its file and mark old pages
- name the result on the button of find and replace
- show the best group first in search and give the forms keys
- tell when the spelling is not checked and count only own errors
- scroll files and structure to the open place and fold folders
- ask before an action that has no undo
- close notices by themselves and group the layout problems
- group equal problems of a book and show all of them
- mark the changed words in the history and shorten the dates
- let a project select the pages of the official typst
- align the panels and give each line whole pixels
- **typst:** find a letterspacing that corrects a paragraph
- offer repairs for the lines of the qa report
- name the corrected typst 0.15.1-pw
- show the task that a person drags
- **typst:** find the file of a path and the entry of a citation
- **typst:** find the parameters of the function at the cursor
- **editor:** draw a hint above the line
- show the parameters of a function while a person writes a call
- **typst:** format the Typst source and find problems in it
- format a file and mark the problems in its source
- **app:** lock pages and export only the pages that changed
- **app:** explain the free space on a page
- **app:** show the version and its name in the settings
- **typst:** give the lines and the spaces of the layout


### Corrections
- **typst:** keep headers and notes out of the paragraph check
- open the search only after two clean shift taps
- keep the changes that another program made
- continue after a compilation that does not end
- open a file in the window of its project
- use one set of keys in all dialogs
- move the tab strip to the active tab
- **ui:** show the examples in fields in a different color
- remove the double entries from an older list of projects
- keep a double click from deleting a task
- give the compilation of a large book more time
- **preview:** show the page in each thumbnail
- keep the other windows open when one closes
- keep the last picture of a page until its new one is loaded
- keep the picture of a page after a zoom in the reader
- keep the place in the preview after a change of the layout
- update the password storage to the corrected zbus
- **project:** list the files that are symbolic links
- open each text file of a project
- **editor:** leave the keys of the app to the app
- **app:** keep the preview on the page of a clicked caption
- **app:** end a drag between two days and keep the calendar steady
- **app:** keep the message of a repair small on each system
- **typst:** correct figure pages and three faulty page breaks
- **typst:** keep text above long footnotes, omit notes in outlines
- **preview:** start the box of a free space below the letters
- **app:** leave no half sentence when a locked page is undone
- **editor:** find the format keys on macOS with any letter case
- **editor:** keep the name of a person off the words
- **app:** keep the buttons of a dialog visible in a low window
- **app:** show the place in the file next to a printed page number
- **preview:** open the thumbnails at the current page
- **app:** keep the page of the preview after a citation
- **typst:** make e-books that pass epubcheck
- **typst:** keep a line with a formula whole in the checks


### Performance
- **typst:** continue a compilation from the earlier pages
- **typst:** keep the parsed files between compilations
- **typst:** remove old cache results after each layout
- use the mimalloc memory allocator
- build only the visible rows of the structure panel
- **preview:** build only the pages near the view


### Documentation
- tell about the number of words and the pasted images
- record the review of the decisions D318 to D347
- plan release 1.0 and its prereleases


### Tests
- measure the tabs with the fonts of the application
- read each action of a task after a pause
- **typst:** check the speed of a complicated book
- keep the recovery tests independent of the disk speed
- **server:** remove each test database after its test


### Build and CI
- test the patches of Typst
- install fontconfig for the tests of krilla
- pin rust 1.101.0
- allow the zbus version of the desktop color settings
- make prereleases of a major release with its name
- set the version 1.0.0-alpha.1


### Other changes
- **release:** 1.0.0-alpha.1

## 0.4.6 (2026-12-22)

### New functions
- add settings and a bar above the editor
- improve tasks, names, page design, Home, and the library
- show the application icon in the top bar
- bring back unsaved text after a crash
- make a new project from a template
- find and replace in the whole project
- comment on the typeset page
- add a work to the library by DOI or ISBN
- add a board and a calendar to the project tasks
- serve proofs to readers without an account
- make proof links in the publish workspace
- tell the maker of a proof about new comments
- read the pages and letters of a PDF file
- download the file of an edition from the server
- read the PDF files of the library in the app
- fade in panels and dialogs, with a switch in the settings
- keep the images and fonts of a project on the server
- open a server project with all its files
- show server projects on Home and put a project on the server
- show the library as a list with a details panel
- change the export profiles in presswork.toml
- edit export profiles in a form, with proof links below
- save the files of a local project automatically
- cite works of the library in a local project
- open chat and library after sign-in, with an organization list
- search everywhere with Shift two times
- show a tab for each open file above the editor
- show the recent files with Ctrl+E
- check the bleed of each page in the preflight
- find skipped heading levels and tables without a header row
- keep a stage and a due date for each server project
- show the books of an organization on a board in Plan
- open tool windows with Alt and a number and show breadcrumbs
- show the settings in sections with a search field
- show notices in a corner card and keep them in a list
- open more than one project window
- show the figures in the structure tool window
- keep the size and position of each project window
- give the side tool windows a header with a hide button
- give the bottom tool windows the same header
- give the right pane the tool window header
- keep the house style of an organization on the server
- use and edit the house style of an organization
- compare quotations with the text of the library
- check the quotations of a document in the library
- mark the terms of a book index and show it
- keep highlights and notes about sources on the server
- add notes in the reader, new label names, and focus mode
- export a document as an EPUB file
- show one tool window of each group at the left
- make covers, preview them, and check ink and safe margins
- keep book details, name e-book notes, and mark wrong quotes
- show a source next to the text, and the open problems
- open PDF files of a project, read scans, and export all profiles
- give the open tickets of all files of a project
- keep earlier versions, list all open tickets, and find headings
- add keys for bold, italic, comments, lists, and lines
- put images into the text, scale the interface, and add contrast


### Corrections
- show removals in red and clean the comparison of revisions
- leave suggested deletions out of the edit history
- make room for the scrollbar and round the library forms
- say when a user has no session and a token has no use
- link the home page to the files of the newest release
- align the calendar and give the project search more room
- write the dates of a proof with the right function
- show only whole tasks in the days of the calendar
- keep the reader open when one page fails
- put each message of the reader on its own line
- draw the pages of the reader at the scale of the display
- make proof links also when an image of the project shows
- cite the same way in local and server projects
- build the merged work and open server tests by project
- open the project of the film by its id
- answer the lints of the merged work
- compare search entries by their parts
- answer the lints of the search and the tabs
- keep a closed tab closed and give the search its own text id
- import the page of the layout crate and count migration 35
- answer the lints of the books, the settings and the bleed
- compare the empty bleed problems with an empty list
- write the window place only when the project leaves the window
- read the figure caption with map_or_else
- box the message of a window and read the title with map_or_else
- keep the notice off the strip and use icons next to the tabs
- write the title of an e-book as correct XML
- let only members change their notes about a source
- keep the text under the marks of the reader easy to read
- leave note numbers out of the contents of an e-book
- give errors 7 to 1 on a selection in high contrast


### Code structure
- split the redraw out of the editor events
- shorten two long functions
- give two variables clearer names


### Documentation
- update the milestone text on the home page
- use the Islands colors on the home page and in the books
- show the new look in the pictures
- set the home page like a book page
- show the home page as a printed sheet with close pictures
- bring back the earlier home page with clear close pictures
- tell how proof links operate
- write the storyboard of the showcase film
- tell how the PDF reader operates
- tell how the animations operate
- tell how the new library operates
- tell how the form for export profiles operates
- tell how the automatic saving operates
- tell how to cite in a local project
- tell how to write and record a scene of the film
- remove the picture of the old server document list
- write the heading of D308 as the others
- split a long sentence of the preflight
- name the guide without a link from the design book
- record the kept places of project windows
- tell about the headers of the tool windows
- draw the pictures of the site and the guide again
- tell about the house style of an organization
- tell about the quote checker
- tell about the book index, the new label names and focus mode
- tell about highlights and notes in the library
- tell about the EPUB export
- tell about covers and the checks for the printer
- show the cover, the book index and the notes in pictures
- tell about sources, transcription and open problems
- tell about sources in the project, scans, and Export all
- show neutral folder names in the picture of the Home tab
- tell about earlier versions, all open tickets, and headings
- show a source next to the text and the earlier versions
- tell about the writing keys, images, size, and high contrast
- describe the settings and the image dialog


### Tests
- correct the faults that CI found in the new features
- use plain values in the lookup tests
- find the home page by its title
- draw the new panels of the library
- draw the export form and the two sections of Publish
- record the scenes of the film as pictures
- draw the search popup and the editor tabs
- look for the panel title and the first settings section
- cover the scratchpad, the requests and the views of the windows
- draw the settings search, the notifications and a figure
- draw the notice and the notifications in a function of their own
- call the new library routes and leave the film out
- cover more changes of the export profiles


### Build and CI
- build the Intel macOS package on an Intel runner
- record the scenes of the film on request
- keep the Rust cache when the lint and test job fails
- update kurbo to 0.13.2
- update toml_edit to 0.25.22
- update zip to 9.10.0
- send the server image again after a failed attempt


### Other changes
- replace cards and colored labels with plain lists
- **release:** 0.4.6

## 0.4.5 (2026-12-21)

### New functions
- **ui:** use the Islands colors and add the Adwaita colors
- **app:** draw the icon in the blue of the Islands colors
- **app:** choose the color scheme in the Presswork menu
- **app:** show the panels as islands
- **ui:** show the selected tab with an accent line
- **app:** open the panels from icon strips at the window edges
- **preview:** show the toolbar in two rows in a narrow pane
- **ui:** show slim scrollbars without a track
- **typst:** read a table from the source and write it back
- **app:** add a table builder
- **app:** set the column widths in the table builder
- **app:** merge cells in the table builder
- **typst:** read and write the set rules of a page design
- **app:** add a page design dialog
- **app:** add a math builder
- **app:** set the title and the running head in the page design
- **app:** add the Vim keys to the editor
- **ui:** keep the block cursor of the Vim keys steady
- **app:** set the styles of lists in the page design
- **library:** read bibliographies and keep their entries
- **app:** import bibliographies into the library
- **app:** open numbers and web links from chat, tasks, and tickets
- notify people about replies in chat threads
- **library:** import the good entries of a BibTeX file
- make actions clearer and hide the empty workspaces
- add a narrow layout and an install button for Typst


### Corrections
- **ui:** make the text of badges readable in the Islands colors
- **app:** give the macOS icon the pixels of its own renderer
- **app:** open and close the right pane with one message
- **app:** show only the strip icons that apply in administration
- **app:** show the title of the History panel one time
- **app:** show the full frame of each compared page
- **editor:** keep the line numbers in the editor
- **ui:** draw the cards in a panel without a shadow
- **app:** send the messages of the table builder to their function
- **ui:** give the checkboxes a clear border
- **ui:** remove an attribute that the lints refuse
- **app:** make the hint for merged cells shorter
- **app:** correct the lints and a test of the page design
- **editor:** correct the lints of the Vim keys
- **library:** put the translators in the bibliography
- **library:** correct the lints and the tests of the import
- **app:** give the links of messages their own function


### Code structure
- **editor:** draw the line numbers in their own function
- **app:** put the rendered pages in their own function
- **app:** split the line of an edition in the library
- **library:** simplify the reader of single entries


### Documentation
- add D275, the look of JetBrains Islands
- tell when the icons at the top of the strips hide
- show sample projects in the picture of the Home tab
- split a long sentence about the import


### Tests
- cover undo groups, comparisons, and suggestions more fully
- **preview:** load the icon font for the toolbar widths
- **app:** render two screens with the Adwaita colors
- **app:** render the Home tab with projects that are there
- **app:** borrow the example of the math builder
- **editor:** use clear names in the test of the block cursor
- **server:** let a chat answer come after a notification


### Other changes
- **release:** 0.4.5

## 0.4.4 (2026-12-21)

### Performance
- **app:** keep less of the old compilations in memory


### Documentation
- add D272 and tell what the performance job measures


### Tests
- measure search, the preview, and memory with large books in CI
- measure the preview with a book of 300 pages


### Build and CI
- fail the coverage job when the coverage is below its floor
- update install-action and upload-pages-artifact
- keep resvg on the version that Typst uses
- run mutation tests for the core crates each week
- fail the performance job when a result is above its limit


### Other changes
- **release:** 0.4.4

## 0.4.3 (2026-12-21)

### New functions
- **server:** list the open tasks of a person in all projects
- **app:** show your tasks from all projects in the Plan workspace
- add comments to tasks


### Documentation
- add D269 and the list of your tasks to the guide
- tell that CI does not measure the performance limits yet
- add D270 and comments on tasks to the guide
- make the sentences of the design book and the guide shorter


### Tests
- use a fixed closed port for a server that does not answer


### Other changes
- **release:** 0.4.3

## 0.4.2 (2026-12-18)

### New functions
- **server:** add --message to write a ready invite or reset message
- **app:** open presswork:// invite links in the server dialog
- **app:** add the invite link to the invite message
- **server:** copy each scheduled backup to S3-compatible storage
- **app:** show the off-site backup copies on the Server page
- **app:** set the assignee, state, and due date of a task
- **server:** tell a person about a new task in the inbox


### Corrections
- **app:** name the server dialog buttons without the first person


### Documentation
- add D263 and the server message to the guide
- add D265 and the invite link to the guide
- shorten sentences and spell out abbreviations in the guide
- shorten sentences in the contributor pages
- shorten design book sentences and add D267
- add D264 and the off-site backup copies to the guide
- add D268 and the task details to the guide
- describe live protocol 7


### Build and CI
- **packaging:** open presswork:// links on Windows and Linux
- **deps:** update lettre and serde_json for security advisories
- **deps:** update ab_glyph to build with the new font parser
- update install-action and setup-flyctl
- update the Ubuntu image of the server
- **deps:** update tokio, rustls, loro, and other crates
- update install-action to 2.91.2


### Other changes
- **release:** 0.4.2

## 0.4.1 (2026-12-07)

### New functions
- **app:** always show the server connection in the status bar
- **app:** copy an invite message and paste it to join
- **site:** link each download to the newest release file


### Corrections
- **app:** split two English messages that were on one line


### Documentation
- add D261 and the server connection to the guide
- add D262 and the invite message to the guide
- add D266 and the download links to the install guide


### Build and CI
- bump taiki-e/install-action from 2.90.10 to 2.90.11


### Other changes
- **release:** 0.4.1

## 0.4.0 (2026-12-04)

### New functions
- **api:** add the server administration types
- **server:** add server administrators and the server routes
- **client:** read and manage the server as a server administrator
- **app:** show the server pages to server administrators
- **project:** make an existing Typst folder a project
- **app:** write a crash report and add it to the support bundle
- **app:** offer a project for a Typst folder and a bundle after a crash
- **app:** let administrators make a project in the server dialog
- **app:** tell at start when a newer release is available
- **client:** add sign_out to end the current session
- **app:** keep the server session in the system credential store
- **typst:** export a profile with an installed Typst program
- **typst:** add an analysis of the source text without a document
- **app:** export and complete with a pinned Typst version
- **server:** send invites and reset tokens by email
- **app:** ask for a reset token and tell about emailed tokens
- **client:** list and end sessions and access tokens
- **app:** show the sessions and access tokens of the account
- **server:** let a user change the password and end other sessions
- **client:** change the password of the account
- **app:** change the password in the Account panel
- **server:** send a summary email of unread notifications
- **client:** change the settings of the account
- **app:** choose the summary email in the Account panel
- **api:** add chat replies and threads to live protocol 6
- **server:** store chat replies and send the replies of a thread
- **app:** open the thread of a chat message and reply in it
- **api:** add the read message and the unread count of a joined channel
- **server:** keep the last read time of each person in each channel
- **app:** show the unread chat count on the chat button
- **api:** add private channels and the request to add channel members
- **client:** make private channels and add their members
- **server:** keep private channels only for their members
- **app:** make private channels and add a person to them
- **api:** tell a person that a channel is no longer theirs
- **client:** remove a member from a private channel
- **server:** remove members from private channels
- **app:** leave a private channel and remove a person from it
- **api:** add the request for a chat message over HTTP
- **client:** post a chat message over HTTP
- **server:** take chat messages over HTTP
- **app:** keep chat messages for later when the server is offline
- **server:** send chat mentions to the inbox
- **client:** get chat notifications with the inbox
- **app:** open the chat channel from a chat notification
- **api:** add files to chat messages
- **server:** send and get files in the chat
- **client:** send and get chat files
- **app:** attach and save files in the chat
- **api:** add two-factor sign-in types and the code in SignIn
- **server:** add two-factor sign-in with TOTP and recovery codes
- **client:** send the sign-in code and turn two-factor on or off
- **app:** ask for the sign-in code and set up two-factor sign-in


### Corrections
- **server:** write a command error as one plain line
- **server:** send a new direct conversation to clients of protocol 5


### Documentation
- describe server administrators
- describe existing folders and crash reports
- describe the real-server check and making a project
- show Sign out in the server dialog image
- add D246 for exports with a pinned Typst version
- add D247 for server email
- **site:** use plain words and a calmer style on the home page
- remove process words and fix headings in the decisions
- add D249 and the account panel to the guide
- add D250 and the password change to the guide
- add D251 and the summary emails to the guide
- add D252 and chat replies to the guide
- add D253 and the kept unread counts to the guide
- add D254 and private channels to the guide
- add D255 and leaving a private channel to the guide
- add D256 and waiting chat messages to the guide
- add D257 and chat mentions to the guide
- add D258 and files in the chat to the guide
- add D259 and two-factor sign-in to the guide
- add D260 and the Fly server to the guide


### Tests
- **client:** add a smoke test for a team on a real server
- **client:** lock the dependencies of the smoke test
- **server:** give the mentioned person a unique name
- use port 1 for a server address that does not answer


### Build and CI
- build the Linux programs on Ubuntu 22.04 for glibc 2.35
- **deps:** update sha2 and pin-project-lite, both yanked
- sign Windows and macOS packages when the secrets exist
- stop the OCR job after 20 minutes
- **fly:** add the Fly server and deploy it for each release


### Other changes
- **release:** 0.4.0

## 0.3.0 (2026-11-30)

### New functions
- **app:** show the home tab with the recent projects
- **app:** keep the scratchpad and open it from the home tab
- **app:** open a folder or a file from the command line
- **app:** send a second start to the Presswork that runs
- **packaging:** offer Presswork for Typst files and project folders
- **sync:** give stable cursors for positions in the text
- **server:** relay the presence of each person in a document
- **ui:** add a color for each person on a document
- **editor:** show remote cursors and keep the view after remote edits
- **app:** show the other persons in a document and follow their view
- **server:** keep tickets with text anchors and comments
- **client:** list, open, answer, and resolve tickets
- **editor:** mark the text of a ticket with a tint
- **sync:** give an end cursor that keeps out text typed after it
- **app:** add, answer, and resolve tickets on the selected text
- **text:** compare two texts line by line
- **sync:** give the text of a document at a saved point
- **server:** save revisions of a project and give the text at each
- **client:** list, save, and read revisions
- **app:** save revisions and compare the document with a revision
- **server:** give the edit steps of a document and the text after each
- **client:** read the edit steps and the text after a step
- **text:** give the line replacements that change one text into another
- **ui:** add a slider style with an accent rail and handle
- **app:** step through the edit history and restore a step
- **server:** add ticket assignees and an inbox of ticket notifications
- **client:** read members and notifications and assign tickets
- **ui:** add a choice style for pick lists and their menus
- **app:** assign tickets and show the inbox with an unread count
- **app:** suggest members after @ in ticket and reply fields
- **typst:** compare the pages of two documents and mark the changes
- **app:** compare the typeset pages of a revision in the History tab
- **server:** number tickets and tasks and find a number with backlinks
- **client:** find a ticket or a task by its number
- **typst:** find the comments of a Typst text
- **editor:** add a reference mark with a solid line
- **app:** show number cards, open references, and list backlinks
- **typst:** find the citation keys of a Typst text
- **app:** show the related tickets, references, and citations
- **api:** add chat channels and a channel on chat messages
- **server:** keep chat messages in channels of an organization
- **client:** list and make chat channels
- **app:** show chat channels with unread counts and add a channel
- **api:** add direct channels and ChannelAdded in live protocol 5
- **server:** keep direct conversations for their members only
- **client:** open a direct conversation with members
- **app:** list direct messages and message a person from the chat
- **app:** keep ticket and task changes in a queue when offline
- **app:** send the offline queue after each connection
- **api:** add the types to manage members and invites
- **server:** add backups, restore, and member administration
- **client:** add the requests to manage members and invites
- **app:** add the members dialog and the support bundle
- **api:** add audit events and the name of a joined user
- **server:** record the admin actions in an audit log
- **client:** accept invites, reset passwords, and read the audit
- **app:** join with an invite, reset a password, and show activity
- **server:** make a backup each day and keep the last files
- **api:** add the overview of an organization
- **server:** give administrators the overview of the organization
- **client:** read the overview of an organization
- **app:** show administration as a panel with sections


### Corrections
- **editor:** show the full name in the label of a remote cursor
- **app:** show the support bundle time in whole seconds
- **app:** tell that exports need the built-in Typst


### Code structure
- **language:** remove the unused add of all dictionaries
- **api:** share the rule for number references with the server
- **ui:** share the dialog and small buttons
- **app:** use one Escape handler and the shared buttons


### Documentation
- **design:** describe the first home dashboard
- **design:** describe the scratchpad
- **design:** describe the coverage floor
- **design:** record the coverage floor of 95
- **design:** keep hayro on the version that typst uses
- describe the start path argument
- describe one Presswork for each user
- describe the file associations of the installers
- describe presence and follow mode
- describe tickets with text anchors
- describe revisions of server projects
- describe the history slider
- describe ticket assignees and the inbox
- describe mention suggestions in the tickets panel
- describe the page compare of a revision
- add a home page with screenshots and downloads
- add a user guide for the desktop app and the server
- link the guide from the readme, the book, and the server
- describe ticket and task numbers and backlinks
- describe the related panel
- describe chat channels
- describe direct messages
- describe the offline queue
- describe backups, members, and the support bundle
- describe invites in the app, the audit log, and daily backups
- describe the administration panel


### Tests
- **app:** render the home tab
- **api:** check the debug text of each live message
- **editor:** cover the key map and more mouse events
- **app:** run tasks against a local test server
- **app:** cover the dictionary and Typst downloads
- **app:** sign in to a local test server
- **app:** send library changes to a local test server
- **app:** get packages from a local test server
- **typst:** run a fake Typst program
- **ui:** cover the disabled, pressed, and surface styles
- **cli:** check the text of each problem and error
- **toolchain:** cover the download and unpack errors
- **server:** check the status and code of each error
- **app:** accept the lowercase folder name of the Linux socket
- **app:** render the presence of two persons
- **app:** render the tickets panel
- **app:** render the history and a comparison
- **app:** render the edit history slider
- **app:** render the inbox and an assigned ticket
- **app:** render a mention suggestion in the tickets scene
- **app:** render the page compare of a revision
- **app:** render a ticket number and its backlink
- **app:** render the related panel
- **app:** render the chat channels
- **app:** render a direct conversation in the chat
- **app:** render the offline queue
- **app:** render the invite form
- **server:** accept chat messages of two channels in any order


### Build and CI
- measure line coverage with a floor
- raise the coverage floor to 93.5
- raise the coverage floor to 95
- skip hayro 0.x jumps until typst uses them
- bump ubuntu image digest in /packaging/server (#11)
- bump postgres 17-alpine digest in /packaging/server (#12)
- bump taiki-e/install-action from 2.90.6 to 2.90.8 (#13)
- **deps:** bump the cargo group with 8 updates (#14)
- build the site from the home page, the guide, and the book
- **deps:** update lzma-rust2 to 0.26.0
- update taiki-e/install-action to 2.90.10


### Other changes
- **release:** 0.3.0

## 0.2.0 (2026-11-28)

### New functions
- **text:** keep the suggestions of other persons on undo and redo
- **editor:** apply the suggestions of remote changes
- **sync:** keep suggestions as marks in the Loro document
- **app:** keep the suggestions of server documents
- **app:** add suggestion mode to server documents
- **app:** compile with the unsaved text of other open files
- **app:** edit each file of a project from the files panel
- **typst:** read installed packages from the Typst package folders
- **typst:** give page sizes and page keys without page images
- **app:** make a new project from the menu
- **app:** make, rename, and delete files in the files panel
- **app:** show editor help and proofreading in each open file
- **typst:** ask a downloader for missing preview packages
- **toolchain:** download and unpack Typst Universe packages
- **app:** download imported packages in the app and the CLI
- **toolchain:** search the package index and read package READMEs
- **typst:** give the package of a definition in a package
- **app:** search Typst packages and read their READMEs
- **typst:** build a reference of the Typst library for the docs
- **app:** show the Typst documentation next to the editor
- **typst:** render the examples of the reference
- **app:** show the results of the examples in the Docs tab
- **typst:** find the paths to a renamed file
- **app:** change the paths to a renamed file in the project
- **app:** rename and delete images in the files panel
- **app:** open the personal dictionary from the menu
- **app:** move deleted files to the trash of the system


### Corrections
- **app:** ask about unsaved changes before another project opens
- **app:** keep the side panels at their width when both show
- **preview:** let render_now draw the pages of an unfinished render


### Performance
- **app:** compile without page images and draw the pages on demand
- **app:** run the QA report, the grid, and preflight off the UI thread


### Documentation
- **design:** describe suggestions in server documents
- keep the command-line tool out of the release packages
- **design:** describe page images on demand, packages, and files
- **design:** describe new projects and file actions
- **design:** describe package downloads, the docs, and the packages
- **design:** tell when Presswork connects to packages.typst.org
- **design:** describe the results of the documentation examples
- **design:** describe the paths after a rename
- **design:** describe files that are not text in the files panel
- **design:** describe the command for the personal dictionary
- **design:** describe deletes to the trash of the system


### Tests
- **app:** render suggestions in a server document
- **typst:** time the compile and the page images of a large book
- **typst:** time the first pages, the changed pages, and the checks
- **typst:** time the page point of the cursor
- **app:** render the packages pane and answer the unsaved question
- **toolchain:** check the index and a package of the real server
- **app:** render a docs page with an example
- **app:** render the files panel with a selected image
- **app:** check a real move to the trash of the system


### Build and CI
- **deps:** update sha2 to 0.11.1


### Other changes
- **release:** 0.2.0

## 0.1.0 (2026-11-23)

### New functions
- **app:** open main window with workspace bar
- **app:** add research and translate workspaces
- **log:** add log entries, levels, and areas
- **log:** keep recent log entries in a store with watchers
- **log:** filter log entries by level and text
- **log:** capture tracing events and remove secret values
- **log:** format log entries as json lines
- **log:** write log entries to rotated json files
- **log:** set up logging with level changes at run time
- **app:** start logging when the application starts
- **ui:** add font size tokens
- **app:** add a log panel with live entries
- **ui:** add editorial color tokens with contrast checks
- **ui:** add light and dark themes from the tokens
- **ui:** bundle inter, jetbrains mono, and lucide fonts
- **ui:** add type scale, icons, and style functions
- **app:** apply the themes, the fonts, and the system mode
- **logs:** restyle the log panel with columns and level badges
- **app:** restyle the top bar, the main area, and the status bar
- **app:** show the error and warning counts in the status bar
- **text:** add the text buffer with lines and positions
- **text:** add change sets that apply edits and map positions
- **text:** invert, compose, and map change sets
- **text:** add selections that map through changes
- **text:** add the undo history, transactions, and the document
- **ui:** bundle the bold and italic JetBrains Mono faces
- **ui:** add editor and syntax colors with contrast checks
- **text:** find the line of a position and the line bounds
- **text:** give the index of the primary selection range
- **editor:** add editor commands on the text model
- **editor:** add Typst syntax colors with incremental parsing
- **editor:** add the editor widget with wrapping and scrolling
- **app:** show the editor in the Write workspace
- **typst:** add the embedded Typst engine with overlays and renders
- **typst:** add compile jobs and a scheduler for one job at a time
- **ui:** add a paper style with a rule and a soft shadow
- **preview:** add the page preview with zoom and a problem banner
- **typst:** accept a world without a date
- **app:** compile the scratch text and show its pages beside the editor
- **project:** add the project manifest and the project file list
- **typst:** read project files, with overlays for open documents
- **app:** open project folders and save the main file
- **ui:** add a notice button style with a hover tint
- **preview:** let a click on the problem banner show the problem
- **editor:** underline marked ranges such as diagnostics
- **app:** underline diagnostics and move to the first error
- **toolchain:** choose the Typst engine for a project pin
- **toolchain:** find the Typst release file of each platform
- **toolchain:** read the list of Typst releases from GitHub
- **toolchain:** calculate file digests and read known digests
- **toolchain:** install Typst versions from verified archives
- **toolchain:** download and install Typst releases from GitHub
- **project:** write the Typst pin into the manifest
- **typst:** tell the version of the embedded Typst engine
- **app:** select and install Typst versions from the status bar
- **toolchain:** add the digests of Typst 0.11.0 to 0.13.1
- **typst:** compile with a managed Typst program
- **app:** preview pinned projects with the pinned Typst program
- **typst:** stop Typst programs that run too long or are not needed
- **preview:** add a button that moves the preview to its own window
- **app:** open the preview in its own window
- **server:** read the server configuration
- **server:** add the live check and the OpenAPI description
- **server:** connect to PostgreSQL and report when it is ready
- **server:** keep users with Argon2id password hashes
- **server:** sign in and keep a session for each device
- **server:** add invite links and password reset links
- **server:** accept invites and reset passwords through the API
- **server:** add commands for organizations, invites, and resets
- **domain:** check the permissions of the two roles
- **api:** add the types for projects and tasks
- **server:** keep projects and tasks in PostgreSQL
- **server:** add the routes for projects and tasks
- **ui:** add the tokens and styles of the window frame
- **app:** draw the top bar and the window buttons
- **app:** add the Presswork menu to the top bar
- **app:** give the detached preview its own top bar
- **app:** ask before changes that are not saved are lost
- **app:** show only the tab icons in a narrow window
- **sync:** add the Loro text document
- **api:** add the messages of the live protocol
- **domain:** let members edit the documents of projects
- **server:** keep documents and their updates in PostgreSQL
- **server:** add the routes for documents
- **sync:** load stored updates and merge updates without a diff
- **client:** add the live connection to the server
- **server:** add the live WebSocket for document sync
- **text:** give the changes of undo and redo to the caller
- **editor:** give the changes of each action and apply remote changes
- **client:** add the HTTP client for sign-in, projects, and documents
- **app:** connect to a server and edit a document live
- **server:** add the chat of organizations to the live WebSocket
- **app:** add the chat panel for the organization of the document
- **client:** list, make, and change the tasks of a project
- **app:** show and complete the tasks of the server project
- **app:** show the tasks in progress
- **domain:** add the permissions for the library
- **api:** add the types of the library
- **ocr:** read the text layer of the pages of a PDF file
- **search:** index and search the pages of library files
- **library:** check and propose citation keys
- **server:** keep library works and files, and search their pages
- **client:** list, add, upload, and search library works
- **library:** write the Hayagriva bibliography of the works
- **app:** add, find, and cite library works in the Research workspace
- **ocr:** count the pages of a PDF file
- read uploaded library files in background jobs
- **api:** add page ranges for printed page numbers
- **library:** compute the printed page numbers of a file
- **ocr:** read the page labels of a PDF file
- add editions with one standard edition to the library
- add page maps with printed page numbers
- **server:** limit failed sign-ins per email and client address
- **server:** add personal access tokens
- **ocr:** add the OCRmyPDF and ocrs engines behind one trait
- **server:** run OCR on library pages without a text layer
- **app:** add the pilcrow icon and the application ID
- **typst:** add jumps between source positions and page points
- **preview:** report clicks on pages and mark page points
- **editor:** give the editor view an ID for the keyboard focus
- **app:** jump between the source and the pages
- **typst:** give tooltips and completions at a source position
- **editor:** report hovered text and show a tooltip
- **app:** show Typst tooltips in the editor
- **editor:** replace a range and select a part of the new text
- **editor:** show a completion list with keys and clicks
- **app:** complete Typst code in the editor
- **typst:** find the definition of an item at a source position
- **editor:** ask for the definition with F12 and Ctrl+click
- **app:** go to the definition of a Typst item
- **typst:** give the headings and the labels of the document
- **app:** give the kind and the page of a label in completions
- **ui:** add a style for the items of a list
- **app:** show the outline of the document beside the editor
- **text:** find the matches of a query
- **editor:** show the matches of a search
- **editor:** replace many ranges in one undo step
- **app:** find and replace text in the editor
- **editor:** edit the text with many cursors
- **editor:** add cursors with keys and Alt+click
- **editor:** hide the folded lines of the text
- **editor:** fold headings and blocks with the gutter and keys
- **preview:** show facing pages as spreads
- **preview:** show page thumbnails beside the pages
- **typst:** render the bleed of the pages on request
- **preview:** show the bleed and the trim line as guides
- **typst:** export pages to PDF, PNG, and SVG
- **project:** read export profiles from the manifest
- **typst:** find images with low resolution or without alt text
- **typst:** compile a document without page images for exports
- **project:** give the file name pattern of an export profile
- **app:** export the document from the Publish workspace
- **project:** give the export profiles and the output rule of a project
- **typst:** write the files of an export profile into the project
- **typst:** give diagnostics the file of their source
- **cli:** build and check projects from the command line
- **project:** give export profiles a page size and a color rule
- **typst:** check fonts, glyphs, page sizes, and colors
- **project:** write export profiles as JSON
- **typst:** write a build report with each export
- **typst:** find widows, orphans, stacked hyphens, and loose lines
- **app:** list the layout problems in the Typeset workspace
- **cli:** list the layout problems in check
- **language:** check the spelling of words with Hunspell dictionaries
- **language:** skip dictionary lines that do not parse
- **toolchain:** install LibreOffice dictionaries with checked digests
- **typst:** find misspelled words with the language of the layout
- **editor:** draw spelling marks as dotted lines
- **language:** add a project word list for spelling
- **app:** mark misspelled words in the editor
- **app:** download dictionaries in the Toolchains panel
- **cli:** check the spelling in check
- **language:** find text that the house style rules do not permit
- **typst:** find house style problems in the prose of the document
- **app:** mark house style problems and show their messages
- **app:** show corrections for spelling and house style with Ctrl+.
- **cli:** check the house style in check
- **app:** add a misspelled word to the word list with Ctrl+.
- **typst:** give each problem its area on the page
- **preview:** mark problems on the pages
- **app:** show QA and preflight problems on the preview pages
- **app:** show the preview beside the QA list in the Typeset workspace
- **preview:** keep the place on the pages when the view changes
- **app:** keep the preview place when the workspace or window changes
- **project:** read the baseline grid from the manifest
- **typst:** check that body lines are on the baseline grid
- **preview:** show the baseline grid with the guides
- **app:** give the baseline grid of the project to the preview
- **typst:** take the limits of the QA report from the manifest
- **app:** add a misspelled word to the personal dictionary
- **text:** keep suggestions in the document and its history
- **editor:** record edits as suggestions in suggestion mode
- **editor:** draw, accept and reject suggestions
- **app:** keep open suggestions in a sidecar file
- **app:** compile the preview with the suggestions
- **api:** give the name of the user with a new session
- **app:** turn suggestion mode on and off
- **app:** accept and reject suggestions with Ctrl+.
- **app:** show the author and time of a suggestion


### Corrections
- **ci:** read commit subjects before the release check
- **ci:** move the nightly tag through the API
- **ci:** create release tags through the API
- **text:** return an error when compose splits a character
- **app:** show at least one millisecond for a compilation
- **preview:** keep zoomed pages at full size and scroll both ways
- **ui:** use the JetBrains Mono faces without ligatures
- **ui:** make a disabled primary button look quiet
- **sync:** give no update when the version has all the changes
- **app:** keep the chat when a local project opens
- **app:** center the content of the top bar vertically
- **server:** stop on SIGTERM as on Ctrl+C
- **ocr:** stop the child processes of OCRmyPDF at the time limit
- **preview:** draw the page mark above the page image
- **preview:** let the marked text show through the mark
- **typst:** keep the separators of the profile in the report path
- **editor:** show the text of tooltips and completion details
- **project:** keep the exact value of a length
- **project:** give a length in points without a rounding error
- **app:** give the account name to suggestions after a sign-in


### Code structure
- **text:** walk the runs of a change set in one place
- **app:** use the shared export of profiles
- **typst:** share the preflight of all export profiles
- **preview:** use the Typst severity for problem marks


### Documentation
- add documentation book and STE style guide
- **contributing:** add workflow guide
- **contributing:** add code style
- **design:** add product overview
- **design:** add architecture
- **design:** add typst engine design
- **design:** add toolchain design
- **design:** add editor and preview design
- **design:** add collaboration model
- **design:** add server design
- **design:** add domain model
- **design:** add interface design
- **design:** add security design
- **design:** add quality strategy
- **design:** add delivery design
- **design:** add roadmap
- **design:** add decision log
- add readme
- add contribution guide
- add security policy
- correct STE word use
- **contributing:** add library, chat, and release terms to dictionary
- use ticket, issue, edition, and work with one meaning each
- **design:** add connections between all parts
- **design:** add team library with editions and OCR
- **design:** add task views, planning, and tracking
- **design:** add editorial tools
- **design:** add production, assets, and clearances
- **design:** add chat, inbox, portal, and submissions
- **design:** add cli, plugins, and opt-in ai assistance
- **design:** add windows, research, and translate to interface
- **design:** add two-factor sign-in and encrypted projects
- **design:** add product quality limits and rules
- **design:** split the domain into area crates
- **design:** add new areas to domain model
- **design:** add release train, nightly builds, and updater
- **design:** plan milestones for the full scope
- **design:** record decisions 27 to 51
- correct STE word use in new chapters
- update readme for the full scope
- **design:** describe tags from the release train
- **design:** add ai assistance, gateway, and mcp design
- **design:** add typesetting tools and pdf lift
- **design:** add structure board, content blocks, and variants
- **design:** add contacts and contracts
- **design:** add logs, build reports, and support bundles
- **design:** add server operations
- **design:** add proof collation and editorial checks
- **design:** add similarity check and citation styles
- **design:** add print plans, jats, and orcid
- **design:** add email bridge, watermarks, and phone portal
- **design:** add follow mode, history slider, and co-publishing
- **design:** add two-way calendar sync
- **design:** add vim mode and support for all scripts
- **design:** add home dashboard and os integration
- **design:** add sessions and devices
- write digital signature for cryptographic signatures
- **design:** put marketing outputs out of scope
- **design:** add contacts, mcp, and lift crates
- **design:** add contacts, blocks, and variants to domain model
- **design:** plan milestones for ai, operations, and new tools
- **design:** record decisions 52 to 76
- **contributing:** add terms for new functions
- update readme for new functions
- correct STE word use in new sections
- **design:** add log crate and log file details
- **design:** add the visual design and decisions D77 to D80
- **design:** add design review renders and log counts
- **design:** add the design system to milestone 1
- **design:** let milestones set the minor version (D81)
- **design:** record the text model decisions D82 to D84
- **design:** describe the editor widget and decisions D85 to D88
- **security:** record the quick-xml advisory exceptions
- **design:** describe the preview, engine limits, and D89 to D90
- **design:** describe projects, the manifest, and D91 to D92
- **design:** record the review and the toolchain decisions
- **design:** describe the toolchain manager of milestone 1
- **design:** use one Typst version for the preview and the exports
- **design:** record the server decisions of milestone 1
- **design:** describe the server settings and the test database
- **design:** record the crate decisions for server accounts
- **design:** describe accounts, sessions, and links of the server
- **design:** record the task permissions and the due dates
- **design:** describe the projects and tasks of the server
- **design:** record the decisions for the top bar
- **design:** describe the top bar and the Presswork menu
- **design:** record the decisions for live sync
- **design:** describe documents and the live sync protocol
- **design:** record the decisions for co-editing in the desktop
- **design:** describe server documents in the desktop
- **design:** record the decisions for the chat
- **design:** describe the chat of milestone 1
- **design:** record the decision for tasks in the desktop
- **design:** describe the tasks in the desktop
- **design:** record the library slice of milestone 1
- **design:** describe the library in the Research workspace
- **design:** record the decisions for upload jobs
- **design:** record the library depth and hardening decisions
- **design:** describe the editions of library works
- **design:** describe the page maps of editions
- **design:** describe the sign-in limits
- **design:** describe personal access tokens
- **design:** describe OCR on the server
- **design:** describe the installers and the application icon
- tell how to install Presswork from the releases
- **design:** describe the server deployment and its decisions
- tell how to install the server
- **design:** record the process group of each OCR run
- **design:** describe the check of the systemd installation
- **design:** tell the build system of the Linux packages
- **design:** record the Dependabot rules of the server images
- **design:** describe the OCR check of the server packages
- **design:** describe the jumps between source and pages
- **design:** describe tooltips and completion
- **design:** describe go to definition
- **design:** describe the outline and the labels
- **design:** describe find and replace
- **design:** describe many cursors
- **design:** describe folding
- **design:** describe spreads and thumbnails
- **design:** describe the guides of the preview
- **design:** keep the text area guide for later
- **design:** describe export profiles and preflight
- **design:** describe the command-line tool
- **design:** describe the full preflight and build reports
- **design:** describe the typesetting QA report
- **design:** describe the spell checker and the dictionaries
- **design:** describe the house style and the corrections
- **design:** describe how to add a word to the word list
- **design:** describe the problem marks in the preview
- **design:** describe the preview in the Typeset workspace
- **design:** describe how the preview keeps its place
- **design:** describe the baseline grid check
- **design:** describe the limits of the QA report in the manifest
- **design:** describe the personal dictionary
- **design:** describe suggestion mode


### Tests
- **app:** add design review renders of the main screens
- **ui:** check the contrast of badge text in each tone
- **ui:** read the font names with skrifa, not ttf-parser
- **app:** render each screen in the mode of its theme
- **app:** render the error state of the Write workspace
- **app:** render more states for design reviews
- **app:** render the Toolchains panel for design reviews
- **toolchain:** check the real list of Typst releases on request
- **toolchain:** install a real Typst release on request
- **app:** render a project whose Typst version is missing
- **app:** render the color problems of the Publish workspace
- **app:** render the Typeset workspace
- **app:** render suggestion mode
- **preview:** make the mark tests safe on a slow computer


### Build and CI
- add workflow for format, lints, tests, and docs
- add pages workflow for documentation
- add dependabot configuration
- add release workflow
- limit unmaintained crate checks to direct dependencies
- move platform builds into a reusable workflow
- add nightly build workflow
- add two-week release train
- add a tested script that calculates the next version
- bump only the patch version before 1.0
- optimize dependencies in dev builds for fast tests
- add a workflow that calculates digests of older Typst releases
- mark the digest scripts as executable
- run the database tests on PostgreSQL
- **deps:** update jiff to 1.0
- run the OCR tests with the real engines
- make MSI, DMG, DEB, RPM, and AppImage installers
- build the Linux packages on Ubuntu 24.04
- **server:** add the Dockerfile, Compose file, and systemd unit
- check and publish the server archive and image
- install the server archive with systemd in the build workflow
- ignore new Ubuntu releases and PostgreSQL major versions
- check OCR of a scanned page in the server image and service
- draw the interface tests with the tiny-skia renderer
- update taiki-e/install-action to 2.90.6 (#8)
- **deps:** update 7 crates of the cargo group (#9)
- **deps:** update url to 2.5.9 for RUSTSEC-2026-0592


### Other changes
- set up cargo workspace
- add git hooks for fmt, clippy, and commit messages
- add apache 2.0 license
- add cargo-deny configuration
- add git-cliff configuration
- add issue templates
- add pull request template
- add version bump rules to git-cliff configuration
- **release:** 0.1.0

