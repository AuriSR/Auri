<a id="Braille"></a>

# Braille

If you have a braille display, Auri shows on it what it reads, and you can type on its braille keyboard.
Auri uses braille displays through BRLTTY, the braille driver of Linux, in the same way as NVDA's BRLTTY driver: any display that BRLTTY drives works with Auri.
Braille is set up in the [Braille category](settings.md#settings-braille) of the settings, which Auri+Control+A opens.

<a id="BrailleSetup"></a>

## Getting a Display Ready

* Install BRLTTY and set it up for your display, as BRLTTY's own documentation describes.
* Auri must be allowed to use BRLTTY. BRLTTY checks a key file, normally `/etc/brlapi.key`, which the members of the group `brlapi` can read. Add your user to that group, then sign out and in again. Where the system asks for your credentials instead, Auri gives them.
* Leave [Braille display](settings.md#braille.display) at Automatic.

With that, Auri uses the display whenever BRLTTY offers one.
You do not need to start anything else.
When there is no BRLTTY, no display, or no right to use it, Auri says nothing about it and looks again every three seconds.
A display that is switched off or unplugged is taken again when it comes back.

If you do not want Auri to use the display, set Braille display to No braille.

<a id="BrailleWhatIsShown"></a>

## What the Display Shows

Auri shows what NVDA shows, in the same order and with the same short labels:

* When the focus moves, the containers it is in, each with its name and short role, then the focused object: its name, value, states, role, description, shortcut key, position and level. For example: "Settings wnd Notifications grp Play sound ⣏⣿⣹ chk".
* What a dialog says is shown after the dialog, for as long as the focus is in it: "Leave dlg Save the changes? Yes btn".
* In a text field, the line of text comes after the field. The cursor is shown with dots 7 and 8, and selected text is marked with dots 7 and 8. In a field of several lines, only the first line follows the field's name: any other line is shown alone, from the left of the display.
* Password fields and other protected text are never shown.
* An empty text field shows the hint that is in it. A cell of a spreadsheet shows its place, and that it has a formula or a comment.
* In [browse mode](browse-mode.md#BrowseMode), the line you are reading, with each link and control after its role: "lnk Home", "h2 News". What you select in a page is marked as in a text field.
* In browse mode, lists, tables, block quotes and landmarks are shown where they start and where they end: "lst3 one" is the first item of a list with three items, and "three lst end" the last one. A cell of a table has its row, the header of its column and its column before its text: "r2 Rent c2 900".

Some settings change how this looks:

* [Focus context presentation](settings.md#braille.focus_context): with "Fill display for context changes", the default, the first container that is new is kept at the left and the others fill what the focus leaves free. "Always fill display" and "Only when scrolling back" work as in NVDA.
* [Text wrap](settings.md#braille.text_wrap): at word boundaries, a word is never broken between two windows of the display. With "At word or syllable boundaries", a word that does not fit is divided between two of its syllables, so that less of the display stays empty; dots 7 and 8 after the part show that the word goes on. The syllables are those of the language of the text, where the page names it, and otherwise of the braille table. With Off, every cell is used. With "Show mark when words are cut", a word may be broken, and dots 7 and 8 in the last cell show that it goes on.
* [Read by paragraph](settings.md#braille.read_by_paragraph): the display shows the whole paragraph rather than one line of it, and the line keys go from paragraph to paragraph. A [paragraph start marker](settings.md#braille.paragraph_start_marker) can show where a paragraph starts.
* [Unicode normalization](settings.md#braille.unicode_normalization): characters that are another way of writing letters, such as "ﬁ" or the bold letters of mathematics, are shown as those letters, which braille tables know. The cursor and the routing keys still work on the characters of the text.
* [Show cursor](settings.md#braille.show_cursor), [Blink cursor](settings.md#braille.cursor_blink) and [Show selection](settings.md#braille.show_selection) turn the cursor, its blinking and the selection marks on and off. How fast the cursor blinks, and which dots it has, can be chosen too.

A display with several rows shows the text row after row: each row goes on where the row before it ended.
Scrolling moves by all the rows at once, and each routing key works on the cell of its own row.

<a id="BrailleFormatting"></a>

### How Text Is Formatted

The display can show which text is bold, italic or underlined, in browse mode and in text fields whose application tells it.
[Formatting display](settings.md#braille.formatting_display) says how:

* Off, the default: not at all.
* Liblouis: with the signs that the braille table has for it.
* Tags: with a mark where it starts and where it ends, which also tells struck-through text. A mark stands between ⣋ and ⣙. Between these are the letters of what starts: ⠃ for bold, ⠊ for italic, ⠥ for underlined and ⠎ for struck through. Where it ends, the same letter has dot 7 too: "One ⣋⠃⣙ bold ⣋⡃⣙ word."

With [Show spelling and grammar errors](settings.md#braille.spelling_errors), such marks also tell where text starts and ends that the application marks as misspelled (⠑) or as a grammar error (⠛).

To hear and read how one character is formatted, use the display key `descchar` over it (see [Display Keys](#BrailleDisplayKeys)).

<a id="BrailleSpeechOutput"></a>

### Showing What Auri Says

With [Braille mode](settings.md#braille.mode) set to "display speech output", the display does not follow the focus or a cursor: it shows what Auri says, in the words it is said in.
Everything said since your last key is there, and you scroll through it with the display's scroll keys.
Auri+Control+Alt+T switches between the two.

<a id="BrailleAbbreviations"></a>

### Abbreviations

To fit more on the display, roles and states are shortened as NVDA shortens them.
When Auri speaks Turkish, the Turkish labels of NVDA are used.
These are the most common ones:

| Abbreviation | Meaning |
|---|---|
| wnd | window |
| dlg | dialog |
| grp | grouping |
| btn | button |
| tgbtn | toggle button |
| chk | check box |
| rbtn | radio button |
| cbo | combo box |
| edt | edit field |
| pwdedt | password field |
| lnk | link |
| vlnk | visited link |
| lst | list |
| mnu | menu |
| mnuitem | menu item |
| tv | tree view |
| tvitem | tree view item |
| tbl | table |
| doc | document |
| h1 to h6 | heading of that level |
| lmk | landmark, followed by its kind: "lmk navi", "lmk main" |
| ⣏⣿⣹ | checked |
| ⣏⣀⣹ | not checked |
| + | collapsed |
| - | expanded |
| sel | selected |
| req | required |
| ro | read only |
| submnu | has a submenu |

<a id="BrailleTables"></a>

## Braille Tables

Braille is written in a liblouis table:

* [Output table](settings.md#braille.table) is the table of what is shown. At Automatic, Auri uses the table NVDA uses for its own language, such as Unified English Braille grade 1 for English and Turkish grade 1 for Turkish. You can choose another liblouis table instead, by its name: "Unified English contracted braille", "Turkish grade 2". In the configuration file you name the table's file, such as `en-ueb-g2.ctb` or `tr-g2.ctb`.
* [Input table](settings.md#braille.input_table) is the table in which Auri reads what you type on the braille keyboard. At Automatic, it is the table of Auri's language too. Contracted tables, such as Turkish grade 2, can be used.
* [Expand to computer braille for the word at the cursor](settings.md#braille.expand_at_cursor) shows the word at the cursor in computer braille, so that you can edit it letter by letter. It is on by default.

Auri looks for tables where liblouis keeps them: in `/usr/share/liblouis/tables`, in `/usr/local/share/liblouis/tables`, or in the folder that `LOUIS_TABLE_PATH` names.
If a table cannot be read, the table of Auri's language is used, and without that computer braille.

<a id="BrailleTether"></a>

## Tethering

The display follows either the focus and the caret, or the [Auri Cursor](auri-cursor.md#AuriCursor).
Auri+Control+T changes this, as NVDA+Control+T does in NVDA: "Braille tethered automatically", "Braille tethered to focus", "Braille tethered to review".
The same choice is the [Tether Braille](settings.md#braille.tether) setting.

* Tethered to focus, the display shows the focus and the line of the caret.
* Tethered to review, it shows the line of the Auri Cursor, with its place marked by dot 8.
* Tethered automatically, the default, a command that moves the Auri Cursor brings the display to it, and a move of the focus or the caret brings it back.

<a id="BrailleDisplayKeys"></a>

## Display Keys

BRLTTY turns each key of your display into one of its commands.
Which key does what depends on BRLTTY's key table for your display: see BRLTTY's documentation for your model.
Auri uses the BRLTTY commands that NVDA's BRLTTY driver uses:

| Name | Key | Description |
|---|---|---|
| Scroll braille back | `fwinlt` | Scrolls the display back. At the start of a line, goes to the end of the line before. |
| Scroll braille forward | `fwinrt` | Scrolls the display forward. At the end of a line, goes to the next line. |
| Braille previous line | `lnup` | Moves the display to the previous line. |
| Braille next line | `lndn` | Moves the display to the next line. |
| Route to braille cell | routing keys | Moves the cursor to the cell, or activates the object under it (see below). |
| Report formatting at braille cell | `descchar` | Says how the text under the cell is formatted. |
| Select from braille cell | `txtsel_start` | Marks where a selection starts (see below). |
| Select to braille cell | `txtsel_set` | Selects from there to this cell. |
| Input help | `learn` | Turns input help on and off. |
| Open the Auri menu | `prefmenu` | Opens the Auri menu. |
| Report time and date | `time` | Says the time. |
| Auri cursor: current line | `say_line` | Says the line of the Auri Cursor. |
| Auri cursor: say all | `say_below` | Reads on from the Auri Cursor. |

Moving with these keys does not speak, unless you check [Speak when navigating by line or paragraph](settings.md#braille.speak_on_navigating) or [Speak character when routing cursor in text](settings.md#braille.speak_on_routing).
A key of the display stops speech, like a key of the keyboard.
To go on listening while you scroll, uncheck [Interrupt speech while scrolling](settings.md#braille.interrupt_speech).

A routing key does what makes sense where you are:

* In a text field, it moves the caret to that cell.
* On the focused object, it does its default action, for example presses a button.
* In browse mode, it moves your reading position to that cell. Pressed where the reading position already is, it activates the element there.
* Tethered to review, it moves the Auri Cursor to that cell. With [Move system caret when routing review cursor](settings.md#braille.routing_moves_caret), the caret goes there too.
* Past the end of the text of a row, it goes to the last character.

To select text with the display, press the key for `txtsel_start` over its first character, then the key for `txtsel_set` over its last one.
Both characters are selected, and you can scroll in between.
This works in text fields that let other programs select their text, and in browse mode.
On most displays, BRLTTY has these commands on a routing key pressed together with another key.

The keys of the display are shortcuts like any other: you can change them in the [Input Gestures](getting-started.md#InputGestures) dialog.
While the dialog waits for a new shortcut, press the key on the display.
Display keys are listed by their BRLTTY name, such as "fwinlt (BRLTTY)".
Keys of the display that no Auri command uses stay with BRLTTY, which handles them itself.
In input help, a key of the display says its name and what it does, and the scroll keys still scroll so that you can read a long description.

<a id="BrailleAutoScroll"></a>

### Automatic Scrolling

The display can scroll by itself, so that you read on without pressing a key.

| Name | Key | Description |
|---|---|---|
| Braille automatic scroll | Auri+Alt+K | Turns automatic scrolling on and off. |
| Scroll braille faster | Auri+Alt+L | Scrolls faster and says the rate. |
| Scroll braille slower | Auri+Alt+J | Scrolls slower and says the rate. |

The rate is in cells a second, from 1 to 20: a display of 40 cells stays for 4 seconds at rate 10.
At the end of a line the display goes on to the next one.
It stops at the end of the text, when the focus moves, and when you press a routing key or a line key.
While a message is shown it waits.
The screen is not switched off while the display scrolls, nor for a minute after a key of the display, unless you uncheck [Prevent display from turning off during say all or reading with braille](settings.md#general.keep_display_on).

<a id="BrailleCommands"></a>

### Commands without a Key

These commands have no key until you give them one in the Input Gestures dialog, in the Braille category:

* Braille to focus brings the display back to the focus.
* Braille focus context, Show braille cursor, Braille cursor shape, Show braille messages, Show selection in braille, Braille routing moves the caret, Unicode normalization in braille, Speak character when routing and Speak when navigating with braille each change the setting of that name. They say what it is now.

<a id="BrailleMessages"></a>

## Messages

When a command says something and shows nothing else (a setting switched, the time, the status bar, "no next heading"), the words are shown as a message.
A message stays for [Message timeout (sec)](settings.md#braille.message_timeout), 4 seconds by default, or until you press a routing key or a key that brings something new to the display.
With [Show messages](settings.md#braille.show_messages) you can choose "Use timeout", "Show indefinitely" or "Disabled".
What is read at a cursor (a line, a move of the Auri Cursor, the focus) is shown at that cursor, not as a message.

A notification of the desktop is shown as a message too, and so is what a page announces by itself, such as a new message in a chat.
If you do not want what pages announce on the display, uncheck [Report live regions](settings.md#braille.live_regions).

<a id="BrailleInput"></a>

## Braille Input

If your display has a braille keyboard, you can type with it, as in NVDA.

* With an uncontracted table, each cell is typed at once.
* With a contracted table, a word is typed when you end it with the space bar, and Auri says the whole word.
* A cell that makes no text yet, such as a number sign or a capital sign, is said by its dots ("dot 3 4 5 6"), or in a contracted table by what it would make, and is shown at the cursor, between ⣏ and ⣹, until it makes text. A routing key over one of these cells puts the cursor there.
* Where there is nothing to type into, such as a page in browse mode or a button, each character you type works as the key of that letter. The single letter keys of browse mode work this way.
* In input help, the keys of the braille keyboard are described instead of typed.
* If the focus moves, or something else moves the caret, what you were typing is let go.

| Name | Key | Description |
|---|---|---|
| Erase last braille cell | dot 7 | Erases the last cell or character typed. |
| Braille enter | dot 8 | Types what is pending and presses Enter. |
| Translate braille | dots 7 and 8 | Types what is pending. |

<a id="BrailleKeyboardShortcuts"></a>

### Keyboard Shortcuts from the Braille Keyboard

To press a shortcut such as Control+F from the braille keyboard, Auri has commands that hold a key down for the next cell you type: Braille shift, Braille control, Braille alt, Braille super and Braille Auri key, and for several at once Braille control and shift, Braille alt and shift, Braille super and shift, Braille Auri key and shift, Braille control and alt, and Braille control, alt and shift.
They have no keys at first: give them keys of your display in the Input Gestures dialog, in the Braille category.
Press the command, then type the letter.
Auri says the key it holds, such as "Control"; pressing the command again lets it go: "Control released".
If the shortcut is one of Auri's, its command runs.
