<a id="TouchCursor"></a>

# The Touch Cursor

The Touch Cursor is a second way to move through the objects of a window without moving the focus. You turn it on, use the arrow keys to go from object to object, and turn it off again. While it is on, it takes the arrow keys and a few others; every other key goes to the program as usual.

The Touch Cursor goes through the window the focus is in and never leaves it. It passes over what is not shown, and over windows, panels, sections, groups, forms and paragraphs that have no name and no value.

Each object is said with its name, role, value, states and position. When the focus moves while the Touch Cursor is on, the next key goes on from the focus.

<a id="TouchCursorOnOff"></a>

## Turning the Touch Cursor On and Off

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Touch cursor | Shift+Numpad Plus | Auri+Shift+Semicolon | Turns the Touch Cursor on at the focused object, such as "touch cursor, Name:, edit". Pressed again, starts it there anew. |
| PC cursor | Numpad Plus | Auri+Semicolon | Turns the Touch Cursor off and returns to the PC cursor. Auri says "PC cursor". |
| Route in | Auri+Numpad Plus | Auri+Apostrophe | Brings the Touch Cursor to the focused object. |
| Report active cursor | Auri+Delete | Auri+Delete | Says which cursor is active: "PC cursor active", "virtual cursor active" in browse mode, "forms mode, PC cursor active" in focus mode, or "touch cursor active". |

In the desktop layout, Shift+Numpad Plus turns the Touch Cursor on only while Num Lock is off.

<a id="TouchCursorKeys"></a>

## Moving with the Touch Cursor

While the Touch Cursor is on:

| Name | Key | Description |
|---|---|---|
| Touch cursor: next object | Right Arrow or Tab | Moves to the next object. At the end, "no next". |
| Touch cursor: previous object | Left Arrow or Shift+Tab | Moves to the previous object. At the start, "no previous". |
| Touch cursor: next of the kind | Down Arrow | Moves to the next object of the kind chosen. |
| Touch cursor: previous of the kind | Up Arrow | Moves to the previous object of the kind chosen. |
| Touch cursor: next kind | Page Down | Chooses the next kind of object for Up Arrow and Down Arrow. |
| Touch cursor: previous kind | Page Up | Chooses the previous kind of object for Up Arrow and Down Arrow. |
| Touch cursor: first object | Control+Home | Moves to the first object of the window. |
| Touch cursor: last object | Control+End | Moves to the last object of the window. |
| Touch cursor: activate | Enter, Space or Numpad Enter | Does what the object does when pressed, or puts the focus on it. Otherwise Auri says "cannot activate". |
| Touch cursor: say object | Numpad 5, or the key of Read current line | Says the object the Touch Cursor is on. |
| Touch cursor: context menu | Applications or Shift+F10 | Opens the context menu of the object. |
| Touch cursor: left click | Numpad Divide | Clicks the middle of the object. |
| Touch cursor: right click | Numpad Multiply | Right-clicks the middle of the object. |

The kinds of object, in order, are regions, headings, list items, buttons, links, groups, landmarks and form fields. Page Down and Page Up go round them, and when the Touch Cursor is turned on, the kind is headings. Auri says the kind as you choose it.

<a id="AdvancedNavigation"></a>

## Advanced Navigation

Advanced navigation lets the Touch Cursor go through every object, by the tree of objects: nothing is passed over.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Advanced navigation | Auri+A | Auri+Shift+9 | Turns advanced navigation on or off: "advanced navigation on". |

With advanced navigation on, Right Arrow and Left Arrow go to the next and the previous object at the same level, Down Arrow goes to the first object inside, Up Arrow goes to the object around it ("no parent" at the window), Page Up goes to the window itself and Page Down to its last object. The kind of object you chose and advanced navigation stay as they were when the focus moves.
