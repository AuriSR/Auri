<a id="Applications"></a>

# Applications

Auri reads every program that offers accessibility information, through the accessibility bus (AT-SPI): programs made with GTK, Qt and wxWidgets, web browsers, LibreOffice, and more.
This section describes what Auri does especially for some programs.
Terminals are described in [Terminals](text.md#Terminals) and, for tables, long output and programs that draw the screen, below.

<a id="WorkingInTerminals"></a>

## Working in Terminals

What Auri says of a terminal by itself is described in [Terminals](text.md#Terminals). This section is about what you can do there with keys of Auri, and about programs that draw the screen.

<a id="TerminalTables"></a>

### Table Mode

Many commands write tables: `docker ps`, `ps`, `df`, `vmstat`, `ls -l`. With table mode on, you move in them by row and column, and a column is said with its header.

| Name | Key | Description |
|---|---|---|
| Table mode in terminals | Auri+Alt+T | Switches table mode on or off. Switched on, it says the size of the table nearest to where you are, and its first cell: "Table mode on, table with 2 rows and 5 columns. CONTAINER ID 3f2a". |
| Next column, previous column | Control+Alt+Right Arrow, Control+Alt+Left Arrow | Moves by column. Says the header, then the cell: "IMAGE nginx:latest". |
| Next row, previous row | Control+Alt+Down Arrow, Control+Alt+Up Arrow | Moves by row. Says the cell alone. |
| First or last column, first or last row | Control+Alt+Home or End, Control+Alt+Page Up or Page Down | Moves to the edge of the table. |
| Read row, read column | Auri+Control+Alt+Left Arrow, Auri+Control+Alt+Up Arrow | Reads the whole row or column without moving. |
| Set column headers | Auri+Shift+C (laptop: Auri+Control+Shift+C) | The line you are on names the columns: "Column headers: fruit, color, taste". Pressed twice, forgets it. |
| Set row headers | Auri+Shift+R | The column you are in names the rows. Pressed twice, no column does. |

Auri finds the columns and the headers in the text itself:

* Where two lines name the columns, as in `vmstat -d`, both are said: "reads total", "writes total".
* Lists of names and values, such as `lscpu` or `/proc/meminfo`, are tables of two columns. As you move down the values, the name is said first: "MemFree 57306700 kB".
* The lines of a log, as `journalctl` writes them, have the columns Time, Computer, Program and Message. So you can move down the messages alone.
* Some commands write no headers. Auri knows the columns of many of them from the command you typed: `wc`, `du`, `mount`, `ip -br addr`, `git log --oneline`, `git status -s`, `lsusb`, `pacman -Q`, `uniq -c`, `grep -n`, and files such as `/etc/passwd`.
* A row that is wider than the terminal is one row.

Where Auri takes the wrong line for the headers, or finds none, go to the right line and set it with the key for column headers. Without headers a column is said by its number: "column 2". Text in which Auri finds no columns is no table: "No table".

A header that went off the top of the terminal still names the columns, also when table mode was off, as long as Auri saw it there. For `ps` it need not have been there at all: the columns of `ps aux | grep ssh` have their names. If the names are missing, scroll up once until the header shows.

The Auri Cursor goes along with the table keys. So you can read a cell by character or copy it, and the table keys go on from where you bring the Auri Cursor.

While table mode is off, these keys belong to the program in the terminal. Table mode is off when Auri starts.

<a id="TerminalQuiet"></a>

### Silence Until the Prompt

When a command writes more than you want to hear, press Auri+Alt+S. Auri says "Quiet until the prompt" and reads no more of it. Speech comes back by itself:

* when the command is done: Auri says the last line it wrote, and the prompt;
* when something is asked, such as "Proceed? [Y/n]" or a password: Auri says the question.

Press Auri+Alt+S again to hear the output again at once. Pressed at the prompt, it silences the next command. What you type is said as always.

In a connection to another computer (`ssh`), Auri knows the prompt only by its look: a line that ends in "$", "#", "%" or a similar mark.

<a id="TerminalRegions"></a>

### Quiet Regions

A line that keeps changing, such as a clock or a status line, can be kept quiet and read only when you want it.

| Name | Key | Description |
|---|---|---|
| Set or remove a quiet region in terminals | Auri+Alt+Q | The line the Auri Cursor is on is not read when it changes. For several lines, mark the first with Auri+F9 and bring the Auri Cursor to the last. Auri says "Quiet region, lines 3 to 5". Pressed on a quiet region, removes it. |
| Read the quiet regions in terminals | Auri+Alt+W | Reads what stands in the quiet regions now. |

A region is a place on the screen of that terminal: when the text scrolls, the region stays where it is. The line the caret is on is always read. Quiet regions last until Auri is closed.

<a id="TerminalProgress"></a>

### Progress

A bar or a percentage that a command writes over and over, as `curl`, `pip` and `cargo` do, is reported as [Progress bar output](settings.md#presentation.progress_bar_output) says: the percentage now and then, or tones. What the command writes above the bar is read. A mark that turns while a command works is not read.

<a id="TerminalPrograms"></a>

### Programs That Draw the Terminal's Screen

Many programs do not write lines one after another: they draw dialogs, menus, lists and panes, and show where you are with a bar of another color or a mark. Auri reads them by what they show. Nothing has to be started or set up for this; the setting [Read programs that draw the terminal's screen](settings.md#presentation.terminal_programs) switches it.

| When you | Auri says |
|---|---|
| open a dialog | Its title, "dialog", what it says, and what you are on in it: "Confirm, dialog. Pick fruit, a Apple, check box, checked". |
| move among its controls | The control: "Ok, button", "m Medium, radio button, checked, 2 of 3", "Your name, edit". |
| tick or clear a box | "checked", "not checked". |
| move in a list, a menu or a panel of files | The row the bar or the mark came to, and its place when all of the list shows: "3 Sound, 3 of 4". The name of a panel or menu is said when you come into it. |
| move the cursor in an editor or a pager | The line, word or character the cursor came to; the line that came into view when the text scrolled, or the page after Page Up and Page Down. |
| erase with Backspace or Delete where you write | What went, or the character that came to the cursor; also in a box with a cursor the program draws itself, such as that of the assistants for the command line. |
| leave the program | What it left written, and the prompt. |

What moves by itself on such a screen (meters, clocks) is not read. This is tested with dialog, whiptail, Midnight Commander, Vim, nano, less, fzf, htop, btop, lazygit, Ranger, Yazi and tmux.

What Auri cannot know:

* A program that shows where you are only by a slight change of color, or not at all, cannot be followed. Use the Auri Cursor there.
* When a program comes up with panes and no dialog, Auri does not guess which pane you are in until you press a key.
* In a Wayland session the colors of the screen cannot be seen; Auri then knows only the colors the terminal itself tells.
* A terminal that offers no accessibility information (kitty, Alacritty, foot, xterm) is not read.
* Ptyxis, the terminal of some newer GNOME desktops, tells screen readers nothing until you allow it. Run `gsettings set org.gnome.Ptyxis enable-a11y true` once, in another terminal or in the run dialog (Alt+F2). It works at once.

<a id="LibreOffice"></a>

## LibreOffice

Auri reads LibreOffice Writer, Calc and Impress with what NVDA does for Word and Excel and with Orca's ways where NVDA has none.
The status bar is read with Auri+End (Auri+Shift+End in the laptop layout): "Sheet 1 of 2 Default English (USA) Average: 5; Sum: 5 100%".

<a id="LibreOfficeCalc"></a>

### Calc

A cell says what it shows, then "selected" when more than one cell is selected, "has formula", "has comment", and its address: "7, has formula, B4", "blank, C4".
A merged cell says its range: "A6 through B6".
Text too long for its cell says how much: "1 character too long".
The address is said when [Cell coordinates](settings.md#formatting.cell_coordinates) is on.

What you select is said as it changes: "B4 7 selected", "Rows 2 through 4 selected".
With [Always speak selected spreadsheet range](settings.md#tables.spreadsheet_range) on, all of the selection is said each time.
Auri+Shift+Up Arrow (Auri+Shift+S in the laptop layout) reads all of the selection.

Moving to another sheet with Control+Page Down or Control+Page Up says its name and the current cell.
Typing in a cell echoes what you type.

| Name | Key | Description |
|---|---|---|
| Present the formula for the current cell | Auri+Alt+F | Says the formula of the cell, as it is written: "=SUM(B2:B3)". |
| Report comment | Auri+Alt+C | Says the comment of the cell, or "No comments". |
| Set column headers | Auri+Shift+C (laptop: Auri+Control+Shift+C) | Makes the cell the start of the column headers: "Set A1 as start of column headers". Pressed twice, forgets it. |
| Set row headers | Auri+Shift+R | Makes the cell the start of the row headers. Pressed twice, forgets it. |
| Read row | Auri+Control+Alt+Left Arrow | Reads the cells of the row that are on screen. |
| Read column | Auri+Control+Alt+Up Arrow | Reads the cells of the column that are on screen. |
| Switch between reading the table cell and the whole row | Auri+Control+F11 | Switches between "Speak cell" and "Speak row". |

Headers you set are said as you move to another row or column ("Item, Pens, A2"), as the [Headers](settings.md#formatting.table_headers) setting asks.
They are kept for each document and sheet until Auri ends.
"Speak row" is the setting [Speak full row in spreadsheets](settings.md#tables.spreadsheet_row): when on, the visible part of the row is read whenever you come to another row.

<a id="LibreOfficeWriter"></a>

### Writer

Moving in a document says what the key moved by: a line, a character, a word, or with Control+Up Arrow and Control+Down Arrow the whole paragraph.
An empty paragraph says "blank".
A heading says its level: "heading level 2".

Where the caret comes to other formatting, Auri says what changed, before the text: "spelling error", "link", "bold".
What is said is chosen in the [Documents](settings.md#settings-formatting) settings.

| Name | Key | Description |
|---|---|---|
| Report formatting | Auri+F | Says the formatting at the caret: "style Default Paragraph Style, Liberation Serif, 12 pt, black on white, bold, align left, line spacing single". |
| Report comment | Auri+Alt+C | Reads the comment at the caret: "Comment: Check this please by Tester on 01/01/2026 10:00". |

Formatting keys are answered: Control+B says "Bold on" or "Bold off", Control+[ and Control+] say the new size, and Control+0 to Control+5 say the new style.

In a table, Auri says the table, its size and the cell when you enter it, the column header when the column changes, and "out of table" when you leave.
The table keys of [browse mode](tables.md#Tables), Control+Alt+Arrows and the others, move by cell while the caret is in a table.
They go on where a table continues on the next page, and pass over the heading row that each page repeats. "Edge of table" is said only at the end of the whole table.
Inside a table of a presentation (Impress), LibreOffice does not let Auri move the caret to another cell: use Tab and Shift+Tab there.

The spelling dialog (F7) says the error as Orca says it: "Misspelled word: helo", spelled, the suggestion, spelled, and "Context is" with the sentence.
After Ignore or Correct, the next error is said.
What is spelled is chosen in the [Documents](settings.md#settings-formatting) settings.

<a id="LibreOfficeBrowseMode"></a>

#### Browse Mode in Writer

A Writer document can be read in browse mode, as NVDA does it in Word.
It is off when a document opens: every key types.
Press Auri+Space to switch it on, and again to switch it off.
Each document keeps its mode until Auri ends; when you come back to one whose mode you chose, Auri says it if it is not the mode told last.

In browse mode the document's own caret is where you are: the arrows, Home, End, Page Up, Page Down, and Shift with them to select, do what they always do.
Letters do not type; they move, as on a web page (see [Single Letter Navigation](browse-mode.md#SingleLetterNavigation)). These have a meaning in a Writer document:

| Key | Moves to the next |
|---|---|
| H, 1 to 6 | heading, heading of that level |
| K | link |
| T | table |
| L, I | list, list item |
| Q | block quote |
| P | text paragraph |
| G | graphic, in the text or beside it |
| O | embedded object in the text |
| A | annotation: a comment, or a tracked change ("put in, inserted") |
| W | error: a word the spelling checker marked |

With Shift they move back. What you come to is said by its text and then by what it is: "Wings, heading level 2".
The other letters say "Not supported in this document".

| Name | Key | Description |
|---|---|---|
| Activate | Enter, Space, Control+Enter | Follows the link at the caret: to its place in the document, or in your web browser or mail program. |
| Next and previous link | Tab, Shift+Tab | Moves to the next or previous link. |
| Move to start of container, move past end of container | Shift+Comma, Comma | Moves to the start of the list or table, or past its end. |

A link to a web page or a mail address is opened; one to a file or to anything else says "This link cannot be followed", and so does a mail address that asks for a file to be attached.
Keys that would change the text (Backspace, Delete, Enter where there is no link) do nothing and play the sound for it.
Commands of LibreOffice such as Control+V and Control+B still work in browse mode.

The [elements list](browse-mode.md#ElementsList) (Auri+F7) and find (Auri+Control+F, Auri+F3, Auri+Shift+F3) work in a Writer document in both modes.
The elements list shows its links, headings, annotations or errors. The destination of the link at the caret is said with Auri+K (desktop layout).

LibreOffice says nothing of some things a document may hold: footnotes, sections and horizontal lines cannot be moved to.
Calc and Impress have no browse mode: a sheet and a slide tell only of what is on the screen.

<a id="LibreOfficeImpress"></a>

### Impress

Moving to another slide with Page Down or Page Up says the slide's name and its title: "Slide2, Second slide title".
A shape reached with Tab is said by what it shows, then its name.

<a id="TextEditors"></a>

## Text Editors

Text editors such as Pluma are read as any text field: see [Reading Text](text.md#Text).
Their dialogs are read as dialogs are everywhere: when a dialog opens, Auri says what it asks.

In Pluma, find and replace report what they found or did not find only in the status bar.
Press Auri+End (Auri+Shift+End in the laptop layout) to hear it, also while the dialog is open: '"helx" not found'.

<a id="Desktops"></a>

## Desktops

In GNOME, Alt+Tab says the program or window it comes to.
In the overview, type what you look for: Auri says the first thing found, which Enter opens, or "No results".
Super+V opens the list of notifications; Tab and Shift+Tab move through it.
When a notification offers something to do, such as answering a message, Auri says how many actions it has after its text.
Press the Applications key or Shift+F10 to open the list of them: Up Arrow and Down Arrow go through it, a letter goes to the next action that begins with it, Enter does the action, and Escape closes the list.

In MATE, the file manager Caja says each file or folder with its place: "docs, 1 of 4".
When you open a folder or go back up, Auri says the item you come to.

<a id="Evolution"></a>

## Evolution

In the message list, Up Arrow and Down Arrow say the message: whether it is new, has an attachment or is flagged, who sent it, its subject, its date and its place.
F6 moves between the folders, the messages and the rest of the window.
Enter opens the message in a window, where it is read in [browse mode](browse-mode.md#BrowseMode).
When you write a message, its text is one field of several lines: the arrow keys read it, and what you type, remove and select is said, as in any other field.

<a id="PDF"></a>

## PDF Documents

A PDF opened in Chromium, Atril or Evince is read in [browse mode](browse-mode.md#BrowseMode), line by line and from page to page.
In Chromium, each page is a landmark, so D and Shift+D move by page, and K moves to the next link.

In Papers, Page Down and Page Up say the page.
Press F7 to turn on Papers' caret navigation; then the arrows read by line, word and character.

A PDF that is only pictures of pages has no text to read; [text recognition](content-recognition.md#ContentRecognition) can read what is on the screen.

<a id="Konversation"></a>

## Konversation

While you are in Konversation, a message that comes into the channel or conversation shown is said.
Messages in the ones behind it are not.
Tab does not go to the messages. To read what was said before, switch to [screen review](auri-cursor.md#ScreenReview) with Auri+Numpad 7 (laptop: Auri+Page Up) and go back line by line with Numpad 7 (laptop: Auri+U).
After a click into the messages, the arrow keys read them too.
[Report dynamic content changes](settings.md#presentation.dynamic_content) (Auri+5) turns this off.

<a id="Pidgin"></a>

## Pidgin

While you are in Pidgin, a message that comes into a conversation is said, in the conversation you are in and in those in the other tabs.
That somebody is typing to you is said too, once until their message comes or ten seconds have passed.
[Report dynamic content changes](settings.md#presentation.dynamic_content) (Auri+5) turns this off.

<a id="Wine"></a>

## Windows Programs under Wine

Windows programs that run under Wine are read by Auri: both programs written to speak through NVDA, and the controls of ordinary Windows programs.
Auri does this by itself while it runs: it notices when a Wine prefix runs one of your programs and starts a small helper of its own in that prefix.

<a id="WineSpeaking"></a>

### Programs That Speak through NVDA

Many Windows programs and games speak through NVDA's controller client, often through a library such as Tolk.
Under Wine, what they ask NVDA to say is spoken by Auri, shown on the braille display, or stops speech, as with NVDA.
Auri also makes such libraries find NVDA, so that they speak through Auri instead of through Windows' own speech.

The helper comes a fraction of a second after the program starts, so what a program says in its very first moment can be lost.
To have the helper start together with the prefix, run once:

* `auri wine setup` for the default prefix, or `auri wine setup PREFIX` for another one.
* `auri wine unsetup` takes it out again.

<a id="WinePrefixes"></a>

### The Wine Prefixes Window

Launchers such as Bottles, Lutris, Heroic and Steam keep prefixes of their own, often with a Wine of their own.
Auri has to be set up once in a prefix whose Wine is not the system's.
The window that does so is in the Auri menu: Tools, then "Wine prefixes...".

The list has the prefixes Auri found, each with its name, its launcher, whether Auri is set up in it, and its folder.
Choose one with the arrows, then press one of the buttons:

* Set up puts Auri's helper in the prefix, using the prefix's own Wine. When Auri cannot tell which Wine that is, it asks you to choose the `wine` program, and remembers it for that prefix.
* Remove takes the helper out again.
* Another prefix lets you choose the folder of a prefix that is not in the list.
* Refresh looks for the prefixes again.

Some programs speak through NVDA but do not bring NVDA's client library; Auri puts its own in the prefix for them.
Uncheck the check box before you press Set up if a program should not find it.

Close the programs of a launcher's prefix before you set it up. Auri asks you to when it has to.

In a terminal, `auri wine list` prints the same list, `auri wine setup --no-client` leaves the library out, and `auri wine setup --loader WINE` names the Wine to use, which Auri remembers until you take it out of the prefix.

<a id="WineFirstRun"></a>

### When Wine Makes a Prefix

The first Windows program you start makes Wine set up a prefix, and nothing in it can be read until that is done.
Auri says that Wine is updating its configuration.
If Wine asks whether to download Mono or Gecko, Auri says what each is for: Enter installs it, and Escape goes on without it.

<a id="WineReading"></a>

### Windows Controls, Menus and Pages

In a Windows program under Wine, Auri reads Windows' own controls as NVDA reads them: buttons, check boxes, radio buttons, edit fields (a password's characters only as stars), lists, list views, trees, tabs, sliders, progress bars, status bars, toolbars, and the text of dialogs.
Menus are read too, with their shortcut keys.
Controls of programs that offer MSAA, IAccessible2 or UI Automation are read as NVDA reads them.
Web pages in browsers under Wine, and pages shown by Wine's Internet Explorer and help viewer, are read in [browse mode](browse-mode.md#BrowseMode).
[Object navigation](auri-cursor.md#AuriCursor), mouse tracking and notifications from Windows balloons work there too.

<a id="WineSteam"></a>

### Steam and Proton

For a game from Steam, add this to the game's launch options:

`auri wine run %command%`

Auri then puts its helper in the game's prefix and has Proton start it beside the game.

To leave Windows programs alone, start Auri with `AURI_WINE=off` in the environment.

<a id="Java"></a>

## Java Programs

Auri reads programs written in Java.
You do nothing for it: start the program as you always do.

* Programs built with Swing and AWT, such as IntelliJ IDEA and the other JetBrains IDEs, Android Studio, NetBeans, Ghidra, Burp Suite and JDownloader.
* Programs built with JavaFX, such as JabRef and PDFsam.
* Programs built with SWT, such as Eclipse and DBeaver. These are read as GTK programs are.

For Swing and JavaFX, Auri puts a small helper of its own into the program while it runs, a second or two after its first window shows.
Through it Auri reads windows and dialogs, menus with their shortcut keys, buttons, check boxes, radio buttons, combo boxes, sliders, spin buttons, tabs, lists, trees with their levels, tables with their column headings, and text.
Code editors are read line by line, word by word and character by character as any text is, and the list of completions an editor shows beside the caret is read as you move through it with the arrow keys.
Progress bars of the window you are in are reported as they fill, as [your settings for progress bars](navigation.md#AlertsAndNotifications) say.
[Object navigation](auri-cursor.md#AuriCursor), [screen review](auri-cursor.md#ScreenReview), [mouse tracking](mouse.md#MouseTracking) and [braille](braille.md#Braille) work there as everywhere.

Things to know:

* Until the helper is in the program, a JavaFX window is announced by its title only; then its content follows.
* From Java 21 on, the program prints a warning that an agent was loaded while it runs. It shows only in a terminal the program was started from, and does no harm.
* In a JavaFX program, an open menu or drop-down list closes when you press a command of Auri's. Read what you want before opening it, or move through it with the arrow keys, which read each item.
* Web pages shown inside a JavaFX program are not read.

<a id="JavaRun"></a>

### Programs Auri Cannot Enter by Itself

A few programs do not let anything in while they run: those started with the option `-XX:+DisableAttachMechanism` or `-Xrs`, those that run on a Java that is not HotSpot (OpenJ9), and some that run in a sandbox.
`auri java status` lists the Java programs that run and says of each whether Auri reads it, and if not, why.

Start such a program through Auri, and the helper is in it from its first moment:

`auri java run COMMAND`

For example `auri java run java -jar program.jar`, or `auri java run /opt/program/bin/program`.

To leave Java programs alone, start Auri with `AURI_JAVA=off` in the environment.

<a id="Desktop"></a>

## The Desktop

<a id="Notifications"></a>

### Notifications

When a program shows a desktop notification, Auri says "notification" and its text, without cutting off what is being said.
Notifications are said from every program, not only the one you are in.

Messages and alerts that appear inside the program you are in are said at once.
Progress bars are reported as the [Progress bar output](settings.md#presentation.progress_bar_output) setting chooses; Auri+U (desktop layout) switches it.
The status bar is never read by itself: press Auri+End (laptop: Auri+Shift+End) to hear it.

<a id="NotificationHistory"></a>

### Notification History

Auri keeps the last 55 notifications it said, until it ends, so that you can hear them again:

| Name | Key | Description |
|---|---|---|
| Present last notification message | Auri+Alt+N | Says the last notification, and how long ago it came: "Battery low 2 minutes ago". |
| Present previous notification message | Auri+Alt+Shift+N | Says the notification before the one said. At the oldest, Auri says "Top". |
| Present next notification message | Auri+Control+Shift+N | Says the notification after the one said. At the newest, Auri says "Bottom". |
| Present notification messages list | Auri+Control+N | Shows all of them in a window, the newest first. |

The window is titled with how many there are, such as "3 notifications".
Its list holds each notification with how long ago it came.
Clear forgets them all, and Close or Escape closes the window.
With no notifications, Auri says "No notification messages".

<a id="SystemTray"></a>

### The System Tray

Chat programs, mail programs and the network settings often put an icon into the system tray, which cannot be reached with the keyboard on most desktops.
Auri+F11 shows these icons in a window, as the NVDA add-on SysTray List does.
Each icon is listed by its name and what its program says of it, such as "Mail, 3 new".

* Left click, or Enter in the list, does what a click does: most programs show or hide their window.
* Right click, or the Applications key in the list, opens the menu of the icon. Where the desktop lets it, Auri shows this menu itself: move with the arrow keys, open a submenu with Right Arrow, choose with Enter, and go back with Escape.
* Left double click is there for the older kind of icon, which is a small window in the panel. Auri clicks such an icon with the mouse pointer.
* Cancel or Escape closes the window.

If nothing comes of it, Auri shows "The icon did not respond".

Press Auri+F11 twice to list the open windows instead, on every workspace.
Enter goes to the window you choose.
In a Wayland session no program is told which windows are open, and Auri shows a message that says so. There the older kind of icon is not listed either.

Some window managers, such as i3 without its bar, have no system tray.
The first time you press Auri+F11 there, Auri takes the place of the tray, and programs give their icons to it.
Some programs look for a tray only as they start: start such a program again after you have pressed Auri+F11 once.
From then on, a program may stay in the tray when you close its window, as it does on other desktops: quit it from the menu of its icon.
A panel that starts later gets its place back.

<a id="OrcaPrograms"></a>

### Programs Written for Orca

Some programs and scripts speak through Orca directly, such as TeamTalk.
Auri answers them in Orca's place: what they ask Orca to say is said by Auri, after what is being said, and their requests to stop speech stop it.
When Orca itself starts, Auri leaves these programs to Orca.
To turn this off, start Auri with `AURI_ORCA_SERVICE=off` in the environment.

<a id="WindowsWithoutAccessibility"></a>

### Windows Without Accessibility

Some programs draw their windows themselves and offer no accessibility information: video players such as mpv, many games, programs made with SDL.
In an X11 session, when such a window becomes active, Auri says its title, Auri+T and Auri+Tab say it, and a new title is said when it changes.
To read what is inside such a window, try [content recognition](content-recognition.md#ContentRecognition).

<a id="GameControllers"></a>

## Game Controllers

A game controller can stop speech, the way a key does, so that you can play without waiting for Auri to finish.
NVDA has no such feature; it is off unless you turn it on.
The settings are in the [Keyboard and Mouse category](settings.md#settings-keyboard), so a [configuration profile](configuration-profiles.md#ConfigurationProfiles) for a game can turn it on:

* [Speech interrupt for game controllers](settings.md#keyboard.controller_speech_interrupt): Off; Buttons and D-pad; or Buttons, D-pad, and analog sticks.
* [Game controller stick dead zone (%)](settings.md#keyboard.controller_dead_zone), 25 by default: how far a stick or trigger must be pushed before it stops speech.

A button going down, the D-pad leaving the middle, and with sticks on, a stick or trigger pushed past the dead zone stop speech and say all.
Holding a button or a stick does not stop speech again until it was let go.
Auri only reads the controller; the game still gets every press.
Nothing is stopped in a program in sleep mode.

<a id="LockScreen"></a>

## The Lock Screen

When your session is locked, Auri reads the lock screen and nothing else, as NVDA does on Windows.
The programs below the lock screen are not read, and only the safe commands work: stop speech, report focus, window title, time and date, battery, the Auri Cursor's reading commands, say all, object navigation, the mouse commands of the Auri Cursor, and the [Touch Cursor](touch-cursor.md#TouchCursor).
Any other command does nothing.
When the session is unlocked, Auri says where the focus is again and every command works.

<a id="SecureMode"></a>

## Secure Mode

On the login screen, Auri runs in secure mode, as NVDA does on secure screens.
How to have Auri read the login screen is described in [The Login Screen](installation.md#LoginScreen).
You can also start Auri in secure mode yourself with `auri --secure`.
In secure mode:

* The settings for the login screen are read, and nothing is saved.
* The Auri menu has only Settings, Reset configuration to factory defaults, About and Exit.
* Auri quits without asking what you would like to do, and cannot be restarted.
* The [speech viewer](speech.md#SpeechViewer), the speech dictionaries, the symbols, the Input Gestures dialog, configuration profiles and connecting Remote Access are not available: Auri says "Action unavailable in secure context".
