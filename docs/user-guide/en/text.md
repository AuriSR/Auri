<a id="Text"></a>

# Reading and Editing Text

When the focus is on something that holds text, such as a text field, a document or a terminal, you move through the text with the system caret. This chapter describes what Auri says as you read, select and type.

<a id="SystemCaret"></a>

## Navigating with the System Caret

Move the caret with the arrow keys, Home, End, Page Up, Page Down and the Control key, as you always do. Auri says:

| When you | Auri says |
|---|---|
| move by character (Left Arrow, Right Arrow), or to the start or end of the line (Home, End) | The character at the caret, by its name where it has one, such as "space" or "dot"; a capital letter is told [as you chose](speech.md#CapitalLetters). At the end of a line or of the text, "blank". |
| move by word (Control+Left Arrow, Control+Right Arrow) | The word. |
| move by line (Up Arrow, Down Arrow), by page, or to the start or end of the text (Control+Home, Control+End) | The line. An empty line is "blank". |
| move by paragraph (Control+Up Arrow, Control+Down Arrow) | The paragraph. |
| press Backspace | The character you removed. |
| press Control+Backspace | The word you removed. In a password, how many characters went. |
| press Delete | The character at the caret afterwards. |
| press Control+Delete | The word at the caret afterwards. |
| paste | The text you pasted. When it is longer than 500 characters, how many characters were pasted. |
| move the focus into a text field | Its name and role, and the line the caret is on. A field you can read but not change is "read only". |

Some programs show long texts that you can read but not change, such as a help page or a licence, and only scroll them with the arrow keys. In programs built with Qt, Auri moves the caret there itself, so that you can read the text by line, word and character as you read any other.

Programs do not agree on where Control+Right Arrow stops. Auri looks at where the caret stopped, and says the word it passed or the word it came to, so no word is said twice and none is skipped.

When the caret moves without a key of yours, for example because the program moved it, Auri says nothing. When you move quickly, only the last place is said.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Read current line | Auri+Up Arrow | Auri+L | Reads the line the caret is on. Pressed twice, spells it. |
| Read selection | Auri+Shift+Up Arrow | Auri+Shift+S | Reads the selected text, or says "No selection". |
| Say all | Auri+Down Arrow | Auri+A | Reads from the caret to the end of the text, moving the caret along. See [Say All](#SayAll). |
| Report formatting | Auri+F | Auri+F | Says the formatting at the caret. See [Document Formatting](#DocumentFormatting). |
| Report caret location | Auri+Numpad Delete | none | Says how far into the text the caret is, in percent, and where its character is on the screen, such as "65%, at 10, 160". Without text, says where the focused object is on the screen. Pressed twice, says where the object is. |

To hear the letters of a word spelled with a word for each letter, such as "Lima", use the [Auri Cursor](auri-cursor.md#ReviewingText). It follows the caret, so its keys for the current word and character read what is at the caret.

<a id="Selection"></a>

## Selecting Text

Select text as you always do: Shift with a key that moves the caret, or a shortcut of the program such as Control+A. Auri says what was added to the selection, such as "world selected", or what was taken away, such as "world unselected". A long selection is said by its number of characters.

To hear everything that is selected, press Auri+Shift+Up Arrow (laptop layout: Auri+Shift+S). Auri says "selected" and the text.

<a id="WindowText"></a>

## The Text of the Window

Press Auri+Control+W to have all the text of the window you are in shown in a window of its own.
There you read it with the arrow keys, select with Shift, and copy with Control+C or the Copy button, also where the program itself lets you select nothing.
It holds what was in the window when you pressed the key, what is scrolled out of view included as far as the program tells it. What is in password fields is left out. A very long text is cut, and its last line says so.
Escape closes it.

<a id="SayAll"></a>

## Say All

Say all reads from the caret to the end of the text, and moves the caret along as it reads. Press Auri+Down Arrow (laptop layout: Auri+A). Any key stops it, and the caret stays on the line that was read last, so you can go on from there.

Auri reads without pausing at the end of each line: a sentence that goes on in the next line is read as one sentence.

In browse mode, the same key reads the document; see [Browse Mode](browse-mode.md#BrowseMode). The Auri Cursor has a say all of its own; see [Say All with the Auri Cursor](auri-cursor.md#ReviewSayAll).

While say all reads, Auri keeps the desktop from blanking the screen or locking it, as long as [Prevent display from turning off during say all or reading with braille](settings.md#general.keep_display_on) is on. It is on by default.

<a id="TypingEcho"></a>

## Typing Echo

As you type in a text field, Auri says what you typed. [Speak while typing](settings.md#keyboard.echo) in the [Keyboard and Mouse](settings.md#settings-keyboard) category chooses what:

* Characters (the default): each character as you type it.
* Words: each word when you finish it.
* Characters and words: both.
* Off: nothing.

Auri echoes typing only where text is edited.

A short buzz is played when a word you finish is misspelled, where the application checks the spelling as you type: Firefox, Chromium, LibreOffice and editors of GTK do. [Play sound for spelling errors while typing](settings.md#keyboard.alert_for_spelling_errors) in the same category turns this off. The sound also needs [Spelling or grammar errors](settings.md#formatting.spelling_errors) to be on.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Speak typed characters | Auri+2 | Auri+2 | Turns the speaking of typed characters on or off: "Speak typed characters Only in edit controls" or "Speak typed characters Off". |
| Speak typed words | Auri+3 | Auri+3 | Turns the speaking of typed words on or off. |
| Speak command keys | Auri+4 | Auri+4 | Turns on or off the speaking of keys that type no character, such as "Down arrow" or "Control+A", as you press them. Off by default. |

<a id="PasswordFields"></a>

## Password Fields

In a password field, and in anything that looks like one, Auri says "star" for each character you type, remove or move past. A line of it is said as "hidden" and its number of characters. Auri never reads, spells or copies what a password field holds.

<a id="LineIndentation"></a>

## Line Indentation

Auri can tell you how far a line is indented: by the white space it begins with. This is useful in program code and in other text where indentation matters. Choose how in [Line indentation reporting](settings.md#formatting.line_indentation), in the [Documents](settings.md#settings-formatting) category:

* Off (the default): indentation is not reported.
* Speech: in words, such as "4 space", "tab", or "no indent" for a line without any.
* Tones: by a short tone. The deeper the indentation, the higher the tone.
* Both Speech and Tones.

Indentation is reported only when it changes: a line indented like the line before it says nothing about it. Tones are played only when the [speech mode](getting-started.md#SpeechModes) is talk.

It is reported when you move by line in a text, in a document of LibreOffice and in a terminal; when you read the current line with Auri+Up Arrow; when the Auri Cursor moves by line; in browse mode as you move by line; and when the focus comes to a text whose line is indented. It is not reported during say all, nor when you move by character, word or paragraph.

[Ignore blank lines for line indentation reporting](settings.md#formatting.ignore_blank_lines) (off by default) passes over empty lines: the line after an empty line is compared with the line before it. [Indent tone duration (ms)](settings.md#formatting.indent_tone_duration) sets how long the tone lasts; it is 40 milliseconds by default.

Two commands change these settings. They have no keys, but you can give them keys in the [Input Gestures](getting-started.md#InputGestures) window, where they are in the Document formatting category.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Line indentation reporting | none | none | Cycles through line indentation settings, such as "Report line indentation Tones". |
| Ignore blank lines for line indentation reporting | none | none | Toggles on and off the ignoring of blank lines for line indentation reporting. |

<a id="DocumentFormatting"></a>

## Document Formatting

Press Auri+F to hear the formatting of the text at the caret: the indentation of the line in words, then the font, its size, its colors and the alignment. For example, on a line indented by a tab, Auri says "tab" and, after a short pause, "Monospace, 10 pt, black on white, align left". In a document of LibreOffice Writer it also says the style of the paragraph, such as "style Default Paragraph Style, Liberation Serif, 12 pt, black on white, bold, align left, line spacing single". Where there is nothing to say, Auri says "No formatting information".

As you move the caret through the text of an office document, Auri can also tell you where the formatting changes, before what the key moved by. For example, "bold" as the caret comes into bold text. The [Documents](settings.md#settings-formatting) category chooses what is reported:

* [Font name](settings.md#formatting.font_name), off by default.
* [Font size](settings.md#formatting.font_size), off by default.
* [Font attributes](settings.md#formatting.font_attributes): bold, italic, underlined and struck-through. Off by default.
* [Superscripts and subscripts](settings.md#formatting.superscripts), off by default.
* [Colors](settings.md#formatting.colors), off by default.
* [Style](settings.md#formatting.style): the style of a paragraph, such as Heading 1. Off by default.
* [Spelling or grammar errors](settings.md#formatting.spelling_errors): "spelling error" as the caret comes to a misspelled word, and "out of spelling error" as it leaves. On by default.
* [Alignment](settings.md#formatting.alignment), off by default.
* [Line spacing](settings.md#formatting.line_spacing), off by default.
* [Paragraph indentation](settings.md#formatting.paragraph_indentation), off by default.
* [Pages](settings.md#formatting.pages): the page, when the caret comes to another page. On by default.
* [Line numbers](settings.md#formatting.line_numbers): the number of the line on its page. Off by default.
* [Links](settings.md#formatting.links): "link" where the caret comes to one. On by default.
* [Comments](settings.md#formatting.comments): a comment in the text. On by default.
* [Report formatting changes after the cursor](settings.md#formatting.after_cursor): when a line is read, formatting that changes inside the line is said where it changes, not only where the caret is. Off by default.

Only what changed is said. Auri+Control+D opens the Documents category directly. The settings for web pages and tables in that category are described in [Browse Mode](browse-mode.md#BrowseMode) and [Tables](tables.md#Tables).

<a id="SpellCheck"></a>

## Spell Check

In the text of an office document, Auri says "spelling error" when the caret comes to a word the spelling checker has marked, as long as [Spelling or grammar errors](settings.md#formatting.spelling_errors) is on.

In the window of a spelling checker, such as the Spelling dialog that F7 opens in LibreOffice, Auri says the error as soon as the window opens: "Misspelled word:" and the word, the suggestion that is chosen, and the sentence the word is in ("Context is" and the sentence). After you press Ignore or Correct, Auri says the next error the same way. The [Documents](settings.md#settings-formatting) category chooses the details:

* [Spell error](settings.md#spelling.spell_error): the misspelled word is also spelled letter by letter. On by default.
* [Spell suggestion](settings.md#spelling.spell_suggestion): the suggestion is also spelled letter by letter. On by default.
* [Present context of error](settings.md#spelling.present_context): the sentence the word is in is said after it. On by default.

<a id="Terminals"></a>

## Terminals

Auri reads terminals, such as LXTerminal or Ghostty, by what appears on their screen.

| When you | Auri says |
|---|---|
| move the focus to a terminal | The window it is in, then the line the caret is on. |
| type a character | The character, by its name where it has one. Nothing when nothing appears, as when a password is asked for. |
| press Enter | What the command wrote, and the prompt after it, not the command you typed. Output that comes later is said too, after what is being said. |
| press Tab | What was completed. |
| press Backspace | What was erased. |
| press Delete | The character at the caret afterwards. |
| move with Left Arrow, Right Arrow, Home or End | The character the caret comes to; "blank" at the end. |
| move with Control+Left Arrow or Control+Right Arrow | The word. |
| press Up Arrow or Down Arrow at a prompt | The whole line the caret is on, such as a command from the history, without the prompt. |
| press Up Arrow or Down Arrow in a pager or an editor | The line that came into view, or the line the caret came to. |
| press Page Up or Page Down, also with Shift to go back in what was written | The page that came into view. Press Auri+Up Arrow to hear the line the caret is on. |
| paste | Nothing: the pasted text is not read back. |
| press a shortcut such as Control+C | What the terminal wrote for it, such as "^C". |

What the terminal writes after a key is read until you press the next key, however long the command takes. A number that changes in its place, such as a counter, is not read; as soon as words come with it, they are. Bars and percentages are described in [Progress](applications.md#TerminalProgress).

To read other parts of the screen of a terminal, use the [Auri Cursor](auri-cursor.md#AuriCursor). If you do not want to hear new output at all, turn off dynamic content changes with Auri+5.

Table mode, silence until the prompt, quiet regions, and programs that draw the screen of the terminal are described in [Working in Terminals](applications.md#WorkingInTerminals).
