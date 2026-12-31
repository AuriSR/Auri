<!-- Written by the program: see crates/auri/src/guide_reference.rs -->

<a id="KeyboardShortcuts"></a>

# Keyboard Shortcuts

All of Auri's commands and the keys they come with, in the categories of the Input Gestures window. Most keys are the same in the desktop and the laptop keyboard layout; where a command has another key in the laptop layout, it has a column of its own. You can change every key in [Input Gestures](getting-started.md#InputGestures).

Keys without the Auri key belong to Auri only where their command makes sense: the letters of browse mode in browse mode, the keys of the number pad while Num Lock is off, the keys of the Touch Cursor while the Touch Cursor is on. Only F12, Shift+F11 and Shift+F12, which go back through what Auri said, are Auri's everywhere; Auri+F2 passes such a key on to the application.

<a id="keys-speech"></a>

## Speech

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Repeat last announcement | Auri+X | same | Speaks the last announcement again. |
| Speech mode | Auri+S | same | Cycles between speech modes. |
| Speech symbol level | Auri+P | same | Cycles through speech symbol levels which determine what symbols are spoken. |
| Speak typed characters | Auri+2 | same | Cycles through options for when to speak typed characters. |
| Speak typed words | Auri+3 | same | Cycles through options for when to speak typed words. |
| Report dynamic content changes | Auri+5 | same | Toggles on and off the reporting of dynamic content changes, such as new text in terminal windows |
| Progress bar output | Auri+U | none | Toggles between beeps, speech, beeps and speech, and off, for reporting progress bar updates |
| Next synth setting | Auri+Control+Right arrow | Auri+Control+Shift+Right arrow | Moves to the next available setting in the synth settings ring. |
| Previous synth setting | Auri+Control+Left arrow | Auri+Control+Shift+Left arrow | Moves to the previous available setting in the synth settings ring. |
| Increase synth setting | Auri+Control+Up arrow | Auri+Control+Shift+Up arrow | Increases the currently active setting in the synth settings ring. |
| Decrease synth setting | Auri+Control+Down arrow | Auri+Control+Shift+Down arrow | Decreases the currently active setting in the synth settings ring. |
| Increase synth setting in a larger step | Auri+Control+Page up | Auri+Control+Shift+Page up | Increases the currently active setting in the synth settings ring in a larger step. |
| Decrease synth setting in a larger step | Auri+Control+Page down | Auri+Control+Shift+Page down | Decreases the currently active setting in the synth settings ring in a larger step. |
| Speak command keys | Auri+4 | same | Toggles on and off the speaking of command keys |
| Cycle audio ducking mode | Auri+Shift+D | same | Cycles through audio ducking modes which determine when Auri lowers the volume of other sounds |
| Copy what Auri said | F12 | same | Copies what Auri said last to the clipboard, or the earlier announcement you went back to. |
| Previous announcement | Shift+F11 | same | Goes back to what Auri said before, and says it again. |
| Next announcement | Shift+F12 | same | Goes forward to what Auri said after that, and says it again. |
| Start recording what Auri says | Auri+Shift+F11 | same | Collects everything Auri says from now on, so that it can be copied together. |
| Stop recording and copy | Auri+Shift+F12 | same | Stops collecting what Auri says, and copies all of it to the clipboard. |
| List what Auri said | Auri+H | same | Shows what Auri said so far in a window, the newest first, where it can be read and copied. |

<a id="keys-system-focus"></a>

## System focus

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Open or close the combo box | Alt+Down arrow, Alt+Up arrow | same | On a combo box that does not open with Alt+Down by itself (a drop-down of GTK 4), or in its list: opens or closes it. |
| Report focus | Auri+Tab | same | Reports the object that has focus, read fresh. Twice: spells its name. |
| Read window title | Auri+T | same | Reads the title of the active window. Twice: spells it. Three times: copies it to the clipboard. |
| Read status bar | Auri+End | Auri+Shift+End | Reads the status bar of the active window. Twice: spells it. Three times: copies it to the clipboard. |

<a id="keys-system-caret"></a>

## System caret

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Read current line | Auri+Up arrow | Auri+L | Reads the line the caret is on. Twice: spells it. |
| Read selection | Auri+Shift+Up arrow | Auri+Shift+S | Reads the selected text. |
| Say all | Auri+Down arrow | Auri+A | Reads from the caret to the end, moving the caret along. Any key stops it. |
| Read the window | Auri+B | same | Reads all controls in the active window. |
| Report details | Auri+D | same | Reads the details of what the reading is on in a document, or of the focus (aria-details). |
| Report formatting | Auri+F | same | Reports formatting info for the text under the caret. |
| Report comment | Auri+Alt+C | same | Reports the note on the current cell of a spreadsheet, or the text of the comment where the system caret is located. |
| Present the formula for the current cell | Auri+Alt+F | same | Reports the formula of the current cell of a spreadsheet, as it is written. |
| Report caret location | Auri+Numpad delete | none | Reports information about the location of the text or object at the position of system caret. Pressing twice may provide further detail. |

<a id="keys-system-status"></a>

## System status

| Command | Key | What it does |
|---|---|---|
| Report time and date | Auri+F12 | If pressed once, reports the current time. If pressed twice, reports the current date. |
| Report battery status | Auri+Shift+B | Reports battery status and time remaining if AC is not plugged in |
| Report clipboard text | Auri+C | Reports the text on the clipboard. Pressing twice spells this information. Pressing three times spells it using character descriptions. |

<a id="keys-browse-mode"></a>

