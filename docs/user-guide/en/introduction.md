<a id="Introduction"></a>

# Introduction

Welcome to Auri!

Auri is a free screen reader for Linux. It speaks what is on the screen, and can show it on a braille display, so that blind and vision impaired people can use the Linux desktop and its applications. Auri is free software, under the GNU General Public License, version 3 or later.

<a id="GeneralFeatures"></a>

## What Auri Does

With Auri you can:

* use applications built with GTK 3, GTK 4 and Qt 6, the Chromium and Firefox web browsers, LibreOffice Writer, Calc and Impress, and terminals;
* read web pages in browse mode, with single letter navigation, the elements list and find, as in NVDA;
* review what is on the screen with the Auri Cursor (NVDA's review cursor) and move through objects with object navigation;
* hear speech through Speech Dispatcher, the speech server of the desktop, or through eSpeak NG built into Auri;
* read on a braille display driven by BRLTTY;
* control another computer, or be controlled, with NVDA's Remote Access;
* hear Windows programs that speak through NVDA, run under Wine;
* use programs written in Java (Swing, JavaFX, SWT), such as the JetBrains IDEs, Eclipse and JabRef;
* change pronunciation with speech dictionaries and symbol pronunciation, and keep different settings for different applications with configuration profiles.

<a id="AuriAndNVDA"></a>

## Auri and NVDA

Auri is modelled on NVDA, the free screen reader for Windows. If you know NVDA, you already know most of Auri: the keys, the menu, the settings, the dialogs and the words Auri says follow NVDA's. Where NVDA has the NVDA key, Auri has the Auri key: NVDA+N opens the NVDA menu, Auri+N opens the Auri menu. Auri's review cursor is called the Auri Cursor.

Where Auri does something differently from NVDA, or has not got an NVDA feature yet, this guide says so.

<a id="X11AndWayland"></a>

## Desktops: X11 and Wayland

Auri runs in X11 sessions and in Wayland sessions. Focus, text and web pages are read the same way in both. Some things are different in a Wayland session:

* In a Wayland session no program may see the keys typed into another one. Auri's keyboard commands therefore need Auri's key helper, `auri-inputd`, a small system service that you install once (see [The Key Helper for Wayland](installation.md#KeyHelper)). Without it, Auri still reads what has the focus, but its keys do not work.
* Copying to the clipboard needs the program `wl-copy`, from the package wl-clipboard.
* Commands that use the mouse pointer, mouse tracking, the screen curtain and the visual highlight work only in an X11 session.
* Windows of programs that give nothing to the accessibility bus, such as some games and media players, are followed by their titles only in an X11 session.

<a id="Languages"></a>

## Languages

Auri speaks its own words in English or Turkish: its messages, the names of roles and states, the names of keys and characters, and the words of its menu and windows. You choose the language with the setting [Auri language](settings.md#general.language) in the General settings. The Turkish words are those of NVDA's Turkish translation, so a Turkish user of NVDA hears the words they already know.

What applications show, such as the names of buttons and the text of documents, is read as it is and never translated.

The language Auri speaks in is a separate choice: the speech settings [Voice](settings.md#speech.voice) and [Language](settings.md#speech.language) decide it. When you switch Auri to Turkish, choose a Turkish voice or set the speech language to `tr` as well. The output of Auri's command line programs is in English only.
