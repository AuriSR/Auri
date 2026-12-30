<a id="ContentRecognition"></a>

# Content Recognition

Some programs show text that Auri cannot read: a picture of text, a game, a window that offers no accessibility.
Content recognition reads such text from the screen with Tesseract, a program for optical character recognition (OCR).
It works like NVDA's Windows OCR.

To use it, install Tesseract and the data of the languages you need from your distribution.
When Tesseract or the data of the language is missing, Auri says "OCR not available" and which of the two it is.

<a id="OcrRecognize"></a>

## Recognizing

Content recognition reads what is on the screen where the navigator object is: the object the [Auri Cursor](auri-cursor.md#AuriCursor) is on.
By default the Auri Cursor follows the focus, so most of the time you only need to move the focus.
To recognize a whole window, move the Auri Cursor to the window with object navigation first.

| Name | Key | Description |
|---|---|---|
| Recognize with OCR | Auri+R | Recognizes the content of the navigator object. |
| Next OCR language | none | Changes the recognition language to the next language Tesseract has, and keeps the choice. |
| OCR automatic refresh | none | Turns automatic refresh of a recognition result on and off. |

Auri says "Recognizing", and when Tesseract has finished, the result appears.
A large area can take some time; Auri works normally meanwhile, and a new recognition replaces one that has not finished.
If the object is not on the screen, Auri says "Content is not visible".
If recognition fails, Auri says "Recognition failed".

<a id="OcrWayland"></a>

## In a Wayland Session

In a Wayland session no program can look at the screen by itself. Auri asks the desktop for a picture.
The first time, GNOME asks whether to allow programs to take pictures of the screen. Auri reads the question: press Tab to go to the button that allows it and then Enter. GNOME remembers the answer.
If you did not allow it, or the desktop did not let Auri ask, Auri says "OCR not available: the desktop did not allow a picture of the screen".
On sway and similar desktops Auri uses the program `grim` when it is installed, and nothing is asked.

The desktop leaves each picture in a file, in GNOME in your folder of pictures. Auri deletes the file as soon as it has read it.

Where the desktop does not tell programs where a window is, Auri recognizes the whole screen instead of the object.
On desktops other than GNOME, KDE Plasma and sway, the words of such a result can be read but not clicked.

<a id="OcrResult"></a>

## Reading the Result

The result is a small document: Auri says "Result, document" and its first line.
You read it like text:

| Name | Key | Description |
|---|---|---|
| Result: next line | Down Arrow | Moves to the next line. |
| Result: previous line | Up Arrow | Moves to the previous line. |
| Result: next character | Right Arrow | Moves to the next character. |
| Result: previous character | Left Arrow | Moves to the previous character. |
| Result: next word | Control+Right Arrow | Moves to the next word. |
| Result: previous word | Control+Left Arrow | Moves to the previous word. |
| Result: start of line | Home | Moves to the start of the line. |
| Result: end of line | End | Moves to the end of the line. |
| Result: top | Control+Home | Moves to the start of the result. |
| Result: bottom | Control+End | Moves to the end of the result. |
| Result: activate | Enter, Space or Numpad Enter | Clicks the middle of the word at the cursor, for example to press a button that was recognized. |
| Result: dismiss | Escape | Leaves the result. Auri says the focus again. |
| Refresh document | Auri+F5 | Recognizes the same area again, keeping your place. |

The key that reads the current line (Auri+Up Arrow, or Auri+L in the laptop layout) reads the line of the result.
[Say all](text.md#SayAll) reads the result from your line on.
Find is not available in a result: Auri says "Not supported in this document".
The braille display shows the line of the result with the cursor in it, and its routing keys move the cursor or click a word.

Moving the focus elsewhere also closes the result.
Recognizing again while you are in a result says "Already in a content recognition result".

<a id="OcrLanguages"></a>

## Recognition Language

[Recognition language](settings.md#ocr.language) is the language Tesseract reads.
When it is not set, Auri uses its own language if Tesseract has data for it; otherwise the first language Tesseract has.
The command Next OCR language goes through the languages Tesseract has installed.
To see which ones these are, run `tesseract --list-langs` in a terminal.

<a id="OcrRefresh"></a>

## Refresh and Say All

* [Periodically refresh recognized content](settings.md#ocr.auto_refresh): while you read a result, it is recognized again every second and a half, and new lines are said. This helps with content that keeps changing, such as subtitles. While it is on, Auri+F5 says "The result of content recognition is already automatically updated".
* [Automatically say all on result](settings.md#ocr.auto_say_all): the result is read from start to end as soon as it appears.

Both are off by default and are in the [Vision and OCR category](settings.md#settings-vision).