## Browse mode

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Switch between browse mode and focus mode | Auri+Space | same | In a document: switches the mode. Focus mode chosen this way stays until the key is pressed again. In a text document of LibreOffice Writer, focus mode is where it starts. |
| Next row | Control+Alt+Down arrow | same | In a table of a document: moves to the cell below. |
| Previous row | Control+Alt+Up arrow | same | In a table of a document: moves to the cell above. |
| Next column | Control+Alt+Right arrow | same | In a table of a document: moves to the next cell of the row. |
| Previous column | Control+Alt+Left arrow | same | In a table of a document: moves to the previous cell of the row. |
| First row | Control+Alt+Page up | same | In a table of a document: moves to the first cell of the column. |
| Last row | Control+Alt+Page down | same | In a table of a document: moves to the last cell of the column. |
| First column | Control+Alt+Home | same | In a table of a document: moves to the first cell of the row. |
| Last column | Control+Alt+End | same | In a table of a document: moves to the last cell of the row. |
| Read row | Auri+Control+Alt+Left arrow | same | In a table of a document: reads the whole row without moving. |
| Read column | Auri+Control+Alt+Up arrow | same | In a table of a document: reads the whole column without moving. |
| Read row from here | Auri+Control+Alt+Right arrow | same | In a table of a document: reads the row from the current cell rightwards to its last cell, moving the reading along. |
| Read column from here | Auri+Control+Alt+Down arrow | same | In a table of a document: reads the column from the current cell downwards to its last cell, moving the reading along. |
| Activate current element | Enter, Numpad enter, Space, Control+Enter, Control+Numpad enter | same | In a document: follows the link, presses the button, or moves into the field the reading is on. |
| Next line | Down arrow | same | In a document: moves the reading to the next line. |
| Previous line | Up arrow | same | In a document: moves the reading to the previous line. |
| Next heading | H | same | In a document: moves to the next heading. |
| Previous heading | Shift+H | same | In a document: moves to the previous heading. |
| Next heading at level 1 | 1 | same | In a document: moves to the next heading at level 1. |
| Previous heading at level 1 | Shift+1 | same | In a document: moves to the previous heading at level 1. |
| Next heading at level 2 | 2 | same | In a document: moves to the next heading at level 2. |
| Previous heading at level 2 | Shift+2 | same | In a document: moves to the previous heading at level 2. |
| Next heading at level 3 | 3 | same | In a document: moves to the next heading at level 3. |
| Previous heading at level 3 | Shift+3 | same | In a document: moves to the previous heading at level 3. |
| Next heading at level 4 | 4 | same | In a document: moves to the next heading at level 4. |
| Previous heading at level 4 | Shift+4 | same | In a document: moves to the previous heading at level 4. |
| Next heading at level 5 | 5 | same | In a document: moves to the next heading at level 5. |
| Previous heading at level 5 | Shift+5 | same | In a document: moves to the previous heading at level 5. |
| Next heading at level 6 | 6 | same | In a document: moves to the next heading at level 6. |
| Previous heading at level 6 | Shift+6 | same | In a document: moves to the previous heading at level 6. |
| Next link | K | same | In a document: moves to the next link. |
| Previous link | Shift+K | same | In a document: moves to the previous link. |
| Next visited link | V | same | In a document: moves to the next visited link. |
| Previous visited link | Shift+V | same | In a document: moves to the previous visited link. |
| Next unvisited link | U | same | In a document: moves to the next unvisited link. |
| Previous unvisited link | Shift+U | same | In a document: moves to the previous unvisited link. |
| Next button | B | same | In a document: moves to the next button. |
| Previous button | Shift+B | same | In a document: moves to the previous button. |
| Next form field | F | same | In a document: moves to the next form field. |
| Previous form field | Shift+F | same | In a document: moves to the previous form field. |
| Next edit field | E | same | In a document: moves to the next edit field. |
| Previous edit field | Shift+E | same | In a document: moves to the previous edit field. |
| Next check box | X | same | In a document: moves to the next check box. |
| Previous check box | Shift+X | same | In a document: moves to the previous check box. |
| Next radio button | R | same | In a document: moves to the next radio button. |
| Previous radio button | Shift+R | same | In a document: moves to the previous radio button. |
| Next combo box | C | same | In a document: moves to the next combo box. |
| Previous combo box | Shift+C | same | In a document: moves to the previous combo box. |
| Next list | L | same | In a document: moves to the next list. |
| Previous list | Shift+L | same | In a document: moves to the previous list. |
| Next list item | I | same | In a document: moves to the next list item. |
| Previous list item | Shift+I | same | In a document: moves to the previous list item. |
| Next table | T | same | In a document: moves to the next table. |
| Previous table | Shift+T | same | In a document: moves to the previous table. |
| Next landmark | D | same | In a document: moves to the next landmark. |
| Previous landmark | Shift+D | same | In a document: moves to the previous landmark. |
| Next graphic | G | same | In a document: moves to the next graphic. |
| Previous graphic | Shift+G | same | In a document: moves to the previous graphic. |
| Next block quote | Q | same | In a document: moves to the next block quote. |
| Previous block quote | Shift+Q | same | In a document: moves to the previous block quote. |
| Next separator | S | same | In a document: moves to the next separator. |
| Previous separator | Shift+S | same | In a document: moves to the previous separator. |
| Next character | Right arrow | same | In a document: moves the reading to the next character. |
| Previous character | Left arrow | same | In a document: moves the reading to the previous character. |
| Next word | Control+Right arrow | same | In a document: moves the reading to the next word. |
| Previous word | Control+Left arrow | same | In a document: moves the reading to the previous word. |
| Next paragraph | Control+Down arrow | same | In a document: moves the reading to the next paragraph. |
| Previous paragraph | Control+Up arrow | same | In a document: moves the reading to the previous paragraph. |
| Next page | Page down | same | In a document: moves the reading a page of lines down. |
| Previous page | Page up | same | In a document: moves the reading a page of lines up. |
| Start of line | Home | same | In a document: moves the reading to the first character of the line. |
| End of line | End | same | In a document: moves the reading to the last character of the line. |
| Top of document | Control+Home | same | In a document: moves the reading to the first line. |
| Bottom of document | Control+End | same | In a document: moves the reading to the last line. |
| Select next character | Shift+Right arrow | same | In a document: carries the selection one character forward. |
| Select previous character | Shift+Left arrow | same | In a document: carries the selection one character back. |
| Select next word | Control+Shift+Right arrow | same | In a document: carries the selection one word forward. |
| Select previous word | Control+Shift+Left arrow | same | In a document: carries the selection one word back. |
| Select next line | Shift+Down arrow | same | In a document: carries the selection one line forward. |
| Select previous line | Shift+Up arrow | same | In a document: carries the selection one line back. |
| Select next paragraph | Control+Shift+Down arrow | same | In a document: carries the selection one paragraph forward. |
| Select previous paragraph | Control+Shift+Up arrow | same | In a document: carries the selection one paragraph back. |
| Select next page | Shift+Page down | same | In a document: carries the selection one page forward. |
| Select previous page | Shift+Page up | same | In a document: carries the selection one page back. |
| Select to start of line | Shift+Home | same | In a document: carries the selection to the start of the line. |
| Select to end of line | Shift+End | same | In a document: carries the selection to the end of the line. |
| Select to top of document | Control+Shift+Home | same | In a document: carries the selection to the start of the document. |
| Select to bottom of document | Control+Shift+End | same | In a document: carries the selection to the end of the document. |
| Select all | Control+A | same | In a document: selects all of it. |
| Copy selection | Control+C | same | In a document: copies what is selected to the clipboard. |
| Focus next after the reading | Tab | same | In a document: gives focus to the next thing that takes it after where the reading is; in browse mode in LibreOffice Writer, moves to the next link. |
| Focus previous before the reading | Shift+Tab | same | In a document: gives focus to the previous thing that takes it before where the reading is; in browse mode in LibreOffice Writer, moves to the previous link. |
| Pass the key through | Alt+Enter, Alt+Numpad enter, Applications, Control+Enter, Control+Numpad enter, Control+Shift+Enter, Control+Shift+Numpad enter, Shift+Applications, Shift+Enter, Shift+F10, Shift+Numpad enter | same | In a document: gives focus to what the reading is on and passes the key on to it (the context menu key, Control+Enter). |
| Next sentence | Alt+Down arrow | same | In a document: on a control that opens (a combo box), opens or closes it; elsewhere moves to the next sentence. |
| Previous sentence | Alt+Up arrow | same | In a document: on a control that opens (a combo box), opens or closes it; elsewhere moves to the previous sentence. |
| Start of container | Shift+Comma | same | In a document: moves to the start of the list or table the reading is in. |
| Past end of container | Comma | same | In a document: moves past the end of the list or table the reading is in. |
| Single letter navigation on or off | Auri+Shift+Space | same | In a document: switches the single letters of browse mode off, so that they reach the page, and on again. |
| Screen layout on or off | Auri+V | same | In a document: toggles on and off if the screen layout is preserved: links and controls in the line they stand in, or each at the start of a line. |
| Leave focus mode | Escape | same | In a document: goes back to browse mode from a focus mode that the focus chose. |
| Elements list | Auri+F7 | same | In a document: lists its links, headings, form fields, buttons or landmarks (in LibreOffice Writer its links, headings, annotations or errors), to move to one or activate it. |
| Refresh document | Auri+F5 | same | In a document: refreshes the document content. |
| Find | Auri+Control+F | same | In a document: asks for a text and moves to where it occurs next. |
| Find next | Auri+F3 | same | In a document: moves to where the text looked for last occurs next. |
| Find previous | Auri+Shift+F3 | same | In a document: moves to where the text looked for last occurs before. |
| Next frame | M | same | In a document: moves to the next frame. |
| Previous frame | Shift+M | same | In a document: moves to the previous frame. |
| Next embedded object | O | same | In a document: moves to the next embedded object. |
| Previous embedded object | Shift+O | same | In a document: moves to the previous embedded object. |
| Next annotation | A | same | In a document: moves to the next annotation. |
| Previous annotation | Shift+A | same | In a document: moves to the previous annotation. |
| Next error | W | same | In a document: moves to the next error. |
| Previous error | Shift+W | same | In a document: moves to the previous error. |
| Next text paragraph | P | same | In a document: moves to the next text paragraph. |
| Previous text paragraph | Shift+P | same | In a document: moves to the previous text paragraph. |
| Text after a block of links | N | same | In a document: skips forward past a block of links. |
| Text before a block of links | Shift+N | same | In a document: skips backward past a block of links. |
| Native selection mode | Auri+Shift+F10 | same | In a document: switches native selection mode on and off. |
| Set column headers | Auri+Shift+C | Auri+Control+Shift+C | Sets the current cell as start of column header. Pressing once will set this cell as the first column header for any cell lower and to the right of it within this region. Pressing twice will forget the current column header for this cell. |
| Set row headers | Auri+Shift+R | same | Sets the current cell as start of row headers. Pressing once will set this cell as the first row header for any cell lower and to the right of it within this region. Pressing twice will forget the current row header for this cell. |
| Switch between reading the table cell and the whole row | Auri+Control+F11 | same | In a spreadsheet: switches between reading only the cell that is come to and reading all of its row that is on screen. |

