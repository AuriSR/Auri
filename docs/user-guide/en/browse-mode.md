<a id="BrowseMode"></a>

# Browse Mode

Web pages and other complex documents are read in browse mode.
In browse mode Auri lays the page out as lines of text, and you move through them with the arrow keys as if the page were a plain text document.
As you move, Auri tells you what each part is: a link, a heading, a list, a button, a field, and so on.

Browse mode is used for:

* web pages in Firefox and in Chromium (see [Web Browsers and Documents](browsers.md#Browsers))
* messages in Thunderbird
* the parts of programs built like web pages that are documents, such as a help page in Visual Studio Code
* web pages in Windows programs that run under Wine

Moving in browse mode never moves the focus.
Auri keeps its own reading position in the page.
The focus goes to where you are only when you activate something, press Tab, or switch to focus mode.

<a id="BrowseAndFocusMode"></a>

## Browse Mode and Focus Mode

Sometimes you need to work with a control of the page directly: type into a field, choose in a list, move a slider.
For this there is focus mode.
In focus mode almost every key goes to the page, and Auri only reports what happens.

Auri switches between the two modes for you, following the focus:

* When the focus moves to a field you can type into, a combo box, a slider, a spin button, a menu, a tree, a tab, a toolbar, an item of a list box, a radio button or a cell of a grid, Auri switches to focus mode.
* When the focus moves to a link, a button, a check box or anything else, Auri switches back to browse mode.
* Pressing Enter or Space on a field in browse mode puts the focus in the field and switches to focus mode.
* Pressing Escape in a focus mode that Auri chose for you goes back to browse mode. The key does not reach the page.

You can also switch by hand with Auri+Space.
Focus mode chosen this way stays, even when the focus moves, until you press Auri+Space again.
In that focus mode Escape goes to the page.
When you switch to focus mode by hand, the focus goes to where your reading position is.

Auri remembers the mode for each program.
Each time you come into a document, and each time the mode changes, Auri tells you the mode.
By default it plays a sound instead of speaking: a soft low tone for browse mode, and two quick clicks for focus mode.
With [Audio indication of focus and browse modes](settings.md#browse.mode_sounds) turned off, Auri says "Browse mode" and "Focus mode" instead.

In browse mode, a key that types a character and is not a command does not reach the page.
Auri plays a short beep instead, so that you do not type into the page by mistake.
You can change this with [Trap all non-command gestures from reaching the document](settings.md#browse.trap_keys).

Some pages say that a part of them is an application, for example a chat or an editor built into the page.
There every key goes to the page, as in focus mode, and Escape is not taken by Auri.
If that part holds a document of its own, such as a message, browse mode is used there again.
Auri+Space still switches by hand in both cases.

| Name | Key | Description |
|---|---|---|
| Switch between browse mode and focus mode | Auri+Space | Switches the mode. Focus mode chosen this way stays until you press the key again. |
| Leave focus mode | Escape | Goes back to browse mode from a focus mode that Auri chose for you. |
| Refresh document | Auri+F5 | Reads the page again and says "Refreshed" with the line you are on. Useful when part of a page seems to be missing. |
| Browse mode settings | Auri+Control+B | Opens the [Browse Mode settings](settings.md#settings-browse). |

Other settings for the modes, in the Browse Mode category:

* [Enable browse mode on page load](settings.md#browse.on_page_load): when off, a page starts in focus mode, and stays there until you choose browse mode with Auri+Space.
* [Automatic focus mode for focus changes](settings.md#browse.focus_mode_on_focus_change): when off, the focus moving to a field does not change the mode. Enter on the field still gives focus mode.
* [Automatic focus mode for caret movement](settings.md#browse.focus_mode_on_caret_move): when on, moving onto a field with the arrow keys puts the focus in it and switches to focus mode. It is off by default.

<a id="ReadingAPage"></a>

## Reading a Page

When a page has finished loading, Auri says its title and reads it from the top.
If the page put the focus somewhere, the reading starts there instead.
If you have read a page at the same address before, Auri starts where you left it.
Any key stops the reading.
You can turn this off with [Automatic Say All on page load](settings.md#presentation.read_pages_on_load).

When a page is still loading a second after you came to it, Auri says "Loading document...".
When a page you were reading loads again, Auri says "Refreshed" and the line you are on.

Use these keys to read the page:

| Name | Key | Description |
|---|---|---|
| Next line, previous line | Down Arrow, Up Arrow | Moves to the next or previous line and reads it. |
| Next character, previous character | Right Arrow, Left Arrow | Moves by character and says it by its name, such as "dot"; a capital letter is told [as you chose](speech.md#CapitalLetters). |
| Next word, previous word | Control+Right Arrow, Control+Left Arrow | Moves by word. A punctuation mark is a word of its own. |
| Next sentence, previous sentence | Alt+Down Arrow, Alt+Up Arrow | Moves by sentence. On a combo box or another control that opens, these keys open and close it instead. |
| Next paragraph, previous paragraph | Control+Down Arrow, Control+Up Arrow | Moves by paragraph. |
| Start of line, end of line | Home, End | Moves to the first or last character of the line. |
| Top of document, bottom of document | Control+Home, Control+End | Moves to the first or last line of the page. |
| Next page, previous page | Page Down, Page Up | Moves 25 lines down or up. |
| Read current line | Auri+Up Arrow (laptop: Auri+L) | Reads the line you are on. Pressed twice, spells it. |
| Say all | Auri+Down Arrow (laptop: Auri+A) | Reads from your position to the end of the page. See [Say All in Browse Mode](#BrowseSayAll). |

A line is at most 100 characters long, and a longer line is broken at the end of a word.
Page Up and Page Down move 25 lines.
You can change both with [Maximum number of characters on one line](settings.md#browse.max_line_length) and [Number of lines per page](settings.md#browse.lines_per_page).

As you move by line, word or character, Auri says what a link, heading or control is before its text: "link, Home", "heading level 2, Modes", "check box, not checked, Agree".
When you jump to an element with a single letter key, from the elements list, or with Comma, the text comes first: "Home, link".
A heading that is a link says both: "News, link, heading level 2".

Auri also tells you when you go into and out of containers such as lists, tables, landmarks, block quotes, forms, articles, figures and frames.
Going in, it says the container first: "list with 3 items, Red".
Going out, it says "out of list".
To hear less, turn off [Announce containers that are entered](settings.md#presentation.context).

When you follow a link to another place on the same page, the reading position goes there and Auri reads the line.
The same happens when a page moves its own caret, or when you click in the text of the page.

When you leave the page and come back, for example after another window or after the address bar, your reading position and the mode are where you left them.
Auri also remembers where you were in up to 256 pages, by their address, and starts there when you open the same page again.

When something you were on disappears because the page rebuilt itself, Auri moves you to the nearest part of the page that is still there.

<a id="ScreenLayout"></a>

## Screen Layout

By default Auri keeps links and controls in the line where they stand on the screen.
A row of links in a navigation bar is read as one line: "navigation landmark, link, Home, link, Docs".
A field with its label and its button is one line too.

With screen layout off, each link and control starts a new line.
The words after it, up to the next link or control, stay on its line: "link, General Game Discussion, by Dark".
Some people find this easier when moving line by line.
Press Auri+V to switch it at once; Auri says "Use screen layout on" or "Use screen layout off" and keeps your choice.
The same setting is [Use screen layout (when supported)](settings.md#browse.screen_layout).

<a id="SingleLetterNavigation"></a>

## Single Letter Navigation

In browse mode you can jump to the next element of a kind by pressing a single letter.
Add Shift to jump to the previous one.
Auri does not wrap around: at the end it says, for example, "No next heading" or "No previous link".
While the page is still loading, it says "Loading" instead.

| Name | Key | Description |
|---|---|---|
| Heading | H, Shift+H | Next or previous heading. |
| Heading at level 1 to 6 | 1 to 6, Shift+1 to Shift+6 | Next or previous heading at that level. |
| Link | K, Shift+K | Next or previous link. |
| Visited link | V, Shift+V | Next or previous link you have already visited. |
| Unvisited link | U, Shift+U | Next or previous link you have not visited. |
| Button | B, Shift+B | Next or previous button. |
| Form field | F, Shift+F | Next or previous form field: a field, button, check box, radio button, combo box, slider, list box and so on. |
| Edit field | E, Shift+E | Next or previous field you can type into, including search fields that offer suggestions. |
| Check box | X, Shift+X | Next or previous check box. |
| Radio button | R, Shift+R | Next or previous radio button. |
| Combo box | C, Shift+C | Next or previous combo box. |
| List | L, Shift+L | Next or previous list. |
| List item | I, Shift+I | Next or previous list item. |
| Table | T, Shift+T | Next or previous table. See [Tables](tables.md#Tables). |
| Landmark | D, Shift+D | Next or previous landmark. See [Landmarks](#Landmarks). |
| Graphic | G, Shift+G | Next or previous graphic. |
| Block quote | Q, Shift+Q | Next or previous block quote. |
| Separator | S, Shift+S | Next or previous separator. |
| Frame | M, Shift+M | Next or previous frame. |
| Embedded object | O, Shift+O | Next or previous embedded object: audio, video, an application or a dialog in the page. |
| Annotation | A, Shift+A | Next or previous inserted or deleted text. |
| Error | W, Shift+W | Next or previous entry the page marks as invalid. |
| Text after a block of links | N, Shift+N | Skips a block of links to the text after it (with Shift, before it). |
| Text paragraph | P, Shift+P | Next or previous paragraph of real text: one that has a full sentence in it. |
| Past end of container | Comma | Moves past the end of the list or table you are in, or of the landmark when you are in neither. |
| Start of container | Shift+Comma | Moves to the start of the list or table you are in, or of the landmark. |

When you are not in a list, table or landmark, Comma and Shift+Comma say "Not in a container".

P is useful to skip menus and other clutter and find where an article starts.
Auri tries hard to tell real paragraphs from other text, but it can make mistakes.
P is not the same as Control+Down Arrow, which goes to every paragraph.

Some web applications use single letters as their own shortcut keys.
To let the letters reach the page while you keep reading with the arrow keys, press Auri+Shift+Space.
Auri says "Single letter navigation off".
Press it again to turn the letters back on.
To send just one key to the page, press Auri+F2 and then the key.

| Name | Key | Description |
|---|---|---|
| Single letter navigation on or off | Auri+Shift+Space | Switches the single letters of browse mode off, so that they reach the page, and on again. |
| Pass next key through | Auri+F2 | The next key you press goes to the program, whatever Auri would do with it. |

<a id="OtherNavigationCommands"></a>

### Other Navigation Commands

Auri has more commands for moving by element that have no key by default.
You can give them keys in the Input Gestures window (see [Input Gestures](getting-started.md#InputGestures)); they are in its Browse mode category.
There is a command for the next and one for the previous element of each kind:

* Slider
* Article
* Grouping
* Tab
* Figure
* Menu item
* Toggle button
* Progress bar
* Math formula
* Clickable element
* Vertically aligned paragraph: a paragraph that starts at the same place on the screen as the one you are on
* Same style text and different style text: text in the same font and colors as where you are, or in different ones
* Reference: browsers do not tell what a reference is, so this command says "Not supported in this document"

Two more commands have no key:

* Long description: shows the long description of what you are on, when the page offers one. Otherwise Auri says "No long description".
* Include layout tables: see [Layout Tables](tables.md#LayoutTables).

<a id="ElementsList"></a>

## The Elements List

The elements list shows the links, headings, form fields, buttons or landmarks of the page, so that you can move to one or activate it.
Press Auri+F7 to open it.

The window has these parts:

* "Type:", a group of radio buttons: Links, Headings, Form fields, Buttons and Landmarks. Choosing another type shows those elements at once.
* The list of elements, in the order of the page. It starts on the element you are on, or the one before it. A heading says its level ("Modes, level 2"). Typing a letter in the list jumps to the next element whose name starts with what you typed.
* "Filter by:", a field. Type part of a name and the list keeps only the elements that contain it. Upper and lower case do not matter.
* The buttons Activate, Move to and Cancel.

Press Enter, or Activate, on a link or a button to activate it, as Enter does in browse mode.
For the other types Enter is Move to: the window closes and your reading position goes to the element.
Escape or Cancel closes the window and leaves you where you were.
Next time, the list opens on the type you last used to move to or activate an element.

The list shows at most 500 elements.
When the page holds more, a line under the list says "There are more that are not listed."

If Auri's windows cannot be shown, for example when there is no display for them, Auri speaks the list instead.
Then Up Arrow and Down Arrow move through it, Left Arrow and Right Arrow change the type, typing narrows the list, Enter activates or moves, Shift+Enter only moves, and Escape closes it.

| Name | Key | Description |
|---|---|---|
| Elements list | Auri+F7 | Lists the links, headings, form fields, buttons or landmarks of the page. |

<a id="Find"></a>

## Searching for Text

Press Auri+Control+F to look for text in the page.
The Find window opens with the text you looked for last, already selected, so that you can type over it.

* "Type the text you wish to find" is the field for the text. Up Arrow and Down Arrow go through the texts you looked for before, newest first.
* "Case sensitive" is a check box. When it is checked, upper and lower case letters count.
* OK looks for the text, and Cancel closes the window.

Auri looks from your reading position onwards.
When it finds the text, your reading position goes to the start of it, and Auri reads the line from there.
Nothing is selected.
When the text is not there, a message says `text "…" not found`; press Enter to close it.

Without "Case sensitive", the Turkish letters i, ı, İ and I count as one letter.

Auri remembers up to 20 texts until it exits.
To keep none, turn off [Keep search history](settings.md#browse.find_history).

On a very long page a search may stop before the end.
Auri then says "The search stopped before the end; repeat it to go on".

| Name | Key | Description |
|---|---|---|
| Find | Auri+Control+F | Opens the Find window. |
| Find next | Auri+F3 | Looks for the same text again, after your position. |
| Find previous | Auri+Shift+F3 | Looks for the same text again, before your position. |

If you have not looked for anything yet, Auri+F3 and Auri+Shift+F3 open the Find window.

<a id="BrowseActivating"></a>

## Activating and Working with Controls

In browse mode, Enter and Space activate what you are on:

* a link is followed
* a button is pressed
* a check box is checked or unchecked, and Auri tells you its new state
* a field gets the focus, and Auri switches to focus mode

When what you are on is part of a link or a control, that link or control is activated.
After you jump to a heading, a list item or a table cell, the link or control it starts with is activated.
If it starts with words, the first link in it is followed: you need not move to the link first. Where a click on the whole of it does something, as on a message in a list of messages, Enter does that.
When nothing there offers an action, Auri clicks the middle of it with the mouse pointer.
The pointer stays where it clicked.
When nothing can be pressed or clicked, Auri says "Nothing to activate here".
In a Wayland session this works as [the mouse there](mouse.md#MouseWayland) does.

Some keys are passed to the page on what you are on.
The focus goes there first, and then the key reaches it:

* Shift+F10 and the Applications key open the context menu. Escape closes it and brings you back to browse mode.
* Control+Enter, Shift+Enter, Control+Shift+Enter and Alt+Enter do what the browser does with them, such as opening a link in a new tab or window.

Alt+Down Arrow on a closed combo box opens it, and Auri switches to focus mode.
When you choose an item, the combo box closes and you are back in browse mode.

Tab and Shift+Tab move the focus as usual.
When your reading position is somewhere else than the focus, Tab goes to the next thing that takes the focus after your reading position, and Shift+Tab to the one before it.

When the focus is in a dialog of the page, browse mode reads only that dialog, until you leave it.

<a id="BrowseSelection"></a>

## Selecting and Copying Text

Hold Shift with any of the reading keys to select text.
Auri says what was selected or unselected.
Moving without Shift removes the selection, and Auri says "selection removed".

| Name | Key | Description |
|---|---|---|
| Select | Shift with the reading keys | Selects by character, word, line, paragraph, page, or to the start or end of the line or page. |
| Select all | Control+A | Selects the whole page. |
| Copy selection | Control+C | Copies what is selected. Auri says "Copied to clipboard", or "No selection". |
| Read selection | Auri+Shift+Up Arrow (laptop: Auri+Shift+S) | Reads what is selected. |
| Native selection mode | Auri+Shift+F10 | Switches native selection mode on and off. |

By default the selection is Auri's own: it is not shown on the screen, and Control+C copies plain text.
In native selection mode, what you select in browse mode is selected in the page too.
It is shown on the screen, and Control+C lets the browser copy it itself.
Auri says "Native app selection mode enabled" or "Native app selection mode disabled", and keeps the choice in [Native selection mode](settings.md#browse.native_selection).
Where the browser cannot do it, Auri says "Native selection mode unsupported in this browse mode document".

<a id="PageReporting"></a>

## What Auri Reports in Pages

As you read, Auri tells you about the parts of the page:

* **Links**: "link", and "visited" for a link you have visited. A link that has no text is named by where it leads. Press Auri+K (desktop layout) to hear the address a link leads to; press it twice to see it in a window, where you can copy it.
* **Headings**: with their level, "heading level 2".
* **Lists**: with the number of items, "list with 3 items", and "out of list" when you leave.
* **The current item of a set**: "current page", "current step", "current location", "current date", "current time" or "current", for example in a menu that marks the page you are on.
* **Clickable text**: "clickable", for parts of the page that do something when clicked but are not links or buttons. You can turn this off with [Clickable](settings.md#formatting.clickable).
* **Errors**: a field the page marks as wrong says "invalid entry", and then the page's message about it: "Code, edit, invalid entry, Code must be digits."
* **Details**: a part with extra details says "has details", "has comment" or "has foot note". Press Auri+D to read the details. Where there are none, Auri says "No additional details".
* **Inserted, deleted and highlighted text**: "inserted", "deleted", "highlighted", and "out of highlighted" where a highlight ends. You can turn these off with [Editor revisions](settings.md#formatting.revisions) and [Highlighted (marked) text](settings.md#formatting.highlight).
* **Sliders**: the value in the words the page gives, such as "1 Minutes 5 Seconds of 3 Minutes 20 Seconds".
* **Combo boxes**: "collapsed" or "expanded", and the new value when it changes.
* **Buttons that show and hide part of the page**: "collapsed" or "expanded".
* **Meters**: a meter is called a "level bar", with its value.
* **Progress bars**: "progress bar" with its value. While a page loads, its progress bar is announced as it moves.

When a page gives a part a name of its own for what it is, such as "slide", Auri says that name instead of the usual role.

Text typed into a field is read in browse mode too, except in password fields.

Some of what is reported can be changed in the [Documents settings](settings.md#settings-formatting) and the [Objects and Auri Cursor settings](settings.md#settings-presentation).

| Name | Key | Description |
|---|---|---|
| Report link destination | Auri+K (desktop layout) | Says the address of the link you are on. Pressed twice, shows it in a window. |
| Report details | Auri+D | Reads the details of what you are on, or of the focus. |

<a id="Landmarks"></a>

## Landmarks

Landmarks are the main parts of a page: the banner, the navigation, the main content, a search area, the content information at the bottom, and so on.
A part with a name of its own is a region.

Press D and Shift+D to jump between landmarks, or open the elements list with Auri+F7 and choose Landmarks.
Auri says the landmark's name, if it has one, then its kind, then the first line in it: "Site, navigation landmark, Home, link", "main landmark, Notes, heading level 2", "Feedback, region".

When the focus moves into a landmark, Auri says the landmark too.
When you move out of a landmark line by line, Auri does not say it; this keeps reading quiet.

<a id="FramesAndEmbeddedObjects"></a>

## Frames and Embedded Objects

A page and the frames inside it are read as one document.
You do not need to enter a frame: the arrow keys go through it, and Auri says "frame" where one starts.
Press M and Shift+M to jump between frames.

Embedded objects are audio and video players, applications and dialogs inside a page.
Press O and Shift+O to jump between them.
Inside an application, every key goes to the page, as described in [Browse Mode and Focus Mode](#BrowseAndFocusMode).

<a id="LiveRegions"></a>

## Live Regions

Some parts of a page change by themselves: a chat message arrives, a status line says "Saved", a counter goes up.
When the page marks such a part as live, Auri says what changes there, without moving your reading position.
Urgent changes are said before anything else that waits.
An alert on the page is said once.

Live regions are read for the page you are in, also while you are in the browser's own controls such as its address bar.
They are not read for a page in a tab behind another or in another window.

Press Auri+5 to turn the reading of dynamic content on or off.
Auri says "report dynamic content changes on" or "off".
This setting is [Report dynamic content changes](settings.md#presentation.dynamic_content), and it also covers new text in terminals.

| Name | Key | Description |
|---|---|---|
| Report dynamic content changes | Auri+5 | Turns the reading of live regions and of new text in terminals on and off. |

<a id="PageLanguages"></a>

## Pages in Other Languages

When a page, or a part of it, says it is written in another language, Auri reads that text with a voice of that language.
What Auri says itself, such as "link" or "heading", stays in your own voice.

This needs:

* [Automatic language switching (when supported)](settings.md#speech.auto_language), which is on by default
* a voice or a language chosen in the [Speech settings](settings.md#settings-speech)
* a voice for the page's language in your synthesizer

[Automatic dialect switching (when supported)](settings.md#speech.auto_dialect) also switches between dialects of one language, such as British and American English. It is off by default.

Good to know:

* A few words marked as another language inside a paragraph are read in that language too, without a break in the sentence.
* Fields, the focus and the Auri Cursor are not switched.
* When your synthesizer has no voice for a language, Auri says nothing about it and reads with your voice.
* Chromium gives a page that names no language the language of its own menus, often English. If such pages are read in the wrong voice, turn automatic language switching off.

<a id="Math"></a>

## Mathematics

Formulas that a page writes as mathematics (MathML) are read in words where they stand: "The formula, a over b, stands in this line."
On a braille display they are shown in a braille code of mathematics.
Moving by character or by word, a whole formula is one step.
The words are made by MathCAT, as in NVDA. They are spoken in the language of the text around the formula; where MathCAT has no words in that language, as in Turkish, they are English.

To look at the parts of a formula, move to it and press Enter, Space or Auri+Alt+M. Auri says "math" and the first part.
On a braille display, press the routing key above it. While you are in the formula, these keys work:

| Name | Key | Description |
|---|---|---|
| Next, previous | Right Arrow, Left Arrow | Moves to the next or the previous part |
| Zoom in, zoom out | Down Arrow, Up Arrow | Goes into the part you are on (a fraction, a root), or out of it |
| Zoom all the way | Control+Shift+Down Arrow, Control+Shift+Up Arrow | Goes in as far as it goes, or out to the whole formula |
| Table cells and digits | Control+arrows, Control+Alt+arrows | Moves by cell in a matrix or a table, or by digit in numbers written in columns |
| Start, end | Home, End | Moves to the start or the end of the formula; with Control, of the line; with Shift, of the column |
| Read | Space | Reads the part you are on; with Shift+Right or Left Arrow, the next or the previous part, without moving |
| Describe | Control+Shift+Space | Describes the part you are on in a few words; with Control+Shift+Right or Left Arrow, the next or the previous part |
| Where am I | Enter | Says where in the formula you are; with Control, from the whole formula on |
| Navigation mode | Shift+Down Arrow, Shift+Up Arrow | Changes whether the arrows go by smaller or larger parts |
| Read or describe | Shift+Space | Changes whether the arrows read a part or describe it |
| Back | Backspace | Goes back to where you were before the last move |
| Placemarkers | 0 to 9 | Goes to a placemarker. Control and the digit sets it, Shift and the digit reads what is there, Control+Shift and the digit describes it |
| Copy | Control+C | Copies the part you are on, as MathML, LaTeX, ASCIIMath or in words |
| Leave | Escape | Leaves the formula; reading goes on in the page |

How formulas are said, shown and copied is chosen in the Math group of the Documents category of the settings.
A picture of a formula is no mathematics to Auri: it is read by the text the page gives for it.

<a id="BrowseSayAll"></a>

## Say All in Browse Mode

Press Auri+Down Arrow (laptop: Auri+A) to read from your position to the end of the page.
Your reading position moves along with the speech, so when you press any key to stop, you are on the line that was being read.
Sentences that run on over several lines are read without a break.
For more, see [Say All](text.md#SayAll).

<a id="BrowseDocumentReview"></a>

## Document Review

In browse mode the Auri Cursor can review the page without moving your reading position.
This is the Auri Cursor's document review mode.
It reads the same lines, words and characters as browse mode, in the same way.
The Auri Cursor switches to document review by itself when you move in browse mode.
You can also switch review modes with Auri+Numpad 7 and Auri+Numpad 1 (laptop: Auri+Page Up and Auri+Page Down).
See [The Auri Cursor](auri-cursor.md#AuriCursor).
