<a id="Mouse"></a>

# Mouse

When you move the mouse, Auri says what is under the mouse pointer. This works in an X11 session; in a Wayland session, programs are not told where the pointer is, so mouse tracking and the mouse commands are not available there.

<a id="MouseTracking"></a>

## Mouse Tracking

By default, Auri reads the paragraph of text under the pointer as the pointer moves over it. An object without text is said by its name, value and description. The same piece of the same object is not said twice, and a new object cuts off what is being said. While mouse tracking is on, pressing the left or right mouse button stops speech.

The [Keyboard and Mouse](settings.md#settings-keyboard) category of the settings has these choices. Auri+Control+M opens it directly in the desktop layout.

* [Enable mouse tracking](settings.md#mouse.tracking): says what is under the pointer as it moves. On by default.
* [Text unit resolution](settings.md#mouse.text_unit): how much of the text under the pointer is said: character, word, line or paragraph. Paragraph by default.
* [Report object when mouse enters it](settings.md#mouse.report_object): says the object the pointer comes onto, as the focus would be said, before its text. Off by default.
* [Report mouse shape changes](settings.md#mouse.report_shape): says the new shape of the pointer, such as "edit cursor", "link cursor" or "busy cursor". Off by default.
* [Ignore mouse input from other applications](settings.md#mouse.ignore_injected): follows only moves and clicks of a real mouse, not those other programs send. Off by default.

[Follow mouse cursor](settings.md#review.follow_mouse), in the Objects and Auri Cursor category, makes the Auri Cursor go to the object under the pointer as it moves.

<a id="MouseCommands"></a>

## Mouse Commands

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Mouse tracking | Auri+M | Auri+Shift+M | Turns mouse tracking on or off: "Mouse tracking off". |
| Mouse text unit resolution | none | none | Goes to the next unit of text said under the pointer. |
| Left mouse button lock | Shift+Numpad Divide | Auri+Control+Left Bracket | Locks the left mouse button down where the pointer is: "Left mouse button lock". Press again to let it go: "Left mouse button unlock". |
| Right mouse button lock | Shift+Numpad Multiply | Auri+Control+Shift+Right Bracket | Locks the right mouse button down: "Right mouse button locked". Press again to let it go: "Right mouse button unlocked". |
| Scroll up | none | none | Turns the mouse wheel one step up at the pointer. |
| Scroll down | none | none | Turns the mouse wheel one step down at the pointer. |
| Scroll left | none | none | Turns the mouse wheel one step left at the pointer. |
| Scroll right | none | none | Turns the mouse wheel one step right at the pointer. |

To drag something, lock the left button down, move the pointer, and press the lock key again to let go. In the desktop layout, Shift+Numpad Divide and Shift+Numpad Multiply work only while Num Lock is off.

Unlike in NVDA, Numpad Divide and Numpad Multiply click what the [Auri Cursor](auri-cursor.md#ReviewAndFocus) is on, not where the mouse pointer is. To click where the pointer is, first bring the Auri Cursor to it with Auri+Numpad Multiply (laptop layout: Auri+Shift+N), then press Numpad Divide (laptop layout: Auri+7). To move the pointer to the Auri Cursor, press Auri+Numpad Divide (laptop layout: Auri+9).

In a Wayland session, these commands say "Not available in a Wayland session".