<a id="keys-text-review"></a>

## Text review

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Caret moves review cursor | Auri+6 | same | Toggles on and off the movement of the review cursor due to the caret moving. |
| Auri cursor: top line | Shift+Numpad 7 | Auri+Control+U | Moves the Auri Cursor to the top line of what it reviews and speaks it. |
| Auri cursor: bottom line | Shift+Numpad 9 | Auri+Control+O | Moves the Auri Cursor to the bottom line of what it reviews and speaks it. |
| Auri cursor: previous line | Numpad 7 | Auri+U | Moves the Auri Cursor to the previous line of what it reviews and speaks it. |
| Auri cursor: current line | Numpad 8 | Auri+I | Reports the line where the Auri Cursor is situated. If this key is pressed twice, the current line will be spelled. Pressing three times will spell the line using character descriptions. |
| Auri cursor: next line | Numpad 9 | Auri+O | Moves the Auri Cursor to the next line of what it reviews and speaks it. |
| Auri cursor: start of line | Shift+Numpad 1 | Auri+Home | Moves the Auri Cursor to the first character of the line where it is situated and speaks it. |
| Auri cursor: end of line | Shift+Numpad 3 | Auri+Control+M | Moves the Auri Cursor to the last character of the line where it is situated and speaks it. |
| Auri cursor: previous word | Numpad 4 | Auri+J | Moves the Auri Cursor to the previous word of what it reviews and speaks it. |
| Auri cursor: current word | Numpad 5 | Auri+K | Speaks the word where the Auri Cursor is situated. Pressing twice spells the word. Pressing three times spells the word using character descriptions. |
| Auri cursor: next word | Numpad 6 | none | Moves the Auri Cursor to the next word of what it reviews and speaks it. |
| Auri cursor: previous character | Numpad 1 | Auri+M | Moves the Auri Cursor to the previous character of the line and speaks it. |
| Auri cursor: current character | Numpad 2 | Auri+Comma | Reports the character where the Auri Cursor is situated. Pressing twice reports a description or example of that character. Pressing three times reports the numeric value of the character in decimal and hexadecimal. |
| Auri cursor: next character | Numpad 3 | Auri+Period | Moves the Auri Cursor to the next character of the line and speaks it. |
| Auri cursor: next review mode | Auri+Numpad 7 | Auri+Page up | Switches to the next review mode (object, document or screen) and puts the Auri Cursor at the object it reviews. |
| Auri cursor: previous review mode | Auri+Numpad 1 | Auri+Page down | Switches to the previous review mode (object, document or screen) and puts the Auri Cursor at the object it reviews. |
| Auri cursor: word above | Auri+Shift+Numpad 4 | Auri+Control+J | Moves the Auri Cursor to the word above the current word and speaks it. |
| Auri cursor: word below | Auri+Shift+Numpad 6 | Auri+Control+L | Moves the Auri Cursor to the word below the current word and speaks it. |
| Auri cursor: say all | Numpad plus | Auri+Semicolon | Reads from the Auri Cursor up to the end of what it reviews, moving the Auri Cursor as it goes. Any key stops it. |
| Auri cursor: copy | Auri+Shift+Numpad 8 | Auri+Shift+I | Copies what the Auri Cursor read last to the clipboard: the line, the word, the character or the object. |
| Auri cursor: append | Auri+Control+Numpad 8 | Auri+Control+I | Adds what the Auri Cursor read last to the text on the clipboard, on a line of its own. |
| Auri cursor: mark start | Auri+F9 | same | Marks the current position of the Auri Cursor as the start of text to be selected or copied |
| Auri cursor: move to start marker | Auri+Shift+F9 | same | Move the Auri Cursor to the position marked as the start of text to be selected or copied |
| Auri cursor: select then copy | Auri+F10 | same | If pressed once, the text from the previously set start marker up to and including the current position of the Auri Cursor is selected. If pressed twice, the text is copied to the clipboard |
| Auri cursor: left click | Numpad divide | Auri+7 | Presses or clicks what the Auri Cursor is on. |
| Auri cursor: right click | Numpad multiply | Auri+8 | Opens the context menu of what the Auri Cursor is on. |
| Auri cursor: find | Numpad delete | Auri+Left bracket | Asks for a text and moves the Auri Cursor to where it is shown next. |
| Auri cursor: find next | Auri+Control+Numpad delete | Auri+Right bracket | Moves the Auri Cursor to where the text looked for last is shown next. |
| Auri cursor: find previous | Auri+Control+Shift+Numpad delete | Auri+Control+Right bracket | Moves the Auri Cursor to where the text looked for last is shown before. |

