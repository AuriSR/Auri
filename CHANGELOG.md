# Changes

What is different for people who use Auri, newest version first. Versions
follow [Semantic Versioning](https://semver.org/).

## Unreleased

- Auri has moved to https://github.com/AuriSR/Auri. The old address leads
  there, and an Auri that is already installed still finds its updates.

## 1.4.1 - 2026-12-31

- A braille display can show which text is bold, italic, underlined or struck
  through, and where a word is misspelled. Choose how with Formatting display
  and Show spelling and grammar errors in the Braille settings. A key of the
  display (BRLTTY's `descchar`) says how the text under a cell is formatted.
- A braille display can divide a word that does not fit between two syllables,
  so that less of it stays empty. Choose "At word or syllable boundaries" as the
  text wrap in the Braille settings.
- You can select text with the keys of a braille display. One key marks the
  first character (BRLTTY's `txtsel_start`), another the last (`txtsel_set`).
- A braille display can show ligatures, bold letters of mathematics and other
  letters in disguise as plain letters. This is Unicode normalization in the
  Braille settings.
- Auri+Control+Alt+T switches the braille mode between following the cursors and
  showing what Auri says.
- The screen no longer turns off while you read with a braille display.
- Long texts that are only read can be read with the arrow keys in programs built
  with Qt, such as help pages and licences. These programs only scroll there;
  Auri now moves the caret itself, by line, word and character.
- You can use the buttons of a notification in GNOME's list of notifications,
  such as Reply. Auri says how many there are after the notification, and the
  Applications key or Shift+F10 opens a list of them.
- In a list or table of a GTK 3 program, a letter goes to the next item that
  begins with it. Letters typed quickly one after another are looked for
  together, and you hear only the item you land on. Turn it off with "Go to
  items of lists by their first letters" in the Keyboard settings.
- New messages in Konversation are said while you are in it, in the channel
  that is shown.
- Report formatting (Auri+F) works on the text you read in browse mode, and a
  braille display shows its answer.
- Auri Agent can replace selected text with characters your keyboard
  layout has no key for.
- The other languages have the texts that were still in English. They were
  translated by a computer, except where NVDA had them.

## 1.4.0 - 2026-12-31

- Eloquence no longer speaks Turkish. What Auri had for it spoke badly and
  slowly. If you used it, Eloquence now speaks US English: press Auri+Control+S
  and choose eSpeak NG or Speech Dispatcher for Turkish. The other ten languages
  are as they were.
- You can go back through what Auri said. Shift+F11 says the announcement
  before again, Shift+F12 the one after it, and F12 copies the one you are at.
  Auri+H shows all of them in a window. Auri+Shift+F11 starts collecting
  everything Auri says, and Auri+Shift+F12 copies it together. How many
  announcements are kept, and what tells you that one was copied, is in the
  Speech settings. These keys do not reach the application any more: press
  Auri+F2 before one of them to pass it on, or change them in Input Gestures.
- A braille display shows more of a web page. Lists, tables, block quotes and
  landmarks are shown where they start and end ("lst3", "lst end"), a table cell
  has its row, its column and the header of the column before its text, and each
  control shows its state. What you select is marked on the display.
- A braille display can scroll by itself. Auri+Alt+K starts and stops it,
  Auri+Alt+L and Auri+Alt+J make it faster and slower.
- A braille display can show what Auri says in place of where you are. Choose
  "display speech output" as the braille mode in the Braille settings.
- There are more settings for braille. The display can show whole paragraphs,
  speak what its keys go to, take the caret along with the Auri Cursor, mark
  words that are cut, and use other dots and another speed for the cursor. Most
  of them can also be changed with a key that you choose in Input Gestures.
- A braille display shows what a dialog asks, the hint in an empty field, the
  place of a spreadsheet cell, and what a page announces by itself.
- The keys of a braille display go on through lines that look the same, such as
  several empty lines or links with the same text. Before, the display stayed at
  the second of them.
- A key of the braille display stops speech, as a key of the keyboard does. To
  go on listening while you scroll, uncheck "Interrupt speech while scrolling".
- In Auri's own windows, every choice of a closed combo box is said as you go
  through them with the arrow keys. Until now only the first one was.
- The descriptions of the settings say what a setting does, without the names
  other screen readers have for it.
- A text field that you can read but not change is said to be one: "Serial
  number, edit, read only". So is a check box of a web page that only shows
  something, except in Firefox, which does not tell of it. Before, Auri said
  such a field as plain text, or as unavailable in Chromium.
- In Chromium, the text of a field that Tab moves to is said, and reading the
  last line of a text no longer says "blank" when the caret is at its end.
- A few words in another language inside a paragraph of a web page are spoken in
  their language, where the page marks them, and the sentence is not broken
  apart for it.
- In lists and trees of GTK 3 programs, such as Caja's list view and many
  dialogs, Auri says the place of a row: "report.odt, 12 KB, 1 of 3".
- In a terminal, the page that Page Up or Page Down shows is read: in a pager,
  and with Shift when you go back through what was written and return.
- On MATE, the volume keys and other keys of the desktop no longer make Auri say
  again what you are on.
- A program that hides its window in the system tray is no longer taken for the
  one in front when Auri starts or is asked for the window title.
- The items a menu hides are not counted any more when Auri says "2 of 5".
- In a terminal connected to another computer, the arrow keys say the right
  character also when the connection is slow.
- Before an update is installed, Auri says what is new in it. The window that
  tells you of a newer version has a text you can read with the arrow keys, with
  a line for each change. This version is the first that can do it, so you will
  hear it with the next one.
- Auri+Q offers "Restart in debug mode". Auri then writes what it does into the
  file `auri-debug.log`, for finding out why something goes wrong, until you
  restart it. It says where the file is; the folder can be chosen in the General
  settings. The file holds no text of your screen and nothing you typed. In a
  terminal: `auri restart --debug`.
- One faulty message from another program no longer ends Auri's connection to
  the desktop or takes up memory. The fault was in a library Auri uses (zbus,
  RUSTSEC-2026-0740).
- The settings of Auri Agent say whether an API key is configured for the
  provider chosen. While there is one, the field to type one into is gone, and
  the button "Remove API key" is in its place.
- Auri can be restarted. Auri+Q, and Exit in the Auri menu, now open a window
  that asks what you would like to do, as NVDA does: exit, restart, or install
  an update that waits. Exit is chosen when the window opens, so Auri+Q and
  then Enter quits Auri; Escape goes back. To have Auri quit at once as before,
  uncheck "Show exit options when exiting Auri" in the General settings.
- Auri+Control+Q restarts Auri at once, without asking, and `auri restart` does
  the same from a terminal. `auri quit` still quits at once.
- The installer finds out whether you are in a Wayland or an X11 session, also
  under `sudo` and on a console, and says which. In a Wayland session it
  installs what Auri needs there without another question: the key helper and
  wl-clipboard. `--no-key-helper` leaves them out.
- In a Wayland session, text is recognized from the screen with Auri+R, and
  Auri Agent can look at the window and click in it. The first time, the
  desktop may ask whether to allow pictures of the screen; Auri reads the
  question.
- In a Wayland session, Auri clicks and moves the pointer: what the Auri Cursor
  is on, a word of recognized text, the locks of the mouse buttons and the
  wheel. This needs the key helper, and GNOME, KDE Plasma or sway, which tell
  where the window is. The place of an object on the screen is said there too.
- In a Wayland session, Auri says what is under the mouse pointer as it moves,
  and brings the Auri Cursor to it, on GNOME from version 50 on, KDE Plasma 6
  and sway.
- In a Wayland session, the visual highlight draws its frames, and the screen
  curtain makes the screen black, on GNOME, KDE Plasma and sway. The user guide
  says what is a little different there. Behind the curtain, text on the screen
  cannot be recognized on some desktops, and Auri says so.
- Mouse tracking says the buttons, menus and labels of programs that use Qt,
  such as KDE's.
- Mouse tracking says the value of a slider as it is said when you move to it:
  "Volume 0.4", not a number with fifteen decimals.
- With two screens in a Wayland session, a click in a program that uses Qt goes
  to the right place.
- On GNOME, an Auri that was restarted finds the place of windows at once, and
  switching to a program that Auri cannot read no longer says "Window group,
  panel".
- In a Wayland session, Auri's keys no longer stop working after a change of
  session where Steam or another program also uses virtual input devices.
- In a Wayland session, Auri's commands work on keyboards with a wheel or a
  slider for the volume, and the wheel goes on working.
- In a Wayland session, Caps Lock, Num Lock and Scroll Lock are said on laptops
  without lamps for them too.
- When Auri has no keys in a Wayland session, it says why: the key helper is not
  there, refuses the session, serves another program, or has another version. A
  keyboard on which Auri's commands do not work is named.
- The first time Auri takes the keys in a Wayland session, it says how to get
  the keyboard back. After both Shift keys and Escape, it says how to switch its
  commands on again.
- When installing the key helper failed halfway, running the installer again
  puts that right, and `--key-helper` turns on a helper that was turned off.
  Right after an update of the kernel the installer no longer fails: it says
  that the computer has to be restarted.
- Removing an Auri that was installed for all users also turns it off on the
  login screen.
- In a Wayland session, a key you let go of while the computer was very busy no
  longer stays pressed, repeating until you press it again.
- Auri no longer falls silent for seconds while its key helper does not answer.
- The key helper lets go of the keyboard at once when you switch to another
  console, and serves no program from a Flatpak or Snap sandbox.
- Auri can read GDM's login screen, the one GNOME uses. Turn it on with "Use
  Auri during sign-in" in the General settings or with `sudo auri login-screen
  enable`. Auri has no keys of its own there: it reads what gets the focus, and
  says "star" for each character you type.
- When a program that uses GTK 4 replaces the field you are in without saying so,
  Auri goes on with the new one. GNOME Text Editor does that as it opens the
  documents of the last time; what was typed there was not said.
- The location command says where the object is that is read in browse mode. In
  web pages it said a meaningless percentage, such as "-33%".
- A place in a window is no longer said as one on the screen when nothing tells
  Auri where the window is, as with programs that use GTK 4 on X11.
- On Wayland desktops other than GNOME, Auri takes the keyboard layout and the
  speed at which held keys repeat from the desktop itself. Layouts set in the
  configuration of sway, for example, were not known until now, and keys were
  read as those of another layout.
- "Copied to clipboard" is said on Wayland only when the text really was copied.
  A clipboard that cannot be read is no longer said to have no text, and adding
  text to it no longer replaces what is there.
- The desktop of KDE Plasma is said as "Desktop" and no longer as
  "Desktop @ QRect(0,0 1280x800)".
- As Auri starts in a Wayland session, it names the programs built on Chromium
  that have to be started again because they ran before it.
- The settings of the mouse, the screen curtain and the visual highlight say
  that they are not available in a Wayland session.
- Auri+F11 lists the icons in the system tray, as the NVDA add-on SysTray List
  does. Enter clicks an icon, the Applications key opens its menu, and buttons
  do the same. This works on desktops with a panel, such as MATE, and on window
  managers that have no system tray at all: there Auri takes its place.
- Auri+F11 pressed twice lists the open windows, and Enter goes to the one you
  choose. This needs an X11 session.
- The key that switches between reading the cell and the whole row in a
  spreadsheet is now Auri+Control+F11. It was Auri+F11.
- A new Auri ends the one that runs only once it can speak and can read the
  screen. Until now, starting Auri again while the accessibility service was
  broken could leave you without any.
- On GNOME, Auri says the workspace you go to and the name of the search field
  of the overview, reads the lock screen and names its password field. A
  window that is only passed on the way to another workspace is not said, and
  neither is "window" after a menu closes.
- After you sign in to GNOME, Auri says that the overview is open. With no window
  open, the overview is said when it opens and no longer when it closes.
- On MATE, Auri says the window chosen with Alt+Tab, the workspace you go to,
  and all the words of a notification.
- In GNOME's Files and other GTK 4 programs, files are read as items of a list
  with their place ("Documents, 3 of 12") and no longer as cells of a table.
- The questions of GNOME's programs, such as "Save Changes?", are read with
  the text under them. The title of a dialog is not read twice.
- The menus of Chromium itself are read while you move through them.
- In Firefox 162 and later, the choice of a closed combo box is said again
  ("Size, combo box, Small, collapsed"), also while you change it with the
  arrows. Until now only its name was said.
- An arrow key pressed just as a window opens is no longer lost: the line the
  cursor came to is said.
- GNOME Text Editor is said as "edit, multi-line" when it opens with a
  document. Often only the text had been said.
- A new tab in GNOME Console is said, and what you type in it.
- Auri+Control+M opens the mouse settings again. It had opened the Auri menu.
- In a Wayland session, where the mouse cannot be followed, Auri+M says so and
  no longer "Mouse tracking on".
- In Wayland sessions, a window of Auri's that is open behind others comes to
  the front when you ask for it again. Until now nothing happened there. If the
  desktop does not let a window come to the front, Auri says so.
- What you type in the search field of GNOME's overview, in the Alt+F2 dialog
  and in its password fields is echoed, also at the end of the text. The End
  key says something there.
- When a program was busy for a moment as you came to it, what has the focus is
  said as soon as the program answers. Until now Auri only said that it was not
  responding.
- After you type over a selection in GNOME's programs, Control+A says all of
  what it selects, no longer "blank unselected" or the text without its first
  letters. Cutting says "selection removed", as NVDA does, and Delete says the
  character that is at the caret afterwards.
- When you come back to a browser, the page you were reading is not read from
  its start again. A combo box in a page is called by its label alone, without
  the choice it shows.
- Programs that draw the screen of a terminal, such as nmtui, are read better
  in GNOME Console, GNOME Terminal and in Wayland sessions, and also in a
  terminal opened after another was closed. In Midnight Commander the whole
  row of a file is read, not one column of it.
- Konsole, the terminal of KDE, is read. Until now Auri fell silent there as
  soon as the text had filled the window once, and said the wrong character
  under the cursor before that.
- A program started again in the same terminal says its dialog again, and the
  chosen item of a dialog is said also when the terminal shows it late.
- In a terminal, a line longer than the window is no longer read a second time
  or cut while it scrolls out of sight, and the first key after `clear` is
  said as you typed it.
- In LibreOffice Calc, every character typed into a cell is said once, also
  while Calc completes the word from the cells above. Until now Auri could say
  "unlabeled" with the completed word, or a wrong character. Text edited in the
  input line above the sheet, which Control+Shift+F2 goes to, is read as well,
  and Control+Z says the cell it goes back to.
- A notification with nothing in it, such as the one LibreOffice shows with its
  Find bar, is not said.
- When a program renames its window while you type, the new title is not said.
- Pressing review keys quickly in an X11 session no longer makes Auri say the
  focus again. In LibreOffice and other programs, a panel with the name of its
  window is not said after the window, and "out of table" is not said when you
  come from another document.
- Stopping Auri Agent works at once also while it has text recognized or takes a
  picture of the window.

## 1.3.0 - 2026-12-29

- The Resource Monitor tells you what your computer is busy with and what it
  has left, as the NVDA add-on of that name does. Press Auri+Shift+E, then
  Space for a summary, C for the processor, M for the memory, D for the disks,
  W for the wireless network, O for the operating system, U for how long the
  computer has been running, G for the graphics cards and Shift+G for their
  memory. A key pressed twice copies its report. The keys stay on until Escape
  or any other key. The unit of temperatures and the way sizes are written are
  in the new category "Resource Monitor" of the settings.
- Auri says when the computer is connected to a wireless network or
  disconnected from it, with a sound and the name of the network. Choose the
  message, the sound, both or neither in the same category.

## 1.2.0 - 2026-12-28

- Auri speaks 34 languages. Besides English and Turkish: Arabic, Bulgarian,
  Catalan, Chinese (simplified and traditional), Croatian, Czech, Danish,
  Dutch, Finnish, French, Galician, German, Greek, Hebrew, Hungarian, Italian,
  Japanese, Korean, Norwegian, Persian, Polish, Portuguese (of Brazil and of
  Portugal), Romanian, Russian, Serbian, Slovak, Spanish, Swedish, Ukrainian
  and Vietnamese. Its messages, menus, windows, settings and key names use the
  words of NVDA's translations where NVDA has them. The rest was translated by
  a computer and has mistakes; correcting them needs no programming, and
  [Translating Auri](docs/developer/translating.md) says how.
- Auri starts in the language of your session. Until now it spoke English until
  you chose Turkish. "Auri language" in the General settings has the choice
  "User default" for this, and it is what you have unless you chose a language.
  While no voice and no speech language are set, the synthesizer is asked for a
  voice of that language too, and the braille table and the language of text
  recognition follow it as before.
- Auri Agent asks before it presses a button that sends, deletes, buys or
  installs something in all of these languages, not only in English and Turkish.
- Caps Lock, Num Lock and Scroll Lock are said as soon as you press the key.
  Until now Auri waited until you let go of it, which made it sound late.
- "User Guide" in the Help menu, and F1 in the settings, open the guide in your
  web browser. Until now it went to whatever program opens HTML files, which on
  some computers is a document reader or an editor, and nothing useful came up.
  A browser that may not read the file, such as Firefox as a snap on Ubuntu,
  opens the same guide on GitHub. If nothing opens, a message says where it is.
- eSpeak NG speaks French when only the language is set and no voice: it spoke
  English. The same goes for Chinese and Norwegian. Text in these languages on
  a page is read with their voices too.
- Reading a whole document with eSpeak NG follows the text better where it has
  numbers or emoji, above all in Hindi, Korean, Chinese and Japanese.
- The Cherokee voice of eSpeak NG can be chosen.
- Eloquence is part of Auri now: choose it with Auri+Control+S, nothing has to
  be downloaded or put into a folder first. The file `libeci.so.1` that it
  needed until now is not used any more and can be deleted.
- Eloquence speaks Turkish, with the Turkish letters, stress, numbers, dates,
  times and abbreviations. Its English voices read ç, ö and ü in Turkish words
  nearer to Turkish than before.
- Eloquence reads "Windows11" and a word before a no-break space as words
  instead of spelling them.
- A text that Eloquence cannot read, such as "1=0,76" in English, "H²O" in
  Spanish or the date 1/5/76 in Canadian French, no longer ends the message. Its
  sentence is read in a plainer form, and all that comes after it is spoken.
- Eloquence no longer has Polish and Japanese voices, nor the setting
  "Wideband above 11 kHz". A voice you had set in one of these languages is
  replaced by the one of Auri's language.

## 1.1.0 - 2026-12-27

- Auri updates itself, as NVDA does. Once a day it looks on GitHub whether
  there is a newer version, and a window offers to download and install it.
  "Check for update..." in the Help menu does the same when you want it, and
  "Install pending update" in the menu installs one you put off. In a terminal
  the command is `auri update install`. The automatic check can be turned off
  in the General settings; it sends nothing about you. Auri 1.0.0 cannot do
  this yet: to get this version, run the installer once more or install the
  new package.
- An Auri you built yourself, or got from a package of your distribution, is
  updated as before.
- Security: another program on your computer could make Auri stop reading by
  sending one unusual message. It no longer can (RUSTSEC-2026-0724).
- Remote Access and Auri Agent agree on their encryption in a way that also
  withstands quantum computers, wherever the other side can do so too.
- Alt+Backspace in a terminal says the word it removed, as Control+Backspace
  does elsewhere. Control+Backspace in a password field says how many
  characters went.
- When the keyboard comes back from the other computer in Remote Access, what
  has the focus is no longer said again now and then.
- A question that a key opens, such as the one before Remote Access is
  disconnected, is always said. Now and then Auri was silent about it.

## 1.0.0 - 2026-12-27

The first public version.

- Reads GTK 3, GTK 4 and Qt 6 applications, Chromium and Firefox, LibreOffice
  Writer, Calc and Impress, terminals and the programs in them, in X11 and
  Wayland sessions.
- Follows NVDA in its keys, menu, settings, browse mode, object navigation,
  review cursor, symbol levels, speech dictionaries, configuration profiles
  and speech and braille wording.
- Speaks with Speech Dispatcher, eSpeak NG or Eloquence; shows braille through
  BRLTTY; reads mathematics with MathCAT.
- Reads Windows programs under Wine and Java programs.
- NVDA Remote Access, add-ons, text recognition, Auri Agent and a control
  protocol.
- Its own words, windows and user guide in English and Turkish.
