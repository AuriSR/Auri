//! The second half of the commands: the Auri Cursor, object navigation,
//! Remote Access, formatting toggles, the screen curtain, the speech viewer,
//! content recognition, notifications.

use super::super::{command, lifecycle, CommandSpec};

pub(super) const MORE: &[CommandSpec] = &[
    // The Auri Cursor: NVDA's review cursor, in NVDA's words.
    command("review.home", "Auri cursor: top line", "Moves the Auri Cursor to the top line of what it reviews and speaks it."),
    command("review.end", "Auri cursor: bottom line", "Moves the Auri Cursor to the bottom line of what it reviews and speaks it."),
    command("review.previous-line", "Auri cursor: previous line", "Moves the Auri Cursor to the previous line of what it reviews and speaks it."),
    command(
        "review.current-line",
        "Auri cursor: current line",
        "Reports the line where the Auri Cursor is situated. If this key is pressed twice, the current line will be spelled. Pressing three times will spell the line using character descriptions.",
    ),
    command("review.next-line", "Auri cursor: next line", "Moves the Auri Cursor to the next line of what it reviews and speaks it."),
    command(
        "review.start-of-line",
        "Auri cursor: start of line",
        "Moves the Auri Cursor to the first character of the line where it is situated and speaks it.",
    ),
    command("review.end-of-line", "Auri cursor: end of line", "Moves the Auri Cursor to the last character of the line where it is situated and speaks it."),
    command("review.previous-word", "Auri cursor: previous word", "Moves the Auri Cursor to the previous word of what it reviews and speaks it."),
    command(
        "review.current-word",
        "Auri cursor: current word",
        "Speaks the word where the Auri Cursor is situated. Pressing twice spells the word. Pressing three times spells the word using character descriptions.",
    ),
    command("review.next-word", "Auri cursor: next word", "Moves the Auri Cursor to the next word of what it reviews and speaks it."),
    command("review.previous-character", "Auri cursor: previous character", "Moves the Auri Cursor to the previous character of the line and speaks it."),
    command(
        "review.current-character",
        "Auri cursor: current character",
        "Reports the character where the Auri Cursor is situated. Pressing twice reports a description or example of that character. Pressing three times reports the numeric value of the character in decimal and hexadecimal.",
    ),
    command("review.next-character", "Auri cursor: next character", "Moves the Auri Cursor to the next character of the line and speaks it."),
    command(
        "review.next-mode",
        "Auri cursor: next review mode",
        "Switches to the next review mode (object, document or screen) and puts the Auri Cursor at the object it reviews.",
    ),
    command(
        "review.previous-mode",
        "Auri cursor: previous review mode",
        "Switches to the previous review mode (object, document or screen) and puts the Auri Cursor at the object it reviews.",
    ),
    command("review.above", "Auri cursor: word above", "Moves the Auri Cursor to the word above the current word and speaks it."),
    command("review.below", "Auri cursor: word below", "Moves the Auri Cursor to the word below the current word and speaks it."),
    command(
        "review.current-object",
        "Report navigator object",
        "Reports the current navigator object. Pressing twice spells this information, and pressing three times copies name and value of this object to the clipboard.",
    ),
    // NVDA's object navigation: the navigator object is what the Auri Cursor reads in object review.
    command("object.parent", "Navigator object: containing object", "Moves the navigator object to the object containing it."),
    command("object.next", "Navigator object: next", "Moves the navigator object to the next object."),
    command("object.previous", "Navigator object: previous", "Moves the navigator object to the previous object."),
    command("object.first-child", "Navigator object: first inside", "Moves the navigator object to the first object inside it."),
    command(
        "object.next-in-flow",
        "Navigator object: next in flattened view",
        "Moves to the next object in a flattened view of the object navigation hierarchy.",
    ),
    command(
        "object.previous-in-flow",
        "Navigator object: previous in flattened view",
        "Moves to the previous object in a flattened view of the object navigation hierarchy.",
    ),
    command("object.activate", "Activate navigator object", "Performs the default action on the current navigator object (example: presses it if it is a button)."),
    command(
        "review.say-all",
        "Auri cursor: say all",
        "Reads from the Auri Cursor up to the end of what it reviews, moving the Auri Cursor as it goes. Any key stops it.",
    ),
    command("review.copy", "Auri cursor: copy", "Copies what the Auri Cursor read last to the clipboard: the line, the word, the character or the object."),
    command("review.append", "Auri cursor: append", "Adds what the Auri Cursor read last to the text on the clipboard, on a line of its own."),
    // NVDA's start marker of the review cursor.
    command(
        "review.mark-start",
        "Auri cursor: mark start",
        "Marks the current position of the Auri Cursor as the start of text to be selected or copied",
    ),
    command(
        "review.move-to-mark",
        "Auri cursor: move to start marker",
        "Move the Auri Cursor to the position marked as the start of text to be selected or copied",
    ),
    command(
        "review.select-copy",
        "Auri cursor: select then copy",
        "If pressed once, the text from the previously set start marker up to and including the current position of the Auri Cursor is selected. If pressed twice, the text is copied to the clipboard",
    ),
    // NVDA's reports of locations, and its simple review mode.
    command(
        "read.location",
        "Report caret location",
        "Reports information about the location of the text or object at the position of system caret. Pressing twice may provide further detail.",
    ),
    command(
        "review.location",
        "Report Auri cursor location",
        "Reports information about the location of the text or object at the Auri Cursor. Pressing twice may provide further detail.",
    ),
    command("review.simple-mode", "Simple review mode", "Toggles simple review mode on and off"),
    command(
        "review.to-focus",
        "Auri cursor to focus",
        "Sets the Auri Cursor to the current focus, and to the position of the caret inside it, if possible.",
    ),
    command("review.focus-here", "Focus to Auri cursor", "Moves the focus, and the caret where there is one, to where the Auri Cursor is."),
    command("review.route-pointer", "Mouse to Auri cursor", "Moves the mouse pointer to where the Auri Cursor is."),
    command("review.to-pointer", "Auri cursor to mouse", "Sets the Auri Cursor to the object under the mouse pointer and speaks it."),
    command("review.left-click", "Auri cursor: left click", "Presses or clicks what the Auri Cursor is on."),
    command("review.right-click", "Auri cursor: right click", "Opens the context menu of what the Auri Cursor is on."),
    command("review.find", "Auri cursor: find", "Asks for a text and moves the Auri Cursor to where it is shown next."),
    command("review.find-next", "Auri cursor: find next", "Moves the Auri Cursor to where the text looked for last is shown next."),
    command("review.find-previous", "Auri cursor: find previous", "Moves the Auri Cursor to where the text looked for last is shown before."),
    command(
        "input.pass-next-key",
        "Pass next key through",
        "The next key that is pressed is not handled by Auri at all: it goes straight to the application.",
    ),
    // Remote Access, as NVDA describes its commands.
    command("remote.toggle-connection", "Toggle Remote Access", "Toggles whether Remote Access is connected"),
    command("remote.switch-control", "Switch control between local and remote computer", "Switches whether the keyboard controls the local or remote computer"),
    command("remote.connect", "Connect to another computer", "Connects to a remote computer"),
    command("remote.disconnect", "Disconnect Remote Access", "Disconnects from the current Remote Access session"),
    command("remote.mute", "Mute remote", "Mutes or unmutes the speech coming from the remote computer"),
    command("remote.push-clipboard", "Send clipboard", "Sends the contents of the clipboard to the remote computer"),
    command("remote.copy-link", "Copy link", "Copies a link to the current Remote Access session to the clipboard"),
    command("remote.send-sas", "Send control+alt+delete", "Sends control+alt+delete to the controlled computer."),
    // NVDA's document formatting toggles, without keys as NVDA's are.
    command("formatting.cycle-line-indentation", "Line indentation reporting", "Cycles through line indentation settings"),
    command(
        "formatting.toggle-ignore-blank-lines",
        "Ignore blank lines for line indentation reporting",
        "Toggles on and off the ignoring of blank lines for line indentation reporting",
    ),
    // NVDA's Screen Curtain.
    command(
        "screen-curtain.toggle",
        "Screen curtain",
        "Toggles the state of the screen curtain, enable to make the screen black or disable to show the contents of the screen. Pressed once, screen curtain is enabled until you restart Auri. Pressed twice, screen curtain is enabled until you disable it",
    ),
    command("screen-curtain.report", "Report screen curtain state", "Reports the state of the screen curtain."),
    // NVDA's speech viewer (its Tools menu); no key, as in NVDA.
    command(
        "tools.speech-viewer",
        "Speech viewer",
        "Toggles the Auri Speech viewer, a floating window that allows you to view all the text that Auri is currently speaking",
    ),
    // NVDA's content recognition, its Windows OCR; Tesseract here.
    command("ocr.recognize", "Recognize with OCR", "Recognizes the content of the current navigator object with Tesseract OCR"),
    command("ocr.cycle-language", "Next OCR language", "Cycles through the available languages for Tesseract OCR"),
    command("ocr.toggle-auto-refresh", "OCR automatic refresh", "Toggle periodical refresh of an OCR result"),
    // NVDA's NVDA+Shift+D.
    command(
        "speech.cycle-audio-ducking",
        "Cycle audio ducking mode",
        "Cycles through audio ducking modes which determine when Auri lowers the volume of other sounds",
    ),
    // Orca's notification presenter: the notifications said before.
    command("notifications.last", "Present last notification message", "Says the last notification, and how long ago it came."),
    command("notifications.previous", "Present previous notification message", "Says the notification before the one said, and how long ago it came."),
    command("notifications.next", "Present next notification message", "Says the notification after the one said, and how long ago it came."),
    command(
        "terminal.table-mode",
        "Table mode in terminals",
        "Switches table mode on and off: with it on, the table keys move by row and column in what a command wrote in a terminal, and a column is said with its header.",
    ),
    command(
        "terminal.quiet-until-prompt",
        "Quiet until the prompt in terminals",
        "In a terminal: does not say what the command goes on writing. Speech comes back by itself with the prompt, or when something is asked. Pressed again, speech comes back at once.",
    ),
    command(
        "terminal.quiet-region",
        "Set or remove a quiet region in terminals",
        "In a terminal: what changes on the line the Auri Cursor is on is not said by itself, or on the lines from the start marker to it. On a quiet region, removes it.",
    ),
    command("terminal.read-region", "Read the quiet regions in terminals", "In a terminal: reads what stands in the quiet regions now."),
    // The key of SysTray List, NVDA's add-on.
    command("tray.open", "System tray list", "Shows the icons in the system tray in a window, where they can be clicked. Pressed twice, shows the open windows."),
    command(
        "notifications.actions",
        "Notification actions",
        "On a notification in GNOME's list of notifications: opens the list of what it offers to do, such as Reply. Up and Down go through it, Enter does it.",
    ),
    command("notifications.list", "Present notification messages list", "Shows the notifications said before, the newest first, in a window."),
    // The keys of a recognition result, while it is read (NVDA's cursor manager of its result).
    command("result.next-line", "Result: next line", "Moves to the next line of the recognition result."),
    command("result.previous-line", "Result: previous line", "Moves to the previous line of the recognition result."),
    command("result.next-word", "Result: next word", "Moves to the next word of the recognition result."),
    command("result.previous-word", "Result: previous word", "Moves to the previous word of the recognition result."),
    command("result.next-character", "Result: next character", "Moves to the next character of the recognition result."),
    command("result.previous-character", "Result: previous character", "Moves to the previous character of the recognition result."),
    command("result.line-start", "Result: start of line", "Moves to the start of the line of the recognition result."),
    command("result.line-end", "Result: end of line", "Moves to the end of the line of the recognition result."),
    command("result.first-line", "Result: top", "Moves to the start of the recognition result."),
    command("result.last-line", "Result: bottom", "Moves to the end of the recognition result."),
    command("result.activate", "Result: activate", "Activates the text at the cursor if possible"),
    command("result.exit", "Result: dismiss", "Dismiss the recognition result"),
    // Auri's own.
    command(
        "read.window-text",
        "Show the text of the window",
        "Shows all the text of the active window in a window where it can be read, selected and copied.",
    ),
    // The Resource Monitor: its commands are those of the add-on for NVDA of that name.
    command(
        "resources.layer",
        "Resource Monitor commands",
        "Enter the Resource Monitor command layer.",
    ),
    command(
        "resources.summary",
        "Report the resource summary",
        "Presents used RAM, average CPU load, and load average. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.cpu",
        "Report the processor load",
        "Presents the average CPU load, load averages, CPU temperature if available, and the load of each core. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.memory",
        "Report memory usage",
        "Presents the used and total RAM and swap space. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.storage",
        "Report storage usage",
        "Presents the used and total space of mounted local, removable, and network filesystems. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.wifi",
        "Report the wireless network",
        "Announces the wireless network name (SSID), signal strength, and security type. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.system",
        "Report the operating system",
        "Announces the Linux distribution, CPU architecture, kernel version, and desktop session. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.uptime",
        "Report the uptime",
        "Announces the system's uptime. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.gpu",
        "Report GPU usage",
        "Announces GPU usage and temperature. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.gpu-memory",
        "Report GPU memory usage",
        "Announces GPU memory usage. If pressed twice, copies the information to the clipboard.",
    ),
    command(
        "resources.exit",
        "Leave the Resource Monitor commands",
        "Leaves the Resource Monitor command layer.",
    ),
    // Going back through what Auri said.
    command(
        "said.copy",
        "Copy what Auri said",
        "Copies what Auri said last to the clipboard, or the earlier announcement you went back to.",
    ),
    command("said.before", "Previous announcement", "Goes back to what Auri said before, and says it again."),
    command("said.after", "Next announcement", "Goes forward to what Auri said after that, and says it again."),
    command(
        "said.start-recording",
        "Start recording what Auri says",
        "Collects everything Auri says from now on, so that it can be copied together.",
    ),
    command(
        "said.stop-recording",
        "Stop recording and copy",
        "Stops collecting what Auri says, and copies all of it to the clipboard.",
    ),
    command("said.list", "List what Auri said", "Shows what Auri said so far in a window, the newest first, where it can be read and copied."),
    // Auri Agent (docs/developer/agent.md): Auri's own.
    command("agent.chat", "Auri Agent chat", "Opens the chat with Auri Agent: write what it is to do in the window in front, or what you want to know of it."),
    command("agent.stop", "Stop Auri Agent", "Stops what Auri Agent is doing."),
    command("agent.new", "New conversation with Auri Agent", "Forgets the conversation with Auri Agent and starts a new one."),
    command("agent.say-last", "Auri Agent's last answer", "Says the last answer of Auri Agent again."),
    lifecycle("menu.open", "Open the Auri menu", "Opens Auri's main menu."),
    lifecycle("auri.quit", "Quit Auri", "Stops the screen reader."),
    // NVDA's, which has no key there.
    lifecycle("auri.restart", "Restart Auri", "Restarts the screen reader."),
    lifecycle("auri.restart-debug", "Restart Auri in debug mode", "Restarts the screen reader, and has it write what it does into a file, for finding out why something went wrong."),
];