<a id="keys-object-navigation"></a>

## Object navigation

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Focus moves navigator object | Auri+7 | none | Toggles on and off the movement of the navigator object due to focus changes |
| Touch cursor | Shift+Numpad plus | Auri+Shift+Semicolon, Shift+Numpad plus | Turns the Touch Cursor on at the focused object, or starts it there anew: the arrows go through the objects of the window, Enter activates. |
| Touch cursor: next object | Right arrow, Tab | same | Moves the Touch Cursor to the next object. |
| Touch cursor: previous object | Left arrow, Shift+Tab | same | Moves the Touch Cursor to the previous object. |
| Touch cursor: next of the kind | Down arrow | same | Moves the Touch Cursor to the next object of the kind chosen; in advanced navigation, to the first object inside. |
| Touch cursor: previous of the kind | Up arrow | same | Moves the Touch Cursor to the previous object of the kind chosen; in advanced navigation, to the object around. |
| Touch cursor: next kind | Page down | same | Changes the kind of object Up and Down go to, to the next; in advanced navigation, moves to the last object of the window. |
| Touch cursor: previous kind | Page up | same | Changes the kind of object Up and Down go to, to the previous; in advanced navigation, moves to the window itself. |
| Touch cursor: first object | Control+Home | same | Moves the Touch Cursor to the first object of the window. |
| Touch cursor: last object | Control+End | same | Moves the Touch Cursor to the last object of the window. |
| Touch cursor: activate | Enter, Numpad enter, Space | same | Activates the object the Touch Cursor is on. |
| Touch cursor: say object | Numpad 5 | same | Says the object the Touch Cursor is on. |
| Touch cursor: context menu | Applications, Shift+F10 | same | Opens the context menu of the object the Touch Cursor is on. |
| Touch cursor: left click | Numpad divide | same | Clicks the middle of the object the Touch Cursor is on. |
| Touch cursor: right click | Numpad multiply | same | Right-clicks the middle of the object the Touch Cursor is on. |
| Advanced navigation | Auri+A | Auri+Shift+9 | Turns the advanced navigation of the Touch Cursor on and off: every object, by siblings, children and parents. |
| PC cursor | Numpad plus | same | Returns to the PC cursor: turns the Touch Cursor off. |
| Route in: Touch Cursor to focus, or focus to Auri Cursor | Auri+Numpad plus | Auri+' | With the Touch Cursor on, brings it to the focus; otherwise brings the focus to where the Auri Cursor is. |
| Report active cursor | Auri+Delete | same | Says which cursor is active. |
| Report navigator object | Auri+Numpad 5 | Auri+Shift+O | Reports the current navigator object. Pressing twice spells this information, and pressing three times copies name and value of this object to the clipboard. |
| Navigator object: containing object | Auri+Numpad 8 | Auri+Shift+Up arrow | Moves the navigator object to the object containing it. |
| Navigator object: next | Auri+Numpad 6 | Auri+Shift+Right arrow | Moves the navigator object to the next object. |
| Navigator object: previous | Auri+Numpad 4 | Auri+Shift+Left arrow | Moves the navigator object to the previous object. |
| Navigator object: first inside | Auri+Numpad 2 | Auri+Shift+Down arrow | Moves the navigator object to the first object inside it. |
| Navigator object: next in flattened view | Auri+Numpad 3 | Auri+Shift+Right bracket | Moves to the next object in a flattened view of the object navigation hierarchy. |
| Navigator object: previous in flattened view | Auri+Numpad 9 | Auri+Shift+Left bracket | Moves to the previous object in a flattened view of the object navigation hierarchy. |
| Activate navigator object | Auri+Numpad enter | Auri+Enter | Performs the default action on the current navigator object (example: presses it if it is a button). |
| Report Auri cursor location | Auri+Shift+Numpad delete | Auri+Shift+Delete | Reports information about the location of the text or object at the Auri Cursor. Pressing twice may provide further detail. |
| Auri cursor to focus | Auri+Numpad minus | Auri+Backspace | Sets the Auri Cursor to the current focus, and to the position of the caret inside it, if possible. |
| Focus to Auri cursor | Auri+Shift+Numpad minus | Auri+Shift+Backspace | Moves the focus, and the caret where there is one, to where the Auri Cursor is. |
| Mouse to Auri cursor | Auri+Numpad divide | Auri+9 | Moves the mouse pointer to where the Auri Cursor is. |
| Auri cursor to mouse | Auri+Numpad multiply | Auri+Shift+N | Sets the Auri Cursor to the object under the mouse pointer and speaks it. |

