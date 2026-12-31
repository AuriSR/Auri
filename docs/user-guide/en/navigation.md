<a id="Navigation"></a>

# Navigating with Auri

You move around your desktop with the usual keys of each program, and Auri tells you where you are. Auri also lets you look around without moving anything, with the [Auri Cursor](auri-cursor.md#AuriCursor) and the [Touch Cursor](touch-cursor.md#TouchCursor). This chapter is about the first way: what Auri says as the focus moves, and the commands that tell you where you are.

<a id="Objects"></a>

## Objects

Every program, and the desktop itself, is made of objects. An object is a single item, such as a button, a check box, a list, a list item, a piece of text or a text field you can type into. Objects can hold other objects: a dialog holds its controls, and a list holds its items.

<a id="SystemFocus"></a>

## Navigating with the System Focus

The system focus, or simply the focus, is the [object](#Objects) that receives the keys you type. When you type into a text field, that field has the focus.

Move the focus as you always would: Tab and Shift+Tab move between controls, the arrow keys move in lists and menus, F10 or Alt opens the menu bar in many programs, and Alt+Tab switches between windows. Each time the focus moves, Auri says the object it landed on.

When the focus enters a new container, such as a dialog, a group or a list, Auri first says the container, the outermost first, and then the object inside it.

While you work on the object that has the focus, Auri says what changes on it:

* Checking a check box, a radio button, a switch or a toggle button: its new state, such as "checked", "not checked", "on" or "pressed".
* Moving a slider, or a spin button with Up Arrow and Down Arrow: the new value.
* Choosing another item in a closed combo box: the item.
* Expanding or collapsing something: "expanded" or "collapsed".
* Pressing a button whose label then changes: the new label.
* Doing something that makes the object unavailable: "unavailable".

Only what really changed is said, and a change never cuts off what is being said.

If a program stops answering, Auri says so, for example "Firefox is not responding", and keeps working in your other programs. It says it again at most every five seconds while you try to use that program.

<a id="FirstLetters"></a>

### First Letters in Lists

In most programs, typing a letter in a list goes to the next item that begins with it. The lists, tables, trees and icon views of programs built with GTK 3 do not do this, or open a small search field instead. There Auri does it for you:

* Type a letter to go to the next item that begins with it. Type it again for the one after that. After the last item the search goes on from the first.
* Type several letters quickly, within a second of each other, to go to the item that begins with all of them.
* Case does not matter. In a table, the column you are in is searched.
* When no item begins with what you typed, you stay where you are.

Space and the characters + - * / ~ . always go to the program, because lists use them, for example to open a branch of a tree. To type another letter to the program, press Auri+F2 before it, or turn off [Go to items of lists by their first letters](settings.md#keyboard.first_letter_navigation).

<a id="ObjectPresentation"></a>

## Object Presentation

Auri says an object in this order: its name, its role, its value and its states, then its description, its shortcut key and its position in its group. For example: "Language, combo box, English, collapsed", or "Settings..., 1 of 6" for an item of a menu.

You can choose what is said in the [Objects and Auri Cursor](settings.md#settings-presentation) category of the settings. Auri+Control+O opens it directly in the desktop layout.

* [Announce containers that are entered](settings.md#presentation.context): says a dialog, group or list as you enter it, before the object inside. On by default.
* [Report object position information](settings.md#presentation.position): says the position of an item in its group, such as "2 of 5". On by default.
* [Report object descriptions](settings.md#presentation.description): says the description of an object after its states. On by default.
* [Report object shortcut keys](settings.md#presentation.shortcut_keys): says the shortcut of a menu item or the access key of a button. On by default.
* [Progress bar output](settings.md#presentation.progress_bar_output): see [Alerts, Notifications and Progress Bars](#AlertsAndNotifications).
* [Report dynamic content changes](settings.md#presentation.dynamic_content): see [Alerts, Notifications and Progress Bars](#AlertsAndNotifications).

<a id="ReportingFocus"></a>

## Reporting the Focus, the Window and the Status Bar

These commands tell you where you are. Pressing a key "twice" means pressing it twice quickly, within the [Multiple key press timeout (ms)](settings.md#keyboard.multiple_press_timeout).

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Report focus | Auri+Tab | Auri+Tab | Says the object that has the focus, read fresh from the program, with the line of text it holds. Pressed twice, spells its name. |
| Read window title | Auri+T | Auri+T | Says the title of the window that has the focus, or the name of its program if it has no title. Pressed twice, spells it. Pressed three times, copies it to the clipboard. |
| Read the window | Auri+B | Auri+B | Reads everything the window shows, line by line. Useful in dialogs. Any key stops it. |
| Read status bar | Auri+End | Auri+Shift+End | Reads the status bar of the window. Pressed twice, spells it. Pressed three times, copies it to the clipboard. |

Auri never reads the status bar by itself, because programs change it all the time. In a dialog, Auri+End reads the status bar of the program's main window. When there is none, Auri says "No status bar found".

<a id="AlertsAndNotifications"></a>

## Alerts, Notifications and Progress Bars

Some things happen away from the focus. Auri tells you about them like this:

* An alert or a message bar that appears in the program you are in is said at once, cutting off speech: its name, "alert", and what it shows. It is not said when the focus is already inside it.
* A message a program sends for screen readers is said when it comes, without cutting off speech.
* A notification of the desktop is said whichever program shows it: "notification" and its text, without cutting off speech.
* A tool tip that appears in the program you are in is said, without cutting off speech.
* A progress bar in the program you are in is said even when it does not have the focus: first "Copying, 10 percent", then the new percentage every ten seconds while it changes, and at once when it is done. A progress bar that has the focus is said by its value.

[Progress bar output](settings.md#presentation.progress_bar_output) chooses how progress bars are reported: Off, Speak (the default), Beep, or Speak and beep. With beeps, Auri plays a short tone at each percent, and the tone rises as the bar fills.

[Report dynamic content changes](settings.md#presentation.dynamic_content) is on by default. When it is off, the new text that appears in a terminal and the live regions of web pages are not read. What a program asks to be said is still said.

Auri keeps the last 55 notifications it said until it exits, so you can hear them again.

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Present last notification message | Auri+Alt+N | Auri+Alt+N | Says the last notification and how long ago it came, such as "Build done 2 minutes ago". |
| Present previous notification message | Auri+Alt+Shift+N | Auri+Alt+Shift+N | Says the notification before the one just said. |
| Present next notification message | Auri+Control+Shift+N | Auri+Control+Shift+N | Says the notification after the one just said. |
| Present notification messages list | Auri+Control+N | Auri+Control+N | Shows the notifications in a window, the newest first, with a Clear button and a Close button. Escape closes it. |
| Progress bar output | Auri+U | none | Goes to the next way of reporting progress bars, such as "Beep for progress bar updates". |
| Report dynamic content changes | Auri+5 | Auri+5 | Turns the reporting of dynamic content changes on or off. |

At either end of the notifications, Auri says "Top" or "Bottom" and the same notification again. With none, it says "No notification messages".

<a id="TimeAndDate"></a>

## The Time and Date

| Name | Desktop key | Laptop key | Description |
|---|---|---|---|
| Report time and date | Auri+F12 | Auri+F12 | Pressed once, says the time, such as "2:05 PM". Pressed twice, says the date, such as "Saturday, November 21, 2026". |
| Report battery status | Auri+Shift+B | Auri+Shift+B | Reports battery status and time remaining if AC is not plugged in. |
| Report clipboard text | Auri+C | Auri+C | Reports the text on the clipboard. Pressed twice, spells it; pressed three times, spells it using character descriptions. |

The time and date come from your system's clock and time zone. In Turkish they are said as "14:05" and "21 Kasım 2026 Cumartesi".
