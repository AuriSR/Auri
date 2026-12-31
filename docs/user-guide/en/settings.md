<a id="Settings"></a>

# Settings

Most of how Auri works can be changed in its settings window. Open it with "Settings..." in the Auri menu (Auri+N), or go straight to one of its categories:

| Name | Key | Description |
|---|---|---|
| General settings | Auri+Control+G | Opens the settings on the General category |
| Select synthesizer | Auri+Control+S | Opens the [Select Synthesizer dialog](speech.md#SelectSynthesizer) |
| Speech settings | Auri+Control+V | Opens the settings on the Speech category |
| Braille settings | Auri+Control+A | Opens the settings on the Braille category |
| Keyboard settings | Auri+Control+K | Opens the settings on the Keyboard and Mouse category |
| Browse mode settings | Auri+Control+B | Opens the settings on the Browse Mode category |
| Document formatting settings | Auri+Control+D | Opens the settings on the Documents category |

The categories are in a list on the left; the settings of the category chosen are beside it. Control+Tab and Control+Shift+Tab go to the next and the previous category from anywhere in the window. OK (or Enter) saves what was changed and closes the window, Apply (or Control+S) saves it and leaves the window open, and Cancel (or Escape) closes it without saving.

Press F1 anywhere in the settings window to open this guide at the setting that has the focus, or at its category.

Settings are saved in Auri's configuration file, `~/.config/auri/config.toml`. When a configuration profile is being edited, the window changes that profile; see [Configuration Profiles](configuration-profiles.md#ConfigurationProfiles). A few settings belong to the normal configuration only, and are not in profiles.

Every setting is described below, by category, in the order the window shows them.

<!-- Written by the program from here on: see crates/auri/src/guide_reference.rs -->

<a id="settings-general"></a>

## General

<a id="general.language"></a>

### Auri language

The language of Auri's own messages. User default: the language of your session, or English when Auri does not speak it.

One of: User default, English, Turkish (Türkçe), Arabic (العربية), Bulgarian (Български), Catalan (Català), Chinese (Simplified) (简体中文), Chinese (Traditional) (繁體中文), Croatian (Hrvatski), Czech (Čeština), Danish (Dansk), Dutch (Nederlands), Finnish (Suomi), French (Français), Galician (Galego), German (Deutsch), Greek (Ελληνικά), Hebrew (עברית), Hungarian (Magyar), Italian (Italiano), Japanese (日本語), Korean (한국어), Norwegian (Norsk bokmål), Persian (فارسی), Polish (Polski), Portuguese (Brazil) (Português (Brasil)), Portuguese (Portugal) (Português (Portugal)), Romanian (Română), Russian (Русский), Serbian (Srpski), Slovak (Slovenčina), Spanish (Español), Swedish (Svenska), Ukrainian (Українська), Vietnamese (Tiếng Việt). Default: User default.

<a id="general.show_exit_options"></a>

### Show exit options when exiting Auri

Whether Auri asks what you want to do when you quit it: exit, restart, or install an update that waits. Unchecked, Auri exits at once.

Default: on.

<a id="general.announce_start_and_exit"></a>

### Announce when Auri starts and exits

Whether Auri says when it starts and when it exits.

Default: on.

<a id="general.keep_display_on"></a>

### Prevent display from turning off during say all or reading with braille

Whether the desktop is kept from going idle (blanking the screen, locking) while Auri reads on by itself (say all).

Default: on.

<a id="general.debug_log_folder"></a>

### Folder for the debug log

The folder in which Auri saves its log in debug mode, as auri-debug.log. Unset: ~/.local/state/auri. Used the next time Auri starts in debug mode.

Default: unset.

<a id="speech_viewer.show_at_startup"></a>

### Show Speech Viewer on Startup

Whether the speech viewer is shown when Auri starts.

Default: off.

<a id="update.auto_check"></a>

### Automatically check for updates to Auri

Whether Auri looks once a day whether there is a newer version, and tells you when there is. It asks GitHub, where Auri's releases are, and sends nothing about you or your computer.

Default: on.

<a id="update.startup_notification"></a>

### Notify for pending update on startup

Whether Auri tells you when it starts that an update was downloaded and waits to be installed.

Default: on.

<a id="general.start_after_sign_in"></a>

### Start Auri after I sign in

Whether the desktop starts Auri as you sign in.

Default: off.

<a id="general.use_during_sign_in"></a>

### Use Auri during sign-in (requires administrator privileges)

Whether the login screen starts Auri, with the settings you saved.

Default: off.

<a id="settings-speech"></a>

## Speech

<a id="speech.synthesizer"></a>

### Synthesizer

What speaks: speech_dispatcher (the speech server, with its output module), espeak (eSpeak NG in Auri itself) or eloquence (Eloquence in Auri itself). The last two need no speech server.

One of: Speech Dispatcher, eSpeak NG, Eloquence. Default: Speech Dispatcher.

<a id="speech.module"></a>

### Output module

The Speech Dispatcher output module to speak with, for example espeak-ng. Unset: the speech server chooses.

Default: unset.

<a id="speech.language"></a>

### Language

The language to speak in, for example en or tr. Unset: the speech server chooses.

Default: unset.

<a id="speech.rate"></a>

### Rate

How fast Auri speaks, from -100 (slowest) to 100 (fastest).

From -100 to 100. Default: 0.

<a id="speech.rate_boost"></a>

### Rate boost

Whether a synthesizer in Auri itself speaks faster than its fastest rate: eSpeak NG up to three times as fast, Eloquence up to 1.6 times.

Default: off.

<a id="speech.voice"></a>

### Voice

One of the voices of the output module, by the name the speech server lists it with. Unset: the speech server chooses by language.

Default: unset.

<a id="speech.variant"></a>

### Variant

The variant the voice is spoken in, where the output module has variants of its voices (eSpeak NG: another speaker). It needs a voice to be chosen. Unset: the voice as it is.

Default: unset.

<a id="speech.pitch"></a>

### Pitch

The pitch of the voice, from -100 (lowest) to 100 (highest).

From -100 to 100. Default: 0.

<a id="speech.inflection"></a>

### Inflection

How much the pitch of a synthesizer in Auri itself rises and falls as it speaks, from 0 (flat) to 100.

From 0 to 100. Default: 75.

<a id="speech.volume"></a>

### Volume

How loud Auri speaks, from -100 (quietest) to 100 (loudest).

From -100 to 100. Default: 100.

<a id="speech.head_size"></a>

### Head size

Eloquence: how large a head the voice sounds like, from -100 (smallest) to 100 (largest). 0: as the voice has it.

From -100 to 100. Default: 0.

<a id="speech.roughness"></a>

### Roughness

Eloquence: how rough the voice sounds, from -100 (not at all) to 100. 0: as the voice has it.

From -100 to 100. Default: 0.

<a id="speech.breathiness"></a>

### Breathiness

Eloquence: how breathy the voice sounds, from -100 (not at all) to 100. 0: as the voice has it.

From -100 to 100. Default: 0.

<a id="speech.expand_abbreviations"></a>

### Expand abbreviations

Whether Eloquence speaks abbreviations as what they stand for, for example Dr. as doctor.

Default: off.

<a id="speech.phrase_prediction"></a>

### Phrase prediction

Whether Eloquence makes pauses of its own between the phrases of a long sentence.

Default: off.

<a id="speech.shorten_pauses"></a>

### Shorten pauses

Which pauses Eloquence makes short: none (never), the one at the end of a text that ends in no punctuation mark (end), or those at punctuation marks too (always).

One of: Never, At end of text only, Always. Default: At end of text only.

<a id="speech.voice_tags"></a>

### Allow backquote voice tags

Whether a backquote in a text begins one of Eloquence's own commands, which change how it speaks. Otherwise it is a blank.

Default: off.

<a id="speech.sample_rate"></a>

### Sample rate

How many samples a second Eloquence makes its sound of. 11025 is its own; its voices sound the same above it.

One of: 8 kHz, 11.025 kHz, 16 kHz, 22.05 kHz, 32 kHz, 44.1 kHz, 48 kHz. Default: 11.025 kHz.

<a id="speech.symbol_level"></a>

### Punctuation/symbol level

How many of the punctuation marks and symbols in a text are spoken: none, some, most or all of them.

One of: none, some, most, all. Default: some.

<a id="speech.trust_voice_language"></a>

### Trust voice's language when processing characters and symbols

Whether symbols are said in the language of the voice (when one is set) rather than in Auri's own language.

Default: on.

<a id="speech.symbol_dictionaries"></a>

### Extra dictionaries for character and symbol processing

The extra dictionaries characters and symbols are said with: cldr, the names the Unicode Consortium gives emoji and other characters.

Any of: Unicode Consortium data (including emoji). Default: Unicode Consortium data (including emoji).

<a id="speech.unicode_normalization"></a>

### Unicode normalization

Whether characters that are another way of writing a letter or a digit (ligatures, letters in a circle, full-width and composed characters) are spoken as that letter or digit.

Default: on.

<a id="speech.report_normalized_for_character_navigation"></a>

### Report 'Normalized' when navigating by character

Whether "normalized" is said after a character that is spelled as Unicode normalization made it.

Default: on.

<a id="speech.capital_pitch_change"></a>

### Capital pitch change percentage

By how much the pitch of the voice changes for a capital letter that is spelled, from -100 to 100; 0: not at all.

From -100 to 100. Default: 30.

<a id="speech.say_cap_for_capitals"></a>

### Say cap before capitals

Whether "cap" is said before a capital letter that is spelled.

Default: off.

<a id="speech.beep_for_capitals"></a>

### Beep for capitals

Whether a beep is played for a capital letter that is spelled.

Default: off.

<a id="speech.delayed_character_descriptions"></a>

### Delayed descriptions for characters on cursor movement

Whether the word that stands for a letter (alpha, bravo) is said a second after the cursor moves onto it, when nothing else is done meanwhile.

Default: off.

<a id="speech.auto_language"></a>

### Automatic language switching (when supported)

Whether what a page says in another language is spoken by a voice of that language, where the synthesizer has one. Needs a voice or a language to be chosen.

Default: on.

<a id="speech.auto_dialect"></a>

### Automatic dialect switching (when supported)

Whether another dialect of the voice's own language (en-US for an English voice of Britain) is spoken by a voice of that dialect too.

Default: off.

<a id="speech.audio_ducking"></a>

### Audio ducking mode

When the sound of other programs is made lower, so that Auri is heard over it: never, while Auri speaks, or as long as it runs. Where the desktop's sound server takes the PulseAudio protocol (PipeWire does).

One of: No ducking, Duck when outputting speech, Always duck. Default: No ducking.

<a id="speech.output_device"></a>

### Audio output device

The audio output Auri's own synthesizers and its sounds play through, by the name the desktop's sound server gives it (pactl list sinks). Speech Dispatcher plays through its own. Unset: the output the desktop plays through.

Default: unset.

<a id="speech.announcements_kept"></a>

### Number of announcements to keep for going back

How many of the things Auri said are kept, so that you can go back to them with Shift+F11 and Shift+F12 and copy them with F12. Nothing is kept once Auri exits.

From 1 to 10000. Default: 500.

<a id="speech.after_copying"></a>

### After copying an announcement

What tells you that something Auri said was copied: nothing, a beep, the word "Copied", or the beep and the word.

One of: Do nothing, Beep, Speak, Speak and beep. Default: Beep.

<a id="speech.trim_start_when_copying"></a>

### Trim whitespace from start when copying an announcement

Whether spaces and empty lines at the start of an announcement are left out when you copy it.

Default: off.

<a id="speech.trim_end_when_copying"></a>

### Trim whitespace from end when copying an announcement

Whether spaces and empty lines at the end of an announcement are left out when you copy it.

Default: off.

<a id="settings-keyboard"></a>

## Keyboard and Mouse

<a id="keyboard.enabled"></a>

### Capture keys for Auri commands

Whether Auri captures keys for its commands. Without it Auri still announces focus and follows text.

Default: on.

<a id="keyboard.auri_keys"></a>

### Select Auri Modifier Keys

The keys that act as the Auri modifier. capslock changes the keyboard description for as long as Auri runs.

Any of: Insert, Numpad insert, Caps lock. Default: Insert, Numpad insert.

<a id="keyboard.layout"></a>

### Keyboard layout

The keyboard the default key bindings are chosen for: desktop (with a numeric keypad) or laptop.

One of: desktop, laptop. Default: desktop.

<a id="keyboard.echo"></a>

### Speak while typing

What is spoken while typing. Password fields never echo more than "star".

One of: Characters, Words, Characters and words, Off. Default: Characters.

<a id="keyboard.multiple_press_timeout"></a>

### Multiple key press timeout (ms)

The longest time, in milliseconds, between two presses that still count as pressing a shortcut twice or three times, or the Auri key twice.

From 100 to 2000. Default: 500.

<a id="keyboard.speak_command_keys"></a>

### Speak command keys

Whether the name of every key that types no character is said as it is pressed: Down arrow, Control+C, Auri+T.

Default: off.

<a id="keyboard.first_letter_navigation"></a>

### Go to items of lists by their first letters

Whether a letter typed in a list goes to the next item that begins with it, in programs whose own lists do not do that, such as file managers and dialogs built with GTK 3. When off, the letters go to the program.

Default: on.

<a id="keyboard.alert_for_spelling_errors"></a>

### Play sound for spelling errors while typing

Whether a sound is played for a word typed that the application marks as misspelled. Only while formatting.spelling_errors is on.

Default: on.

<a id="keyboard.controller_speech_interrupt"></a>

### Speech interrupt for game controllers

Whether a game controller stops speech as a key does: off; its buttons and D-pad; or those and its sticks and triggers pushed past the dead zone. Controllers are read, never taken from the game.

One of: Off, Buttons and D-pad, Buttons, D-pad, and analog sticks. Default: Off.

<a id="keyboard.controller_dead_zone"></a>

### Game controller stick dead zone (%)

How far, in percent, a game controller's stick or trigger is pushed before it stops speech.

From 5 to 90. Default: 25.

<a id="mouse.report_shape"></a>

### Report mouse shape changes

Whether the pointer's shape is said when it changes.

Default: off.

<a id="mouse.tracking"></a>

### Enable mouse tracking

Whether the text under the mouse pointer is said as the pointer moves. Auri+M also turns it on and off (Auri+Shift+M in the laptop layout).

Default: on.

<a id="mouse.text_unit"></a>

### Text unit resolution

How much of the text under the pointer is said: the character, word, line or paragraph.

One of: character, word, line, paragraph. Default: paragraph.

<a id="mouse.report_object"></a>

### Report object when mouse enters it

Whether the object the pointer comes onto is said, before its text.

Default: off.

<a id="mouse.ignore_injected"></a>

### Ignore mouse input from other applications

Whether moves and clicks that programs send are left alone: only those of a mouse are followed.

Default: off.

<a id="settings-presentation"></a>

## Objects and Auri Cursor

<a id="presentation.context"></a>

### Announce containers that are entered

Whether containers that are newly entered (dialogs, groups, lists) are announced before the object in them.

Default: on.

<a id="presentation.position"></a>

### Report object position information

Whether the position in a set is announced, as in "2 of 5".

Default: on.

<a id="presentation.description"></a>

### Report object descriptions

Whether the description of an object is announced after its states.

Default: on.

<a id="presentation.shortcut_keys"></a>

### Report object shortcut keys

Whether the key that operates an object (the accelerator of a menu item, the access key of a button) is announced after it.

Default: on.

<a id="presentation.progress_bar_output"></a>

### Progress bar output

How the progress of progress bars in the application you are in is reported: off; speak, every ten seconds and when it is done; beep, a tone that rises with it at each percent; both.

One of: Off, Speak, Beep, Speak and beep. Default: Speak.

<a id="presentation.dynamic_content"></a>

### Report dynamic content changes

Whether what an application adds by itself is said: the new text in a terminal, and what the live regions of a web page say.

Default: on.

<a id="presentation.terminal_programs"></a>

### Read programs that draw the terminal's screen

Whether programs that draw the terminal's screen themselves (dialogs, menus, file managers, editors) are read by what they show: the item a bar is on, a button, a box to tick.

Default: on.

<a id="review.follow_focus"></a>

### Follow system focus

Whether the Auri Cursor goes to the object that gets the focus.

Default: on.

<a id="review.follow_caret"></a>

### Follow system caret

Whether the Auri Cursor goes to the caret when it moves.

Default: on.

<a id="review.follow_mouse"></a>

### Follow mouse cursor

Whether the Auri Cursor goes to the object under the mouse pointer as the pointer moves.

Default: off.

<a id="review.simple_review_mode"></a>

### Simple review mode

Whether object navigation passes over what is only there for layout, and what is not shown.

Default: on.

<a id="settings-browse"></a>

## Browse Mode

<a id="presentation.read_pages_on_load"></a>

### Automatic Say All on page load

Whether a web page is read from its top when it has finished loading. Any key stops the reading.

Default: on.

<a id="browse.max_line_length"></a>

### Maximum number of characters on one line

The most characters on one line of a page in browse mode; a longer line is broken at a word end.

From 10 to 250. Default: 100.

<a id="browse.lines_per_page"></a>

### Number of lines per page

How many lines Page Up and Page Down move by in browse mode.

From 5 to 150. Default: 25.

<a id="browse.screen_layout"></a>

### Use screen layout (when supported)

Whether links and controls are read in the line they are in on screen. Off: each of them starts a line.

Default: on.

<a id="browse.on_page_load"></a>

### Enable browse mode on page load

Whether a page that is entered or loaded is in browse mode. Off: it starts in focus mode.

Default: on.

<a id="browse.layout_tables"></a>

### Include layout tables

Whether tables the page uses only to lay itself out are tables to the table keys, T and what is said.

Default: off.

<a id="browse.focus_mode_on_focus_change"></a>

### Automatic focus mode for focus changes

Whether focus mode is switched on and off by itself when focus moves to a control or away from it.

Default: on.

<a id="browse.focus_mode_on_caret_move"></a>

### Automatic focus mode for caret movement

Whether focus mode is switched on when the reading is moved with the arrow keys onto a control that is typed into.

Default: off.

<a id="browse.mode_sounds"></a>

### Audio indication of focus and browse modes

Whether a sound, instead of words, tells that browse mode or focus mode was switched on.

Default: on.

<a id="browse.trap_keys"></a>

### Trap all non-command gestures from reaching the document

Whether keys that are no command in browse mode are kept from the page. Off: they reach it.

Default: on.

<a id="browse.find_history"></a>

### Keep search history

Whether the texts looked for are kept, for choosing again until Auri exits.

Default: on.

<a id="browse.native_selection"></a>

### Native selection mode

Whether what is selected in browse mode is selected in the page itself too, where it is shown and from where copying takes it.

Default: off.

<a id="settings-formatting"></a>

## Documents

<a id="formatting.clickable"></a>

### Clickable

Whether an element of a page that does something when it is clicked is said to be clickable.

Default: on.

<a id="formatting.table_headers"></a>

### Headers

Which headers of a table are said when a cell is come to: those of its row and its column, of its row, of its column, or none.

One of: Rows and columns, Rows, Columns, Off. Default: Rows and columns.

<a id="formatting.cell_coordinates"></a>

### Cell coordinates

Whether the row and column of a cell of a table are said when it is come to.

Default: on.

<a id="formatting.revisions"></a>

### Editor revisions

Whether text a page marks as inserted or deleted is said to be so.

Default: on.

<a id="formatting.highlight"></a>

### Highlighted (marked) text

Whether text a page highlights (marks) is said to be so.

Default: on.

<a id="formatting.font_name"></a>

### Font name

Whether the name of the font is said where it changes, as the caret moves through the text of an office document, and by the command that reports formatting.

Default: off.

<a id="formatting.font_size"></a>

### Font size

Whether the size of the font is said where it changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.font_attributes"></a>

### Font attributes

Whether bold, italic, underlined and struck-through text is said to be so where that changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.superscripts"></a>

### Superscripts and subscripts

Whether superscript and subscript text is said to be so where that changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.colors"></a>

### Colors

Whether the colors of text are said where they change, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.style"></a>

### Style

Whether the style of a paragraph (Heading 1, Body Text) is said where it changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.spelling_errors"></a>

### Spelling or grammar errors

Whether text the spelling checker marks as misspelled is said to be so, as the caret comes to it in the text of an office document.

Default: on.

<a id="formatting.pages"></a>

### Pages

Whether the page is said when the caret comes to another page of an office document.

Default: on.

<a id="formatting.line_numbers"></a>

### Line numbers

Whether the number of the line on its page is said as the caret moves through an office document.

Default: off.

<a id="formatting.line_indentation"></a>

### Line indentation reporting

How the white space a line begins with is reported when a line is read: not at all, in words (4 space, tab), by a tone that rises with it, or both; only where it changes.

One of: Off, Speech, Tones, Both Speech and Tones. Default: Off.

<a id="formatting.ignore_blank_lines"></a>

### Ignore blank lines for line indentation reporting

Whether blank lines are passed over when line indentation is reported: the line after one is compared with the line before it.

Default: off.

<a id="formatting.indent_tone_duration"></a>

### Indent tone duration (ms)

How long the tone of line indentation lasts, in milliseconds.

From 10 to 2000. Default: 40.

<a id="formatting.paragraph_indentation"></a>

### Paragraph indentation

Whether the indentation of a paragraph is said where it changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.line_spacing"></a>

### Line spacing

Whether the line spacing of a paragraph is said where it changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.alignment"></a>

### Alignment

Whether the alignment of a paragraph is said where it changes, as the caret moves through the text of an office document.

Default: off.

<a id="formatting.links"></a>

### Links

Whether a link in the text of an office document is said to be one where the caret comes to it.

Default: on.

<a id="formatting.comments"></a>

### Comments

Whether a comment in a document, and a comment on a cell of a spreadsheet, is said to be there.

Default: on.

<a id="formatting.after_cursor"></a>

### Report formatting changes after the cursor

Whether formatting that changes inside a line is said where it changes when the line is read, not only where the caret is.

Default: off.

<a id="tables.spreadsheet_row"></a>

### Speak full row in spreadsheets

Whether all of the row (the cells of it that are on screen) is read when a cell of another row of a spreadsheet is come to.

Default: off.

<a id="tables.spreadsheet_range"></a>

### Always speak selected spreadsheet range

Whether all of what is selected in a spreadsheet is said whenever the selection changes, instead of what was added to it or taken from it.

Default: off.

<a id="spelling.spell_error"></a>

### Spell error

Whether the misspelled word a spelling checker's window shows is also spelled letter by letter.

Default: on.

<a id="spelling.spell_suggestion"></a>

### Spell suggestion

Whether the suggestion a spelling checker's window chose is also spelled letter by letter.

Default: on.

<a id="spelling.present_context"></a>

### Present context of error

Whether the sentence the misspelled word is in is said after the word.

Default: on.

<a id="math.language"></a>

### Language

The language formulas are said in. auto: the language of the text around them, or English where there are no words of mathematics in it.

One of: Automatic, German, Greek, English, Spanish, Finnish, French, Hungarian, Indonesian, Norwegian, Polish, Portuguese, Russian, Swedish, Vietnamese, Chinese. Default: Automatic.

<a id="math.speech_style"></a>

### Speech style

How formulas are put into words: as they are read in a classroom (ClearSpeak), or shorter, with where a part ends said only where it is unclear (SimpleSpeak).

One of: ClearSpeak, SimpleSpeak. Default: ClearSpeak.

<a id="math.speech_verbosity"></a>

### Speech verbosity

How many words are used for a formula.

One of: Terse, Medium, Verbose. Default: Medium.

<a id="math.navigation_mode"></a>

### Default navigation mode

What the arrows go by in a formula: its parts as they belong together (Enhanced), its characters but for fractions, roots and the like (Simple), or every character (Character).

One of: Enhanced, Simple, Character. Default: Enhanced.

<a id="math.navigation_verbosity"></a>

### Navigation verbosity

How much is said of where the arrows go in a formula.

One of: Terse, Medium, Verbose. Default: Medium.

<a id="math.auto_zoom_out"></a>

### Automatically zoom out of two-dimensional notation

Whether the arrows go out of a fraction, a root, a script or a table at its end by themselves; otherwise only Up does.

Default: on.

<a id="math.copy_as"></a>

### Copy math as

What Control+C copies the part of a formula you are on as.

One of: MathML, LaTeX, ASCIIMath, Speech. Default: MathML.

<a id="math.braille_code"></a>

### Braille output code

The braille code formulas are shown in. auto: the one used where Auri's language is spoken.

One of: Automatic, Nemeth, UEB, ASCIIMath, LaTeX, CMU, French, Russian, Swedish, Vietnamese. Default: Automatic.

<a id="settings-braille"></a>

## Braille

<a id="braille.display"></a>

### Braille display

Whether Auri shows what it reads on a braille display that BRLTTY drives, whenever there is one (automatic), or not (off).

One of: Automatic, No braille. Default: Automatic.

<a id="braille.table"></a>

### Output table

The liblouis table braille is written in, such as en-ueb-g2.ctb. Unset: the table of Auri's language.

Default: unset.

<a id="braille.input_table"></a>

### Input table

The liblouis table what is typed on the display's braille keyboard is read in, such as en-ueb-g2.ctb. Unset: the table of Auri's language.

Default: unset.

<a id="braille.expand_at_cursor"></a>

### Expand to computer braille for the word at the cursor

Whether the word at the cursor is shown in computer braille.

Default: on.

<a id="braille.mode"></a>

### Braille mode

What the display shows: what the focus, the caret or the Auri Cursor is on (follow_cursors), or everything Auri says (speech_output).

One of: follow cursors, display speech output. Default: follow cursors.

<a id="braille.show_cursor"></a>

### Show cursor

Whether the cursor is shown on the display.

Default: on.

<a id="braille.cursor_blink"></a>

### Blink cursor

Whether the cursor blinks.

Default: on.

<a id="braille.cursor_blink_rate"></a>

### Cursor blink rate (ms)

How many milliseconds the cursor is shown, and then not, while it blinks.

From 200 to 2000. Default: 500.

<a id="braille.cursor_shape_focus"></a>

### Cursor shape for focus

The dots of the cursor while the display follows the focus and the caret.

One of: Dots 7 and 8, Dot 8, All dots. Default: Dots 7 and 8.

<a id="braille.cursor_shape_review"></a>

### Cursor shape for review

The dots of the cursor while the display follows the Auri Cursor.

One of: Dots 7 and 8, Dot 8, All dots. Default: Dot 8.

<a id="braille.show_messages"></a>

### Show messages

How Auri's messages are shown: for the timeout below, until a key is pressed (indefinitely), or not at all (off).

One of: Use timeout, Show indefinitely, Disabled. Default: Use timeout.

<a id="braille.message_timeout"></a>

### Message timeout (sec)

How many seconds a message stays on the display.

From 1 to 20. Default: 4.

<a id="braille.tether"></a>

### Tether Braille

What the display follows: the focus and the caret, the Auri Cursor (review), or whichever moved last (auto).

One of: automatically, to focus, to review. Default: automatically.

<a id="braille.routing_moves_caret"></a>

### Move system caret when routing review cursor

Whether the caret goes along when a routing key of the display moves the Auri Cursor: never, only while the display follows whichever cursor moved last (automatic), or always.

One of: Never, Only when tethered automatically, Always. Default: Never.

<a id="braille.read_by_paragraph"></a>

### Read by paragraph

Whether the display shows whole paragraphs, and its line keys move by them, rather than single lines.

Default: off.

<a id="braille.paragraph_start_marker"></a>

### Paragraph start marker

What is shown before a paragraph while the display shows whole paragraphs: nothing, a space, or a pilcrow (¶).

One of: No paragraph start marker, Space, Pilcrow (¶). Default: No paragraph start marker.

<a id="braille.focus_context"></a>

### Focus context presentation

What is shown before the focus: the containers that changed (changed), as many as fit (fill), or only when scrolling back (scroll).

One of: Fill display for context changes, Always fill display, Only when scrolling back. Default: Fill display for context changes.

<a id="braille.interrupt_speech"></a>

### Interrupt speech while scrolling

Whether scrolling the display stops speech. Its other keys always do.

Default: on.

<a id="braille.show_selection"></a>

### Show selection

Whether the selected text is marked with dots 7 and 8.

Default: on.

<a id="braille.speak_on_routing"></a>

### Speak character when routing cursor in text

Whether the character is said that a routing key of the display brings the cursor to.

Default: off.

<a id="braille.speak_on_navigating"></a>

### Speak when navigating by line or paragraph

Whether the line or paragraph is said that the display's keys move to.

Default: off.

<a id="braille.auto_scroll_rate"></a>

### Automatic scroll rate

How fast the display scrolls by itself, in cells a second, once automatic scrolling is switched on with its key.

From 1 to 20. Default: 10.

<a id="braille.text_wrap"></a>

### Text wrap

Whether the display ends at a word boundary rather than in the middle of a word (word), or also between two syllables of a word (syllable), shows with dots 7 and 8 after the last cell that a word goes on (mark), or just uses every cell (off).

One of: At word boundaries, At word or syllable boundaries, Show mark when words are cut, Off. Default: At word boundaries.

<a id="braille.unicode_normalization"></a>

### Unicode normalization

Whether characters that are another way of writing letters, such as ligatures, bold letters of mathematics and letters in circles, are shown as those letters.

Default: off.

<a id="braille.formatting_display"></a>

### Formatting display

How bold, italic and underlined text is shown on the display: not at all (off), with the signs of the braille table (liblouis), or with marks where it starts and ends (tags), which also tell struck-through text.

One of: Off, Liblouis, Tags. Default: Off.

<a id="braille.spelling_errors"></a>

### Show spelling and grammar errors

Whether marks on the display tell where text starts and ends that the application marks as misspelled or as a grammar error.

Default: off.

<a id="braille.live_regions"></a>

### Report live regions

Whether what a page announces by itself, such as a new message in a chat, is shown on the display too.

Default: on.

<a id="settings-vision"></a>

## Vision and OCR

<a id="screen_curtain.enabled"></a>

### Make screen black

Whether the screen is made black, from when Auri starts. Auri+Control+Escape makes it black until Auri ends; pressed twice, until it is turned off.

Default: off.

<a id="screen_curtain.warn_on_load"></a>

### Always show a warning when enabling Screen Curtain

Whether Auri asks before it makes the screen black.

Default: on.

<a id="screen_curtain.play_toggle_sounds"></a>

### Play sound when toggling Screen Curtain

Whether a sound is played as the screen is made black and shown again.

Default: on.

<a id="visual_highlight.enabled"></a>

### Enable Highlighting

Whether frames are drawn on the screen around the focus, the navigator object and the browse mode cursor.

Default: off.

<a id="visual_highlight.focus"></a>

### Highlight system focus

Whether the object that has the focus is framed: dashed blue, solid blue when it is the navigator object too.

Default: on.

<a id="visual_highlight.navigator"></a>

### Highlight navigator object

Whether the navigator object is framed: solid pink.

Default: on.

<a id="visual_highlight.browse_mode"></a>

### Highlight browse mode cursor

Whether the browse mode cursor is framed: yellow.

Default: on.

<a id="ocr.language"></a>

### Recognition language

The code of the language Tesseract recognizes (eng, tur...). Unset: Auri's language where Tesseract has its data, else the first it has.

Default: unset.

<a id="ocr.auto_refresh"></a>

### Periodically refresh recognized content

Whether a recognition result is recognized again every second and a half while it is read; new text is said.

Default: off.

<a id="ocr.auto_say_all"></a>

### Automatically say all on result

Whether a recognition result is read from start to end as it comes.

Default: off.

<a id="settings-remote"></a>

## Remote Access

<a id="remote.enabled"></a>

### Enable Remote Access

Whether Remote Access can be used: controlling another computer, or being controlled from one.

Default: off.

<a id="remote.confirm_disconnect_as_follower"></a>

### Confirm before disconnecting when controlled

Whether Auri asks before it disconnects from a session in which this computer is controlled.

Default: on.

<a id="remote.mute_on_local_control"></a>

### Mute when controlling the local computer

Whether the speech of the controlled computer is muted while the keyboard controls this computer.

Default: off.

<a id="remote.autoconnect"></a>

### Automatically connect after Auri starts

Whether Auri joins the session below when it starts.

Default: off.

<a id="remote.mode"></a>

### Mode

The role of this computer in the session joined at start: follower (controlled) or leader (controlling).

One of: Allow this computer to be controlled, Control another computer. Default: Allow this computer to be controlled.

<a id="remote.server"></a>

### Server

Where the server of that session is: existing (the host below) or local (hosted on this computer, on the port below).

One of: Use existing, Host locally. Default: Use existing.

<a id="remote.host"></a>

### Host

The server to join at start, as host or host:port.

Default: unset.

<a id="remote.port"></a>

### Port

The port a server hosted on this computer listens on.

From 1 to 65535. Default: 6837.

<a id="remote.key"></a>

### Key

The key of the session joined at start.

Default: unset.

<a id="settings-agent"></a>

## Auri Agent

<a id="agent.enabled"></a>

### Enable Auri Agent

Whether Auri Agent can be used: a language model that reads the window in front and works in it for you. What is in that window is sent to the provider chosen below.

Default: off.

<a id="agent.provider"></a>

### Provider

Who runs the model: Claude (Anthropic), OpenAI, Gemini (Google), or Ollama, which runs a model on this computer.

One of: Claude (Anthropic), OpenAI, Gemini (Google), Ollama (on this computer). Default: Claude (Anthropic).

<a id="agent.anthropic_model"></a>

### Claude model

The Claude model asked; unset: the one Auri chose (claude-haiku-5-5).

Default: unset.

<a id="agent.openai_model"></a>

### OpenAI model

The OpenAI model asked; unset: the one Auri chose (gpt-6.1-terra).

Default: unset.

<a id="agent.gemini_model"></a>

### Gemini model

The Gemini model asked; unset: the one Auri chose (gemini-4-hydrogen).

Default: unset.

<a id="agent.ollama_model"></a>

### Ollama model

The model Ollama runs; unset: the one Auri chose (qwen3:8b).

Default: unset.

<a id="agent.openai_address"></a>

### OpenAI address

Where OpenAI's API is asked, for a service that speaks it elsewhere; unset: at OpenAI. Must begin with https://.

Default: unset.

<a id="agent.ollama_address"></a>

### Ollama address

Where Ollama runs; unset: on this computer (http://localhost:11434). Another computer must be given with https://.

Default: unset.

<a id="agent.ollama_context"></a>

### Ollama context size (tokens)

How many tokens a model of Ollama keeps in mind. More reads longer windows and needs more memory.

From 4096 to 262144. Default: 16384.

<a id="agent.effort"></a>

### Thinking effort

How hard the model thinks before it acts. Higher is slower and costs more; automatic is what Auri found to work at the lowest price with each provider.

One of: Automatic, Low, Medium, High. Default: Automatic.

<a id="agent.permission"></a>

### Ask before steps

When Auri asks before the agent does a step: before every step, before steps that matter (sending, deleting, buying, publishing), or never. Writing into a password field is always asked about.

One of: Before every step, Before steps that matter, Never. Default: Before steps that matter.

<a id="agent.speak_steps"></a>

### Speak each step

Whether each step is said as the agent does it.

Default: on.

<a id="agent.chat_returns"></a>

### Bring the chat back when the agent has answered

Whether the chat window comes back by itself when the agent has answered. Without it the answer is said, and is in the chat when the chat is opened.

Default: off.

<a id="agent.per_application"></a>

### A conversation of its own for each application

Whether each application has a conversation of its own with the agent: the chat opened in another application starts empty, and what was said in an application is there again when the chat is opened in it. Without it there is one conversation for all applications.

Default: on.

<a id="agent.screenshots"></a>

### Allow pictures of the window

Whether the agent may send pictures of the window in front to the model, for windows that offer nothing to a screen reader.

Default: off.

<a id="agent.max_steps"></a>

### Most steps of a task

How many turns a task may take before the agent stops.

From 3 to 100. Default: 25.

<a id="agent.timeout"></a>

### Answer timeout (seconds)

How long the model may take to answer, in seconds.

From 10 to 900. Default: 120.

<a id="agent.instructions"></a>

### Your instructions for the agent

What you tell the agent beside Auri's own instructions: how to address you, what to keep in mind.

Default: unset.

<a id="settings-resources"></a>

## Resource Monitor

<a id="resource_monitor.lock_layer"></a>

### Lock Resource Monitor layer when the layer command is pressed

How often Auri+Shift+E is pressed for the keys of the Resource Monitor to stay on until Escape or a key that is not one of them: once, or repeatedly (twice). Pressed once then, they go off after one report.

One of: Once, Repeatedly. Default: Once.

<a id="resource_monitor.temperature_unit"></a>

### Temperature unit

The unit the Resource Monitor says temperatures in.

One of: Celsius, Fahrenheit. Default: Celsius.

<a id="resource_monitor.wifi_notices"></a>

### Wi-Fi connect/disconnect status notification

How Auri tells by itself that the computer was connected to a wireless network or disconnected, and that wireless devices were enabled or disabled: not at all (off), with a message, with a sound, or with both.

One of: Off, Message, Sound, Message and sound. Default: Message and sound.

<a id="resource_monitor.size_notation"></a>

### Memory and storage size notation

How the Resource Monitor writes sizes: 6.40G (traditional), 6.40 GB (alternative), 6.40 gigabytes (verbose), 6.40 GiB (iec), all by 1024; or 6.87 GB by 1000 (si).

One of: Traditional (K, M, G), Alternative (KB, MB, GB), Verbose (kilobytes, megabytes), IEC (KiB, MiB, GiB), SI decimal (kB, MB, GB). Default: Alternative (KB, MB, GB).