<a id="keys-remote-access"></a>

## Remote Access

| Command | Key | What it does |
|---|---|---|
| Toggle Remote Access | Auri+Alt+R | Toggles whether Remote Access is connected |
| Switch control between local and remote computer | Auri+Alt+Tab | Switches whether the keyboard controls the local or remote computer |

<a id="keys-configuration"></a>

## Configuration

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| General settings | Auri+Control+G | same | Shows Auri's general settings |
| Speech settings | Auri+Control+V | same | Shows Auri's speech settings |
| Select synthesizer | Auri+Control+S | same | Shows Auri's synthesizer selection dialog |
| Braille settings | Auri+Control+A | same | Shows Auri's braille settings |
| Keyboard settings | Auri+Control+K | same | Shows Auri's keyboard settings |
| Mouse settings | Auri+Control+M | none | Shows Auri's mouse settings |
| Object presentation settings | Auri+Control+O | none | Shows Auri's object presentation settings |
| Browse mode settings | Auri+Control+B | same | Shows Auri's browse mode settings |
| Document formatting settings | Auri+Control+D | same | Shows Auri's document formatting settings |

<a id="keys-configuration-profiles"></a>

## Configuration profiles

| Command | Key | What it does |
|---|---|---|
| Configuration profiles | Auri+Control+P | Shows the Auri Configuration Profiles dialog |

<a id="keys-terminals"></a>

## Terminals

| Command | Key | What it does |
|---|---|---|
| Table mode in terminals | Auri+Alt+T | Switches table mode on and off: with it on, the table keys move by row and column in what a command wrote in a terminal, and a column is said with its header. |
| Quiet until the prompt in terminals | Auri+Alt+S | In a terminal: does not say what the command goes on writing. Speech comes back by itself with the prompt, or when something is asked. Pressed again, speech comes back at once. |
| Set or remove a quiet region in terminals | Auri+Alt+Q | In a terminal: what changes on the line the Auri Cursor is on is not said by itself, or on the lines from the start marker to it. On a quiet region, removes it. |
| Read the quiet regions in terminals | Auri+Alt+W | In a terminal: reads what stands in the quiet regions now. |

<a id="keys-tools"></a>

## Tools

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Report link destination | Auri+K | none | Report the destination URL of the link at the position of caret or focus. If pressed twice, shows the URL in a window for easier review. |
| System tray list | Auri+F11 | same | Shows the icons in the system tray in a window, where they can be clicked. Pressed twice, shows the open windows. |
| Show the text of the window | Auri+Control+W | same | Shows all the text of the active window in a window where it can be read, selected and copied. |

<a id="keys-notifications"></a>

## Notifications

| Command | Key | What it does |
|---|---|---|
| Present last notification message | Auri+Alt+N | Says the last notification, and how long ago it came. |
| Present previous notification message | Auri+Alt+Shift+N | Says the notification before the one said, and how long ago it came. |
| Present next notification message | Auri+Control+Shift+N | Says the notification after the one said, and how long ago it came. |
| Notification actions | Applications, Shift+F10 | On a notification in GNOME's list of notifications: opens the list of what it offers to do, such as Reply. Up and Down go through it, Enter does it. |
| Present notification messages list | Auri+Control+N | Shows the notifications said before, the newest first, in a window. |

<a id="keys-braille"></a>

## Braille

| Command | Key | What it does |
|---|---|---|
| Tether braille | Auri+Control+T | Toggle tethering of braille between the focus and the review position |
| Braille automatic scroll | Auri+Alt+K | Toggles braille automatic scroll |
| Scroll braille faster | Auri+Alt+L | Increases the rate of braille automatic scroll |
| Scroll braille slower | Auri+Alt+J | Decreases the rate of braille automatic scroll |
| Braille mode | Auri+Control+Alt+T | Toggles braille mode |

