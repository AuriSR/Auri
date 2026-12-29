<a id="GettingStarted"></a>

# Getting Started

<a id="AuriKey"></a>

## The Auri Key

Most of Auri's commands are a key pressed together with the Auri key. By default the Auri key is Insert, and Numpad Insert (the 0 of the number pad, with Num Lock off). Caps Lock can be an Auri key too.

You choose the Auri keys under [Select Auri Modifier Keys](settings.md#keyboard.auri_keys) in the Keyboard settings: Insert, Numpad insert and Caps lock. At least one must be checked. The change takes effect at once.

While you hold the Auri key, every key you press goes to Auri and none to the application. If a key has no command, nothing happens and Auri says nothing.

To use an Auri key for its own purpose, press it twice quickly. Insert then reaches the application; Caps Lock switches the lock, and Auri says "Caps Lock on" or "Caps Lock off". How quick "twice" is, is set by [Multiple key press timeout (ms)](settings.md#keyboard.multiple_press_timeout).

In an X11 session, using Caps Lock as the Auri key changes the keyboard settings of the X server for as long as Auri runs. Auri puts them back when it exits. If Auri was killed and Caps Lock does not lock any more, run `auri recover`.

<a id="EmergencyKeys"></a>

## If the Keyboard Stops Answering

Hold both Shift keys and press Escape. Auri lets go of the keyboard at once and says "Keyboard released. Auri commands are off until Auri is restarted". Auri still reads the focus, but its commands are off until you start Auri again.

<a id="KeyboardLayouts"></a>

## Keyboard Layouts

Auri has two sets of keys, as NVDA has: the desktop layout and the laptop layout. The desktop layout, the default, uses the number pad for the Auri Cursor. The laptop layout is for keyboards without a number pad. Choose it with [Keyboard layout](settings.md#keyboard.layout) in the Keyboard settings.

This guide gives the desktop key first, and the laptop key after it where it is different.

<a id="InputHelp"></a>

## Input Help

To learn where the keys are and what they do, press Auri+1. Auri says "input help on. Press Auri+1 again to turn it off."

While input help is on, every key you press is said by its name, followed by what its command does where you are. Nothing is run and no key reaches the application. Press Auri+1 again to turn it off; Auri says "input help off".

<a id="AuriMenu"></a>

## The Auri Menu

Press Auri+N anywhere to open the Auri menu. It has these items:

* Settings...
* Speech dictionaries (a submenu)
* Punctuation/symbol pronunciation...
* Input gestures...
* Remote Access (a submenu)
* Tools (a submenu, with the Speech viewer, [Add-ons](add-ons.md#AddOnsWindow), [Auri Agent](auri-agent.md#AuriAgent) and [Wine prefixes](applications.md#WinePrefixes))
* Configuration profiles...
* Reset configuration to factory defaults
* Help (a submenu, with this guide, [Check for update...](installation.md#Updating) and About Auri...)
* Install pending update, only while an [update](installation.md#Updating) you downloaded waits
* Exit

Move with the Up and Down arrows; Home and End go to the first and last item. Press a letter to move to the next item that starts with it. Press Enter to choose an item. Right arrow opens a submenu, and Left arrow or Escape goes back from it. Escape in the menu closes it and returns you to the application you were in.

<a id="FirstKeys"></a>

## The First Keys to Learn

These keys are used most often. All of them can be changed in [Input Gestures](#InputGestures).

| Name | Key | Description |
|---|---|---|
| Stop speech | Control | Stops speaking immediately. |
| Open the Auri menu | Auri+N | Opens the Auri menu. |
| Input help | Auri+1 | Turns input help on or off. |
| Quit Auri | Auri+Q | Stops the screen reader. |
| Restart Auri | Auri+Control+Q | Restarts the screen reader. |
| Speech mode | Auri+S | Goes to the next speech mode. |
| Report focus | Auri+Tab | Reports the object that has the focus. Twice: spells its name. |
| Read window title | Auri+T | Reads the title of the active window. Twice: spells it. Three times: copies it to the clipboard. |
| Read current line | Auri+Up arrow (laptop: Auri+L) | Reads the line the caret is on. Twice: spells it. |
| Read selection | Auri+Shift+Up arrow (laptop: Auri+Shift+S) | Reads the selected text. |
| Say all | Auri+Down arrow (laptop: Auri+A) | Reads from the caret to the end, moving the caret along. Any key stops it. |
| Read the window | Auri+B | Reads all controls in the active window. |
| Read status bar | Auri+End (laptop: Auri+Shift+End) | Reads the status bar of the active window. Twice: spells it. Three times: copies it to the clipboard. |
| Repeat last announcement | Auri+X | Speaks the last announcement again. |
| Report time and date | Auri+F12 | Once: the time. Twice: the date. |
| Switch between browse mode and focus mode | Auri+Space | In a document: switches between browse mode and focus mode. |
| Pass next key through | Auri+F2 | The next key you press goes straight to the application. |
| Sleep mode | Auri+Shift+S (laptop: Auri+Shift+Z) | Turns sleep mode on or off for the active application. |

Sleep mode is for applications that speak for themselves. While it is on, Auri says nothing of that application and takes none of its keys; the same key again turns it off, and Auri says "Sleep mode off". Sleep mode lasts until Auri exits. Unlike NVDA, the other Auri key commands do nothing in an application in sleep mode.

<a id="StoppingSpeech"></a>

## Stopping Speech

Press Control to stop speech at once. Any other key that you press also stops speech, except Shift, Alt, Super and the lock keys pressed alone. The command Stop speech has no other key, but you can give it one in [Input Gestures](#InputGestures).

Auri has no command that pauses speech and continues where it left off, as Shift does in NVDA. In Auri, Shift neither stops nor pauses speech.

If you play games, a game controller can stop speech too, as a key does: see [Speech interrupt for game controllers](settings.md#keyboard.controller_speech_interrupt) in the Keyboard settings.

<a id="SpeechModes"></a>

## Speech Modes

Auri has NVDA's four speech modes:

* Talk: Auri speaks as usual. Auri always starts in this mode.
* On-demand: Auri speaks only when you use a command that reports something, such as reading the window title, the current line or the focus, or say all. It does not speak when the focus or the caret moves.
* Off: Auri says nothing, but its commands still work, unlike in sleep mode.
* Beeps: a short beep is heard instead of each thing Auri would say.

Press Auri+S to go to the next mode: from talk to on-demand, off, beeps and back to talk. Auri says the new mode, for example "Speech mode on-demand". The speech mode is not kept: Auri starts in talk mode each time. Auri's sounds, such as the sound of browse mode, are heard in every mode.

<a id="SettingsWindow"></a>

## The Settings Window

Choose Settings... in the Auri menu to open the settings window. Every setting of Auri is in it. Its title says which category you are in and which configuration you are changing, for example "Auri Settings: General (normal configuration)".

The categories are listed at the left: [General](settings.md#settings-general), [Speech](settings.md#settings-speech), [Keyboard and Mouse](settings.md#settings-keyboard), [Objects and Auri Cursor](settings.md#settings-presentation), [Browse Mode](settings.md#settings-browse), [Documents](settings.md#settings-formatting), [Braille](settings.md#settings-braille), [Vision and OCR](settings.md#settings-vision) and [Remote Access](settings.md#settings-remote).

To use the window:

* Move through the categories with the Up and Down arrows. The settings of a category are shown at once.
* Press Tab to go through the settings of the category, and then to the OK, Cancel and Apply buttons. Auri reads the description of each setting after it.
* In a combo box, the Up and Down arrows and the first letter of a choice choose at once; Alt+Down opens the list.
* Control+Tab and Control+Shift+Tab go to the next and previous category from anywhere in the window.
* OK, or Enter, saves your changes and closes the window.
* Apply saves your changes and leaves the window open.
* Cancel, or Escape, closes the window and changes nothing.

Some categories can be opened directly with a key, as in NVDA:

| Name | Key | Description |
|---|---|---|
| General settings | Auri+Control+G | Shows Auri's general settings. |
| Speech settings | Auri+Control+V | Shows Auri's speech settings. |
| Select synthesizer | Auri+Control+S | Shows the [Select Synthesizer dialog](speech.md#SelectSynthesizer). |
| Keyboard settings | Auri+Control+K | Shows Auri's keyboard settings. |
| Braille settings | Auri+Control+A | Shows Auri's braille settings. |
| Mouse settings | Auri+Control+M (desktop layout only) | Shows Auri's mouse settings. |
| Object presentation settings | Auri+Control+O (desktop layout only) | Shows Auri's object presentation settings. |
| Browse mode settings | Auri+Control+B | Shows Auri's browse mode settings. |
| Document formatting settings | Auri+Control+D | Shows Auri's document formatting settings. |

A change is in force as soon as you press OK or Apply. No setting needs Auri to be started again. If a value is not accepted, Auri tells you which category and setting it is in, and nothing is changed.

<a id="SavingSettings"></a>

## How Settings Are Saved

Every change is saved at once. This is so for the settings window, for the [speech settings ring](speech.md#SpeechSettingsRing), and for commands that switch something, such as Auri+P for the symbol level or Auri+2 for typed characters. Auri has no "Save configuration" and no "Revert to saved configuration" commands. The speech mode and sleep mode are not kept: Auri always starts in talk mode, with sleep mode off.

When a [configuration profile](configuration-profiles.md#ConfigurationProfiles) is being edited, changes go into that profile instead of the normal configuration.

Your settings are in the folder `~/.config/auri`:

* `config.toml` holds your settings, only those that differ from the defaults;
* `keymap.toml` holds the shortcuts you changed;
* the folder `dictionaries` holds your speech dictionaries, and the folder `profiles` your configuration profiles.

`auri config path` tells you where the settings file is. `auri config show` lists every setting with its value, and `auri config default` prints a complete settings file with every setting described.

You may edit `config.toml` by hand; do it while Auri is not running, or start Auri again after. A mistake in the file never keeps Auri from starting: Auri uses the default for that setting and says once, for example, "The configuration file has 2 problems. Run auri config check to hear them". `auri config check` then tells you each problem. A file that cannot be read at all is renamed, never deleted, and the defaults are used.

To start Auri once with all default settings, without reading or writing your settings, run `auri --safe-mode`.

<a id="FactoryDefaults"></a>

## Resetting to Factory Defaults

Choose Reset configuration to factory defaults in the Auri menu. Auri asks "Are you sure you want to reset all settings to their factory defaults? This cannot be undone." No is chosen at first. Choose Yes, and Auri says "Configuration restored to factory defaults".

Every setting goes back to its default, and every configuration profile is deactivated; the profiles themselves are kept. Your shortcuts are not changed: [Input Gestures](#InputGestures) has its own reset.

<a id="InputGestures"></a>

## Input Gestures

In the Input Gestures window you see the keys of all of Auri's commands, and add, change and remove them. Open it with Input gestures... in the Auri menu.

The commands are in a tree, by category, as in NVDA: Browse mode, Configuration, Speech, System focus and so on. Each command is shown by its name, such as "Report clipboard text". To hear what a command does in full, turn on input help with Auri+1 and press its key.

* Move through the tree with the arrow keys: Right opens a category, Left closes it. Open a command to see its shortcuts below it.
* Shift+Tab goes to the filter field. Type words there, and the tree shows only the commands whose names have all of them.
* Tab goes from the tree to the buttons that work there: Add, Change, Remove, Reset to factory defaults, then OK and Cancel.

To add a shortcut, choose the command and press Add. Then press the new shortcut; it runs nothing. Auri asks which keyboards it is for: the current layout only, such as "desktop keyboard", or "keyboard, all layouts". Escape gives up. If another command already has that shortcut, Auri asks whether to give it to this command instead.

To remove a shortcut, choose it and press Remove or Delete. Reset to factory defaults puts back all of Auri's built-in shortcuts.

Your changes take effect when you press OK, and are saved in `keymap.toml`. Cancel changes nothing.

A shortcut without the Auri key can be given only to commands of browse mode, such as single letter navigation; for other commands it is refused, because the key would be taken from every application. The arrow keys, Home, End, Page Up and Page Down of browse mode are not listed, as in NVDA. Tab and Escape in documents, and the keys of Auri's own lists, cannot be changed.
