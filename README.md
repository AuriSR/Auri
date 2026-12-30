# Auri

Auri is a screen reader for Linux. It speaks what is on the screen, and shows
it on a braille display, for people who cannot see it or not well enough.

If you know NVDA, the free screen reader for Windows, you already know most of
Auri: the keys, the menu, the settings, browse mode and the words it says
follow NVDA's. It is written in Rust and is free software.

## Installing

One command installs Auri on Debian 13, Ubuntu 24.04, Fedora 40, openSUSE Leap
16, Arch Linux, or anything newer:

```sh
curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh
```

It installs Auri for you alone, in your home folder. It checks the download,
and asks before it installs the packages Auri needs with `sudo`. It finds out
whether you are in a Wayland or an X11 session. In a Wayland session it also
installs Auri's key helper, which Auri's keyboard commands need there, and
wl-clipboard: your password is asked for. Auri tells you when there is a newer version and installs it when you
say so. To remove Auri, end the command with `sh -s -- --uninstall` instead of
`sh`.

If Orca is running, turn it off with Super+Alt+S, then start Auri from the
applications menu or with the command `auri`. Insert+N opens the Auri menu,
where Help has the user guide. Insert+Q quits Auri, and Insert+Control+Q
restarts it.

Each [release](https://github.com/whoknowsla/Auri/releases) also has deb and
rpm packages, an Arch Linux package recipe and a plain archive, for x86_64 and
aarch64. The [installation page](docs/user-guide/en/installation.md) of the
user guide describes them all.

## What it does

- Reads applications made with GTK 3, GTK 4 and Qt 6, Chromium and Firefox,
  LibreOffice Writer, Calc and Impress, and terminals, in X11 and Wayland
  sessions.
- Reads web pages in browse mode, with a key for each kind of element, the
  elements list, find, and tables cell by cell. Reads mathematics, with
  MathCAT.
- Reads programs that fill the whole terminal, such as `htop`, `mc`, `nano`
  and `tmux`, and announces the tables that commands print cell by cell.
- Reviews the screen with the Auri Cursor and moves through objects, as NVDA
  does.
- Speaks with Speech Dispatcher, or with eSpeak NG or Eloquence itself, with
  NVDA's symbol levels, speech dictionaries and configuration profiles.
- Shows braille on any display BRLTTY knows, in contracted and computer
  braille, and takes braille input.
- Connects with NVDA Remote Access: help someone who uses NVDA or Auri, or let
  them help you.
- Reads Windows programs that speak through NVDA, under Wine, and Java
  programs such as the JetBrains IDEs, without anything to set up.
- Recognizes text in images and in windows that tell a screen reader nothing.
- Can be extended with add-ons, and run by scripts through a control protocol.
- Speaks 34 languages itself, from Arabic to Vietnamese, and reads any language
  your synthesizer has. Most of the translations still need a reader who speaks
  the language: [you can help](docs/developer/translating.md).

What it cannot do is listed on the guide's
[limitations page](docs/user-guide/en/limitations.md). The most important: in
a Wayland session, Auri's keys need the key helper, which has not had an
independent security review, and mouse tracking, the visual highlight and the
screen curtain work only on GNOME, KDE Plasma and sway.

## Documentation

- [User guide](docs/user-guide/en/SUMMARY.md)
  ([Türkçe](docs/user-guide/tr/SUMMARY.md)): installing, reading, the keys,
  every setting, and what to do when something does not work. Auri opens it
  from the Help menu of its own menu, and with F1 in its settings.
- [Developer guide](docs/developer/SUMMARY.md): how Auri is built, tested and
  changed.
- [Translating Auri](docs/developer/translating.md): how to improve Auri's words
  in your language, or add one, without programming.
- [Changes](CHANGELOG.md) in each version.

## Building

With Rust 1.92, a C compiler and the development files of GTK 4, ALSA,
libxkbcommon and eSpeak NG:

```sh
cargo build --release
target/release/auri
```

[Getting started](docs/developer/getting-started.md) names the packages for
each distribution and the two parts that are built separately, for Windows and
for Java programs.

## Helping

Reports from people who use Auri every day are the most useful thing the
project can get. [CONTRIBUTING.md](CONTRIBUTING.md) says what to put into one,
and how to change the code. Report faults that endanger someone's security as
[SECURITY.md](SECURITY.md) describes, not in public.

## License

Auri is free software under the [GNU General Public License](LICENSE), version
3 or later.

It stands on the work of others. The way it behaves, its symbol tables,
character descriptions, much of its wording in every language and several of
its tests come from [NVDA](https://www.nvaccess.org/), copyright NV Access
Limited and its contributors. What it does where Linux differs was often
learned from [Orca](https://orca.gnome.org/), and some of its words in other
languages are Orca's and those of
[iso-codes](https://salsa.debian.org/iso-codes-team/iso-codes). Mathematics is
read by [MathCAT](https://github.com/NSoiffer/MathCAT).