<a id="keys-mouse"></a>

## Mouse

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Mouse tracking | Auri+M | Auri+Shift+M | Toggles the reporting of information as the mouse moves |
| Left mouse button lock | Shift+Numpad divide | Auri+Control+Left bracket | Locks or unlocks the left mouse button |
| Right mouse button lock | Shift+Numpad multiply | Auri+Control+Shift+Right bracket | Locks or unlocks the right mouse button |

<a id="keys-vision"></a>

## Vision

| Command | Key | What it does |
|---|---|---|
| Screen curtain | Auri+Control+Escape | Toggles the state of the screen curtain, enable to make the screen black or disable to show the contents of the screen. Pressed once, screen curtain is enabled until you restart Auri. Pressed twice, screen curtain is enabled until you disable it |
| Recognize with OCR | Auri+R | Recognizes the content of the current navigator object with Tesseract OCR |
| Result: next line | Down arrow | Moves to the next line of the recognition result. |
| Result: previous line | Up arrow | Moves to the previous line of the recognition result. |
| Result: next word | Control+Right arrow | Moves to the next word of the recognition result. |
| Result: previous word | Control+Left arrow | Moves to the previous word of the recognition result. |
| Result: next character | Right arrow | Moves to the next character of the recognition result. |
| Result: previous character | Left arrow | Moves to the previous character of the recognition result. |
| Result: start of line | Home | Moves to the start of the line of the recognition result. |
| Result: end of line | End | Moves to the end of the line of the recognition result. |
| Result: top | Control+Home | Moves to the start of the recognition result. |
| Result: bottom | Control+End | Moves to the end of the recognition result. |
| Result: activate | Enter, Numpad enter, Space | Activates the text at the cursor if possible |
| Result: dismiss | Escape | Dismiss the recognition result |

<a id="keys-math"></a>

## Math navigation

| Command | Key | What it does |
|---|---|---|
| Interact with math | Auri+Alt+M | Begins interaction with math content |
| Math: move to previous item | Left arrow | Move to previous item in math. |
| Math: move to next item | Right arrow | Move to next item in math. |
| Math: zoom out | Up arrow | Zoom out in math. |
| Math: zoom in | Down arrow | Zoom in in math. |
| Math: move to previous table cell or digit | Control+Alt+Left arrow, Control+Left arrow | Move to previous table cell or digit in math. |
| Math: move to next table cell or digit | Control+Alt+Right arrow, Control+Right arrow | Move to next table cell or digit in math. |
| Math: move to cell or digit above | Control+Alt+Up arrow, Control+Up arrow | Move to cell or digit above in math. |
| Math: move to cell or digit below | Control+Alt+Down arrow, Control+Down arrow | Move to cell or digit below in math. |
| Math: read previous item | Shift+Left arrow | Read previous item in math. |
| Math: read next item | Shift+Right arrow | Read next item in math. |
| Math: change navigation mode to larger | Shift+Up arrow | Change math navigation mode to larger. |
| Math: change navigation mode to smaller | Shift+Down arrow | Change math navigation mode to smaller. |
| Math: describe previous item | Control+Shift+Left arrow | Describe previous item in math. |
| Math: describe next item | Control+Shift+Right arrow | Describe next item in math. |
| Math: zoom out all the way | Control+Shift+Up arrow | Zoom out all the way in math. |
| Math: zoom in all the way | Control+Shift+Down arrow | Zoom in all the way in math. |
| Math: report current position | Enter, Numpad enter | Report current position in math. |
| Math: report global position | Control+Enter | Report global position in math. |
| Math: read current item | Space | Read current item in math. |
| Math: read current table cell | Control+Space | Read current table cell in math. |
| Math: toggle speech mode between read and describe | Shift+Space | Toggle math speech mode between read and describe. |
| Math: describe current item | Control+Shift+Space | Describe current item in math. |
| Math: move to start of expression | Home | Move to start of math expression. |
| Math: move to start of line | Control+Home | Move to start of line in math. |
| Math: move to start of column | Shift+Home | Move to start of column in math. |
| Math: move to end of expression | End | Move to end of math expression. |
| Math: move to end of line | Control+End | Move to end of line in math. |
| Math: move to end of column | Shift+End | Move to end of column in math. |
| Math: move back to last position | Backspace | Move back to last position in math. |
| Math: jump to placemarker 10 | 0 | Jump to placemarker 10 in math. |
| Math: set placemarker 10 | Control+0 | Set placemarker 10 in math. |
| Math: read placemarker 10 | Shift+0 | Read placemarker 10 in math. |
| Math: describe placemarker 10 | Control+Shift+0 | Describe placemarker 10 in math. |
| Math: jump to placemarker 1 | 1 | Jump to placemarker 1 in math. |
| Math: set placemarker 1 | Control+1 | Set placemarker 1 in math. |
| Math: read placemarker 1 | Shift+1 | Read placemarker 1 in math. |
| Math: describe placemarker 1 | Control+Shift+1 | Describe placemarker 1 in math. |
| Math: jump to placemarker 2 | 2 | Jump to placemarker 2 in math. |
| Math: set placemarker 2 | Control+2 | Set placemarker 2 in math. |
| Math: read placemarker 2 | Shift+2 | Read placemarker 2 in math. |
| Math: describe placemarker 2 | Control+Shift+2 | Describe placemarker 2 in math. |
| Math: jump to placemarker 3 | 3 | Jump to placemarker 3 in math. |
| Math: set placemarker 3 | Control+3 | Set placemarker 3 in math. |
| Math: read placemarker 3 | Shift+3 | Read placemarker 3 in math. |
| Math: describe placemarker 3 | Control+Shift+3 | Describe placemarker 3 in math. |
| Math: jump to placemarker 4 | 4 | Jump to placemarker 4 in math. |
| Math: set placemarker 4 | Control+4 | Set placemarker 4 in math. |
| Math: read placemarker 4 | Shift+4 | Read placemarker 4 in math. |
| Math: describe placemarker 4 | Control+Shift+4 | Describe placemarker 4 in math. |
| Math: jump to placemarker 5 | 5 | Jump to placemarker 5 in math. |
| Math: set placemarker 5 | Control+5 | Set placemarker 5 in math. |
| Math: read placemarker 5 | Shift+5 | Read placemarker 5 in math. |
| Math: describe placemarker 5 | Control+Shift+5 | Describe placemarker 5 in math. |
| Math: jump to placemarker 6 | 6 | Jump to placemarker 6 in math. |
| Math: set placemarker 6 | Control+6 | Set placemarker 6 in math. |
| Math: read placemarker 6 | Shift+6 | Read placemarker 6 in math. |
| Math: describe placemarker 6 | Control+Shift+6 | Describe placemarker 6 in math. |
| Math: jump to placemarker 7 | 7 | Jump to placemarker 7 in math. |
| Math: set placemarker 7 | Control+7 | Set placemarker 7 in math. |
| Math: read placemarker 7 | Shift+7 | Read placemarker 7 in math. |
| Math: describe placemarker 7 | Control+Shift+7 | Describe placemarker 7 in math. |
| Math: jump to placemarker 8 | 8 | Jump to placemarker 8 in math. |
| Math: set placemarker 8 | Control+8 | Set placemarker 8 in math. |
| Math: read placemarker 8 | Shift+8 | Read placemarker 8 in math. |
| Math: describe placemarker 8 | Control+Shift+8 | Describe placemarker 8 in math. |
| Math: jump to placemarker 9 | 9 | Jump to placemarker 9 in math. |
| Math: set placemarker 9 | Control+9 | Set placemarker 9 in math. |
| Math: read placemarker 9 | Shift+9 | Read placemarker 9 in math. |
| Math: describe placemarker 9 | Control+Shift+9 | Describe placemarker 9 in math. |
| Math: copy navigation focus to clipboard | Control+C | Copy navigation focus to clipboard. |
| Math: exit interaction | Escape | Exit math interaction. |

