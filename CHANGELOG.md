# Changes

What is different for people who use Auri, newest version first. Versions
follow [Semantic Versioning](https://semver.org/).

## Unreleased

- Security: another program on your computer could make Auri stop reading by
  sending one unusual message. It no longer can (RUSTSEC-2026-0724).
- Remote Access and Auri Agent agree on their encryption in a way that also
  withstands quantum computers, wherever the other side can do so too.
- Alt+Backspace in a terminal says the word it removed, as Control+Backspace
  does elsewhere. Control+Backspace in a password field says how many
  characters went.

## 1.0.0 - 2026-12-27

The first public version.

- Reads GTK 3, GTK 4 and Qt 6 applications, Chromium and Firefox, LibreOffice
  Writer, Calc and Impress, terminals and the programs in them, in X11 and
  Wayland sessions.
- Follows NVDA in its keys, menu, settings, browse mode, object navigation,
  review cursor, symbol levels, speech dictionaries, configuration profiles
  and speech and braille wording.
- Speaks with Speech Dispatcher, eSpeak NG or Eloquence; shows braille through
  BRLTTY; reads mathematics with MathCAT.
- Reads Windows programs under Wine and Java programs.
- NVDA Remote Access, add-ons, text recognition, Auri Agent and a control
  protocol.
- Its own words, windows and user guide in English and Turkish.
