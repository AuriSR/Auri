<a id="AuriCursor"></a>

# The Auri Cursor and Object Navigation

The Auri Cursor is Auri's review cursor. It reads what is shown by line, word and character without moving the focus or the caret, so you can look around and stay where you were working. It is always there: there is nothing to turn on. If you know NVDA, the Auri Cursor is NVDA's review cursor; in the desktop layout it has NVDA's keys, with the Auri key in the place of the NVDA key.

The object the Auri Cursor reviews is called the navigator object. With [object navigation](#ObjectNavigation) you move the navigator object from object to object, also to objects the keyboard cannot reach.

In the desktop layout, the keys of the numeric keypad belong to the Auri Cursor only while Num Lock is off. With Num Lock on, they type their digits as before. The keys that use the Auri key with the keypad work whether Num Lock is on or off. The laptop layout has keys of its own for everything; they are given in the tables below.

<a id="ReviewModes"></a>

## Review Modes

The Auri Cursor reviews in one of three modes. Switch between them with these keys:

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Auri cursor: next review mode | Auri+Numpad 7 | Auri+Page Up | Switches to the next review mode and puts the Auri Cursor at the navigator object. |
| Auri cursor: previous review mode | Auri+Numpad 1 | Auri+Page Down | Switches to the previous review mode and puts the Auri Cursor at the navigator object. |

Auri says the new mode, "Object review", "Document review" or "Screen review", and the line the Auri Cursor is on. When there is no other mode, Auri says "No next review mode" or "No previous review mode".

<a id="ObjectReview"></a>

### Object Review

Object review is the mode the Auri Cursor starts in. It reviews only the navigator object: the text of a text field or a terminal, or the name of a button. It shows what is visible of the object: text scrolled out of view is not there, and a terminal shows its screen.

<a id="DocumentReview"></a>

### Document Review

Document review is there only in [browse mode](browse-mode.md#BrowseMode). It reviews the whole document, by the lines, words and characters of browse mode, without moving where browse mode is reading. Object review becomes document review by itself when you move the reading in browse mode, and document review becomes object review where there is no browse mode.

<a id="ScreenReview"></a>

### Screen Review

Screen review reviews the whole window, dialog or menu the focus is in, as it appears on the screen. What is side by side on the screen is one line, read from left to right. A check box or a radio button says its state first ("checked Play sound"), and a label stays beside what it labels ("Name: Ada Lovelace"). What a password field holds is never read.

If an application does not answer, Auri says "The application is not responding". If a window could not be read whole, Auri says "Not all of the window could be read".

<a id="ReviewingText"></a>

## Reviewing Text

These keys move the Auri Cursor and read what it comes to. The focus and the caret do not move.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Auri cursor: top line | Shift+Numpad 7 | Auri+Control+U | Moves to the top line of what is reviewed and reads it. |
| Auri cursor: previous line | Numpad 7 | Auri+U | Moves to the previous line and reads it. |
| Auri cursor: current line | Numpad 8 | Auri+I | Reads the current line. Pressed twice, spells it. Pressed three times, spells it with a word for each letter. |
| Auri cursor: next line | Numpad 9 | Auri+O | Moves to the next line and reads it. |
| Auri cursor: bottom line | Shift+Numpad 9 | Auri+Control+O | Moves to the bottom line and reads it. In a terminal, this is the last line that has text. |
| Auri cursor: previous word | Numpad 4 | Auri+J | Moves to the previous word and reads it. |
| Auri cursor: current word | Numpad 5 | Auri+K | Reads the current word. Pressed twice, spells it. Pressed three times, spells it with a word for each letter. |
| Auri cursor: next word | Numpad 6 | none | Moves to the next word and reads it. |
| Auri cursor: start of line | Shift+Numpad 1 | Auri+Home | Moves to the first character of the line and reads it. |
| Auri cursor: previous character | Numpad 1 | Auri+M | Moves to the previous character of the line and reads it. |
| Auri cursor: current character | Numpad 2 | Auri+Comma | Reads the current character. Pressed twice, says a word for the letter, such as "Lima". Pressed three times, says its value in decimal and hexadecimal. |
| Auri cursor: next character | Numpad 3 | Auri+Period | Moves to the next character of the line and reads it. |
| Auri cursor: end of line | Shift+Numpad 3 | Auri+Control+M | Moves to the last character of the line and reads it. |
| Auri cursor: word above | Auri+Shift+Numpad 4 | Auri+Control+J | Moves to the word above the current word and reads it. |
| Auri cursor: word below | Auri+Shift+Numpad 6 | Auri+Control+L | Moves to the word below the current word and reads it. |

On the desktop keypad, the keys form a grid of three by three. From top to bottom the rows are line, word and character; from left to right they are previous, current and next.

| Unit | Previous | Current | Next |
|---|---|---|---|
| Line | Numpad 7 | Numpad 8 | Numpad 9 |
| Word | Numpad 4 | Numpad 5 | Numpad 6 |
| Character | Numpad 1 | Numpad 2 | Numpad 3 |

A word goes on across lines; a character stays in its line. On an empty line or word Auri says "blank", and on spaces only, "white space". When you try to go past an edge, Auri says "Top", "Bottom", "Left" or "Right", and then what the Auri Cursor is on.

In the laptop layout, the next word has no key: Auri+L reads the current line there. On keyboards where the brackets or the semicolon are not keys of their own, such as the Turkish Q keyboard, the laptop keys that use them cannot be typed; you can give those commands other keys in the [Input Gestures](getting-started.md#InputGestures) window.

When a terminal writes something while you are reviewing it, Auri does not read it over your review, and the Auri Cursor stays where it is; the next key of the Auri Cursor sees what was written. This lasts five seconds after your last Auri Cursor key, and ends at once when you press a key that goes to the terminal.

<a id="ObjectNavigation"></a>

## Object Navigation

Object navigation moves the navigator object between objects, without moving the focus. Objects are arranged in a tree: a list holds its items, so to reach the items you move into the list, and to leave them you move to the list again. Each object is said as the focus would be, such as "Play sound, check box, checked".

If you would rather go through every object one after another, use the commands of the flattened view: they go into an object when it holds others, and out of it when it ends.

Object navigation stays inside the window the focus is in. When the focus moves, the navigator object goes to the focus again.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Report navigator object | Auri+Numpad 5 | Auri+Shift+O | Says the navigator object, read fresh. Pressed twice, spells its name and value. Pressed three times, copies its name and value to the clipboard. |
| Navigator object: containing object | Auri+Numpad 8 | Auri+Shift+Up Arrow | Moves to the object that holds the navigator object. |
| Navigator object: previous | Auri+Numpad 4 | Auri+Shift+Left Arrow | Moves to the previous object. |
| Navigator object: next | Auri+Numpad 6 | Auri+Shift+Right Arrow | Moves to the next object. |
| Navigator object: first inside | Auri+Numpad 2 | Auri+Shift+Down Arrow | Moves to the first object inside the navigator object. |
| Navigator object: previous in flattened view | Auri+Numpad 9 | Auri+Shift+Left Bracket | Moves to the previous object in a flattened view of the object tree. |
| Navigator object: next in flattened view | Auri+Numpad 3 | Auri+Shift+Right Bracket | Moves to the next object in a flattened view of the object tree. |
| Activate navigator object | Auri+Numpad Enter | Auri+Enter | Performs the default action of the navigator object, such as pressing a button. Auri says "Activate", or "No action" when there is nothing to do. |
| Simple review mode | none | none | Turns simple review mode on or off. |

At an edge Auri says "No next", "No previous", "No containing object" or "No objects inside".

[Simple review mode](settings.md#review.simple_review_mode), on by default, passes over objects that are only there for layout, such as an unnamed panel or section, and objects that are not shown. With it off, the containing, next, previous and first objects are every object. The flattened view always passes over them.

<a id="ReviewAndFocus"></a>

## The Auri Cursor, the Focus and the Mouse

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Auri cursor to focus | Auri+Numpad Minus | Auri+Backspace | Brings the Auri Cursor and the navigator object back to the focus, and to the caret if there is one. Auri says "Move to focus" and the focus. |
| Focus to Auri cursor | Auri+Shift+Numpad Minus | Auri+Shift+Backspace | Moves the focus, and the caret if there is one, to where the Auri Cursor is, in one press. Auri says the word the caret came to, or the new focus. When nothing could move, Auri says "Location unchanged". |
| Route in | Auri+Numpad Plus | Auri+Apostrophe | With the [Touch Cursor](touch-cursor.md#TouchCursor) on, brings the Touch Cursor to the focus. Otherwise moves the focus to where the Auri Cursor is, as Focus to Auri cursor does. |
| Auri cursor: left click | Numpad Divide | Auri+7 | Presses or clicks what the Auri Cursor is on. Auri says "Left click". |
| Auri cursor: right click | Numpad Multiply | Auri+8 | Right-clicks what the Auri Cursor is on, which usually opens its context menu. Auri says "Right click". |
| Mouse to Auri cursor | Auri+Numpad Divide | Auri+9 | Moves the mouse pointer to where the Auri Cursor is. |
| Auri cursor to mouse | Auri+Numpad Multiply | Auri+Shift+N | Moves the Auri Cursor to the object under the mouse pointer and reads it. Auri says "Move navigator object to mouse" and the object. |

To click, Auri first asks the object itself to act where it can, and otherwise clicks there with the mouse pointer. When neither is possible, Auri says "The pointer cannot be used here". The mouse pointer can be moved and found only in an X11 session.

<a id="ReviewSayAll"></a>

## Say All with the Auri Cursor

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Auri cursor: say all | Numpad Plus | Auri+Semicolon | Reads from the Auri Cursor to the end of what it reviews, moving the Auri Cursor along. Any key stops it. |

In document review, this is browse mode's say all, started from the Auri Cursor.

<a id="ReviewFind"></a>

## Finding Text with the Auri Cursor

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Auri cursor: find | Numpad Delete | Auri+Left Bracket | Asks for a text and moves the Auri Cursor to where it is shown next. |
| Auri cursor: find next | Auri+Control+Numpad Delete | Auri+Right Bracket | Moves to the next place the text looked for last is shown. |
| Auri cursor: find previous | Auri+Control+Shift+Numpad Delete | Auri+Control+Right Bracket | Moves to the previous place the text looked for last is shown. |

Auri says "Type the text you wish to find". Type the text, and Auri says each character; press Enter to look for it, or Escape to give up. Auri reads the line where the text was found, or says that it was not found. Capital and small letters are alike, and the search does not wrap around. In document review, browse mode's find is used instead.

<a id="ReviewCopy"></a>

## Selecting and Copying with the Auri Cursor

You can copy text from what the Auri Cursor reviews, from a start you mark to where the Auri Cursor is.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Auri cursor: mark start | Auri+F9 | Auri+F9 | Marks where the Auri Cursor is as the start of the text to select or copy. Auri says "Start marked". |
| Auri cursor: move to start marker | Auri+Shift+F9 | Auri+Shift+F9 | Moves the Auri Cursor back to the start marker and reads the character there. |
| Auri cursor: select then copy | Auri+F10 | Auri+F10 | Pressed once, selects the text from the start marker up to and including the Auri Cursor. Pressed twice, copies it to the clipboard. |
| Auri cursor: copy | Auri+Shift+Numpad 8 | Auri+Shift+I | Copies what the Auri Cursor read last to the clipboard: the line, the word, the character or the object. |
| Auri cursor: append | Auri+Control+Numpad 8 | Auri+Control+I | Adds what the Auri Cursor read last to the text on the clipboard, on a line of its own. |

The text can be selected only in document review. In object and screen review Auri says "Can't select text, press twice to copy"; press Auri+F10 twice to copy it. When it is copied, Auri says "Copied to clipboard:" and the text, and the start marker is let go. Without a start marker, Auri says "No start marker set". A start marker belongs to one window or one document.

The quickest way to copy a line, for example from a terminal: read it with the Auri Cursor, then press Auri+Shift+Numpad 8 (Auri+Shift+I in the laptop layout). Auri says "Copied contents to clipboard." Read another line and press Auri+Control+Numpad 8 (Auri+Control+I) to add it: "Appended contents to clipboard." These commands copy whatever was read last: a line, a word, a character, or the object that object navigation or the Touch Cursor went to, by its name and value. When nothing was read yet, or the focus moved since, the line the Auri Cursor is on is copied and read. When you pressed other keys since, Auri also reads what it copied. When there is nothing to copy, Auri says "No text to copy" and leaves the clipboard as it is.

<a id="ReviewLocation"></a>

## Reporting the Location

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Report Auri cursor location | Auri+Shift+Numpad Delete | Auri+Shift+Delete | Says how far into the text the Auri Cursor is, in percent, and where its character is on the screen. Without text, says where the navigator object is on the screen, such as "Object edges positioned 7.0 percent from left edge of screen". Pressed twice, says where the object is. |

When there is nothing to tell, Auri says "No location information". In a Wayland session, the place of an object on the screen is told on GNOME, KDE Plasma and sway, for the window in front.

<a id="FollowFocusAndCaret"></a>

## Following the Focus, the Caret and the Mouse

By default the Auri Cursor goes to the object that gets the focus, and in object review it follows the caret when you move it with a key. A key that moves neither leaves the Auri Cursor where it is. These settings are in the [Objects and Auri Cursor](settings.md#settings-presentation) category:

* [Follow system focus](settings.md#review.follow_focus): the Auri Cursor goes to the object that gets the focus. On by default.
* [Follow system caret](settings.md#review.follow_caret): the Auri Cursor goes with the caret when it moves. On by default.
* [Follow mouse cursor](settings.md#review.follow_mouse): the Auri Cursor goes to the object under the mouse pointer as it moves. Off by default.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Caret moves review cursor | Auri+6 | Auri+6 | Turns Follow system caret on or off: "caret moves review cursor off". |
| Focus moves navigator object | Auri+7 | none | Turns Follow system focus on or off: "focus moves navigator object off". |