<a id="keys-agent"></a>

## Auri Agent

| Command | Key | What it does |
|---|---|---|
| Auri Agent chat | Auri+Alt+A | Opens the chat with Auri Agent: write what it is to do in the window in front, or what you want to know of it. |
| Stop Auri Agent | Auri+Alt+Shift+A | Stops what Auri Agent is doing. |

<a id="keys-resource-monitor"></a>

## Resource Monitor

| Command | Key | What it does |
|---|---|---|
| Resource Monitor commands | Auri+Shift+E | Enter the Resource Monitor command layer. |
| Report the resource summary | Space | Presents used RAM, average CPU load, and load average. If pressed twice, copies the information to the clipboard. |
| Report the processor load | C | Presents the average CPU load, load averages, CPU temperature if available, and the load of each core. If pressed twice, copies the information to the clipboard. |
| Report memory usage | M | Presents the used and total RAM and swap space. If pressed twice, copies the information to the clipboard. |
| Report storage usage | D | Presents the used and total space of mounted local, removable, and network filesystems. If pressed twice, copies the information to the clipboard. |
| Report the wireless network | W | Announces the wireless network name (SSID), signal strength, and security type. If pressed twice, copies the information to the clipboard. |
| Report the operating system | O | Announces the Linux distribution, CPU architecture, kernel version, and desktop session. If pressed twice, copies the information to the clipboard. |
| Report the uptime | U | Announces the system's uptime. If pressed twice, copies the information to the clipboard. |
| Report GPU usage | G | Announces GPU usage and temperature. If pressed twice, copies the information to the clipboard. |
| Report GPU memory usage | Shift+G | Announces GPU memory usage. If pressed twice, copies the information to the clipboard. |
| Leave the Resource Monitor commands | Escape | Leaves the Resource Monitor command layer. |

<a id="keys-miscellaneous"></a>

## Miscellaneous

| Command | Key | Laptop layout | What it does |
|---|---|---|---|
| Input help | Auri+1 | same | Turns input help on or off. When on, any input such as pressing a key on the keyboard will tell you what command is associated with that input, if any. |
| Sleep mode | Auri+Shift+S | Auri+Shift+Z | Toggles sleep mode on and off for the active application. |
| Pass next key through | Auri+F2 | same | The next key that is pressed is not handled by Auri at all: it goes straight to the application. |
| Open the Auri menu | Auri+N | same | Opens Auri's main menu. |
| Quit Auri | Auri+Q | same | Stops the screen reader. |
| Restart Auri | Auri+Control+Q | same | Restarts the screen reader. |

<a id="keys-none"></a>

## Commands Without a Key

You can give these commands a key in the Input Gestures window.

