<a id="Browsers"></a>

# Web Browsers and Documents

Auri works with Firefox and with Chromium.
Both are read in browse mode with all the keys of this chapter.

<a id="FirefoxBrowser"></a>

## Firefox

Firefox can be started before or after Auri.
If it was running before Auri started, it becomes readable the next time you use its window.

In native selection mode, Firefox shows a selection that covers several parts of the page as one selection in each part.

<a id="ChromiumBrowser"></a>

## Chromium

Start Chromium, and browsers built on it, after Auri.
A Chromium window that was already open when Auri started cannot be read.
Auri tells you so when it starts and asks you to restart that browser.

<a id="WebLikePrograms"></a>

## Programs Built Like Web Pages

Some programs are built like web pages, for example Visual Studio Code.
Most of their window says it is an application, so every key goes to the program, as in focus mode, and Auri says nothing about modes on the way in.
Parts that are documents, such as a help page or a preview, are read in browse mode, and Auri tells you the mode when you move between the two.
Auri+Space still switches by hand.

While such a program starts, you may hear the browse mode sound once before its window has any content.

<a id="OnlineEditors"></a>

## Google Docs and Other Online Editors

Google Docs, Sheets and Slides draw their document themselves: it is not text of the page.
They tell a screen reader what to say, and Auri says it.

* Turn on the editor's screen reader support first: press Control+Alt+Z in the document, or choose Accessibility in its Tools menu. This is needed once.
* Auri is in focus mode in the document, so every key goes to the editor. The arrow keys move the editor's cursor and its own shortcuts work.
* Auri says what the editor announces: the character, word or line you move to, what you delete, the formatting you change, and its messages. When you move over the same letter or the same line twice, it is said twice.
* With the editor's braille support also on (Control+Alt+H in Google Docs, or Accessibility in its Tools menu), the editor gives its document to the browser as text. Auri then reads it as any text field: the arrow keys say the line, word or character, by the lines of the screen, and the commands that read the current line, word or character work. Both ways work; this one is the one Orca needs. A very long document is read up to its first 3000 parts.
* Auri says the characters and words you type, as in any text field. Where the editor takes the keys itself and the browser reports nothing of them, Auri says them from the keyboard. It never does that in a password field.
* The editor's menus open with its own keys (Alt+Shift+F for File in Chromium), and Auri reads their items.
* Escape switches to browse mode, where you can read the page around the document; Auri+Space goes back to focus mode.

Auri's own reading commands, such as read current line and say all, have nothing to read in such a document, because its text is not in the page: use the editor's keys.
If you hear nothing as you move, screen reader support is off in the editor, or [Report dynamic content changes](settings.md#presentation.dynamic_content) is off in Auri.

<a id="ThunderbirdMessages"></a>

## Mail in Thunderbird

A message you open in Thunderbird is read in browse mode, like a web page, with headings, links, lists and all the keys above.
A message you are writing is a text field, not a page: there are no modes, and every key types.

<a id="OtherBrowseDocuments"></a>

## Other Documents

A LibreOffice Writer document has a browse mode that you switch on with Auri+Space; see [Browse Mode in Writer](applications.md#LibreOfficeBrowseMode).
Calc and Impress documents are not read in browse mode; see [Applications](applications.md#Applications).

Web pages in Windows programs that run under Wine, including Wine's own Internet Explorer, are read in browse mode, with single letter navigation, tables, focus mode and activating; see [Applications](applications.md#Applications).

A document that is edited as a whole inside a page, such as the box a chat site writes messages in, is a field of the page: it is in focus mode, and Escape goes back to browse mode.
