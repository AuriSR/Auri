<a id="Limitations"></a>

# Limitations

What Auri does not do, or does only in part. Where there is a way around it, it is given here.

<a id="LimitationsDesktop"></a>

## Desktops and Sessions

* In a Wayland session, Auri's keys need the [key helper](installation.md#KeyHelper). It has not had an independent security review.
* In a Wayland session, mouse tracking works on GNOME from version 50 on, KDE Plasma 6 and sway, and there [with some gaps](mouse.md#MouseWayland). The visual highlight and the screen curtain [work there too](vision.md#VisionWayland), except for the curtain on GNOME with some graphics cards of virtual machines. On other desktops some or all of the three are missing.
* In a Wayland session, clicking, moving the pointer and telling the place of an object work on GNOME, KDE Plasma and sway. On other desktops no program is told where a window is. [Content recognition](content-recognition.md#OcrWayland) reads the whole screen there, but its words cannot be clicked.
* GNOME's window for taking screenshots gives its controls no names and does not answer to Tab, so Auri is silent there. Shift+Print Screen takes a picture of the whole screen and Alt+Print Screen one of the window, both without it.
* Of login screens, Auri reads those of GDM and of LightDM's GTK greeter. It does not read SDDM or Plasma's login manager. On GDM's login screen Auri has no keys of its own.
* In an X11 session, an open menu or an open drop-down list of some programs takes the whole keyboard. Auri's own keys do not work until you close it. Auri still reads the items as you move through them.
* Auri is not offered as a Flatpak or a Snap. A program in such a sandbox cannot hold the keyboard, start with the session or reach other programs as a screen reader must.

<a id="LimitationsSpeech"></a>

## Speech and Languages

* Auri's own words are in 34 languages. In all but English and Turkish, much of the translation was made by a computer and has mistakes. This guide is in English and Turkish only. Any language can be read, with a voice that speaks it.
* No key pauses speech and goes on from the same place.
* Braille displays work through BRLTTY only.

<a id="LimitationsPrograms"></a>

## Programs

* Programs built on Chromium have to be started after Auri. Auri tells you when one was started before it.
* Browse mode in LibreOffice is there in Writer only. Footnotes, sections and horizontal lines cannot be moved to.
* When a GTK 4 program shows a message bar in its window, Auri does not announce it: the toolkit does not report it. The [text of the window](text.md#WindowText) has it.
* The terminal Ptyxis has to be [allowed to talk to screen readers](applications.md#TerminalPrograms) first.
* Qt programs do not report that a branch of a tree was opened or closed. Auri says the state when you come to the item again.
* A Java program that does not run on HotSpot, the usual Java runtime, has to be started with `auri java run`. Pages shown inside JavaFX programs are not read.
* In games and other programs that draw their own window, only [content recognition](content-recognition.md#ContentRecognition) can help.

<a id="LimitationsLength"></a>

## Very Long Documents

* When you select a very long text, Auri says how many characters are selected and does not read them all.
* A copy from browse mode ends after two million characters, and Auri says so.
* Moving through a very large web page takes noticeably longer for each key.