| Command | What it does |
|---|---|
| Stop speech | Stops speaking immediately. |
| Report CLDR characters | Toggles on and off the reporting of CLDR characters, such as emojis |
| Delayed character descriptions | Toggles on and off delayed descriptions for characters on cursor movement |
| Next slider | In a document: moves to the next slider. |
| Previous slider | In a document: moves to the previous slider. |
| Next article | In a document: moves to the next article. |
| Previous article | In a document: moves to the previous article. |
| Next grouping | In a document: moves to the next grouping. |
| Previous grouping | In a document: moves to the previous grouping. |
| Next tab | In a document: moves to the next tab. |
| Previous tab | In a document: moves to the previous tab. |
| Next figure | In a document: moves to the next figure. |
| Previous figure | In a document: moves to the previous figure. |
| Next menu item | In a document: moves to the next menu item. |
| Previous menu item | In a document: moves to the previous menu item. |
| Next toggle button | In a document: moves to the next toggle button. |
| Previous toggle button | In a document: moves to the previous toggle button. |
| Next progress bar | In a document: moves to the next progress bar. |
| Previous progress bar | In a document: moves to the previous progress bar. |
| Next math formula | In a document: moves to the next math formula. |
| Previous math formula | In a document: moves to the previous math formula. |
| Next clickable element | In a document: moves to the next clickable element. |
| Previous clickable element | In a document: moves to the previous clickable element. |
| Next vertically aligned paragraph | In a document: moves to the next paragraph that starts where this one starts on the screen. |
| Previous vertically aligned paragraph | In a document: moves to the previous paragraph that starts where this one starts on the screen. |
| Next same style text | In a document: moves to the next text written in the same style. |
| Previous same style text | In a document: moves to the previous text written in the same style. |
| Next different style text | In a document: moves to the next text written in another style. |
| Previous different style text | In a document: moves to the previous text written in another style. |
| Next reference | In a document: moves to the next reference. |
| Previous reference | In a document: moves to the previous reference. |
| Show long description | In a document: shows the long description at this position if one is found. |
| Include layout tables | Switches on and off whether tables that only lay a page out are tables in browse mode. |
| Touch cursor to focus | Brings the Touch Cursor to the focused object. |
| Simple review mode | Toggles simple review mode on and off |
| Connect to another computer | Connects to a remote computer |
| Disconnect Remote Access | Disconnects from the current Remote Access session |
| Mute remote | Mutes or unmutes the speech coming from the remote computer |
| Send clipboard | Sends the contents of the clipboard to the remote computer |
| Copy link | Copies a link to the current Remote Access session to the clipboard |
| Send control+alt+delete | Sends control+alt+delete to the controlled computer. |
| Open the settings | Opens the window in which Auri's settings are changed. |
| Open the shortcuts | Opens the window in which the keyboard shortcuts of Auri's commands are changed. |
| Default dictionary | Shows the Auri default dictionary dialog |
| Voice dictionary | Shows the Auri voice-specific dictionary dialog |
| Temporary dictionary | Shows the Auri temporary dictionary dialog |
| Application dictionary | Shows the dictionary dialog of the application that has the focus; that dictionary is applied only while the application has the focus |
| Punctuation/symbol pronunciation | Shows the Auri symbol pronunciation dialog |
| Temporarily disable all triggers | Toggles disabling of all configuration profile triggers. Disabling remains in effect until Auri is restarted |
| Report the configuration profile | Reports the name of the current Auri configuration profile |
| Line indentation reporting | Cycles through line indentation settings |
| Ignore blank lines for line indentation reporting | Toggles on and off the ignoring of blank lines for line indentation reporting |
| Add-ons | Shows the Add-ons window to install and manage add-on packages for Auri |
| Speech viewer | Toggles the Auri Speech viewer, a floating window that allows you to view all the text that Auri is currently speaking |
| Braille to focus | Moves the braille display to the current focus |
| Braille focus context | Toggle the way context information is presented in braille |
| Show braille cursor | Toggle the braille cursor on and off |
| Braille cursor shape | Cycle through the braille cursor shapes |
| Show braille messages | Cycle through the braille show messages modes |
| Show selection in braille | Toggles whether what is selected is shown in braille |
| Braille routing moves the caret | Cycle through the braille move system caret when routing review cursor states |
| Speak character when routing | Toggles on and off speaking the character when a routing key moves the cursor |
| Speak when navigating with braille | Toggles on and off speaking when navigating by lines or paragraph with braille |
| Unicode normalization in braille | Toggles Unicode normalization in braille |
| Scroll braille back | Scrolls the braille display back |
| Scroll braille forward | Scrolls the braille display forward |
| Braille previous line | Moves the braille display to the previous line |
| Braille next line | Moves the braille display to the next line |
| Route to braille cell | Routes the cursor to or activates the object under this braille cell |
| Report formatting at braille cell | Reports formatting info for the text under this braille cell |
| Select from braille cell | Marks the text under this braille cell as the start of a selection |
| Select to braille cell | Selects the text from the marked start to this braille cell |
| Erase last braille cell | Erases the last entered braille cell or character |
| Braille enter | Translates any braille input and presses the enter key |
| Translate braille | Translates any braille input |
| Braille shift | Virtually toggles the shift key to emulate a keyboard shortcut with braille input |
| Braille control | Virtually toggles the control key to emulate a keyboard shortcut with braille input |
| Braille alt | Virtually toggles the alt key to emulate a keyboard shortcut with braille input |
| Braille super | Virtually toggles the super key to emulate a keyboard shortcut with braille input |
| Braille Auri key | Virtually toggles the Auri key to emulate a keyboard shortcut with braille input |
| Braille control and shift | Virtually toggles the control and shift keys to emulate a keyboard shortcut with braille input |
| Braille alt and shift | Virtually toggles the alt and shift keys to emulate a keyboard shortcut with braille input |
| Braille super and shift | Virtually toggles the super and shift keys to emulate a keyboard shortcut with braille input |
| Braille Auri key and shift | Virtually toggles the Auri and shift keys to emulate a keyboard shortcut with braille input |
| Braille control and alt | Virtually toggles the control and alt keys to emulate a keyboard shortcut with braille input |
| Braille control, alt and shift | Virtually toggles the control, alt, and shift keys to emulate a keyboard shortcut with braille input |
| Mouse text unit resolution | Toggles how much text will be spoken when the mouse moves |
| Scroll up | Scroll up at the mouse position |
| Scroll down | Scroll down at the mouse position |
| Scroll left | Scroll left at the mouse position |
| Scroll right | Scroll right at the mouse position |
| Report screen curtain state | Reports the state of the screen curtain. |
| Next OCR language | Cycles through the available languages for Tesseract OCR |
| OCR automatic refresh | Toggle periodical refresh of an OCR result |
| New conversation with Auri Agent | Forgets the conversation with Auri Agent and starts a new one. |
| Auri Agent's last answer | Says the last answer of Auri Agent again. |
| Restart Auri in debug mode | Restarts the screen reader, and has it write what it does into a file, for finding out why something went wrong. |
