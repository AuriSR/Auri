# Getting started

This page takes you from a clone to an Auri that you built, running in your
session.

## What you need

- Rust 1.92 or newer. `rust-version` in `Cargo.toml` is the oldest that works.
- A C compiler, `pkg-config`, and the development files of GTK 4.14 or newer,
  ALSA and libxkbcommon.
- The development files of eSpeak NG, for the program that speaks with its
  library. Without them the build goes on with a warning, and Auri uses the
  `espeak-ng` command instead, which cannot say how far a text has been
  spoken.

On Debian 13 and Ubuntu 24.04 or newer:

```sh
sudo apt install build-essential pkg-config libgtk-4-dev libasound2-dev \
  libxkbcommon-dev libespeak-ng-dev
```

On Fedora:

```sh
sudo dnf install gcc pkgconf-pkg-config gtk4-devel alsa-lib-devel \
  libxkbcommon-devel espeak-ng-devel
```

On Arch Linux:

```sh
sudo pacman -S --needed base-devel gtk4 alsa-lib libxkbcommon espeak-ng
```

Three parts are built by scripts of their own, and Auri runs without them.
Eloquence's languages need Python 3.12, a C compiler and, the first time, the
network: the source they are made from is fetched. The host for Windows
programs needs Wine's `widl` and MinGW for 64 and 32 bits. The agent for Java
programs needs a JDK, version 8 or newer.

At run time Auri needs `at-spi2-core` and either Speech Dispatcher or eSpeak
NG. BRLTTY, `tesseract`, Wine and Java are used where they are there.

## Build and run

```sh
cargo build --release
eloquence/build.sh # optional: the synthesizer Eloquence
wine/build.sh      # optional: Windows programs
java/build.sh      # optional: Java programs
target/release/auri
```

If another screen reader is running, stop it first, or two voices speak at
once. `Insert+Q`, then Enter, quits Auri. To hear one sentence without starting the screen
reader:

```sh
target/release/auri speech-test
```

An Auri started from `target/` finds Eloquence's languages, the Wine host and
the Java agent in `target/eloquence`, `target/wine` and `target/java`, and
`auri-ui` beside itself. It shares the
configuration of an installed Auri, in `~/.config/auri`. Give it a file of its
own when you try something out:

```sh
target/release/auri --config /tmp/try/config.toml
```

An Auri that is started takes the place of the one that runs. You can go back
to the installed one by starting it.

A Wayland session needs the key helper for Auri's commands to work. From a
checkout:

```sh
sudo scripts/install-auri-inputd.sh
```

> The helper takes hold of your keyboards. If they ever stop answering, hold
> both Shift keys and press Escape: it lets go of them at once.

## Work without disturbing your own session

A second screen reader on the desktop you are working on is hard to listen
to. Three ways around it:

- `target/release/auri --speech recording --transcript /tmp/said.txt` says
  nothing and writes what it would have said.
- `e2e/harness/session.sh --wm -- COMMAND` runs a command in a session of its
  own: another X server, another bus, another home. Nothing in it can reach
  your desktop. This is what the scenarios run in.
- The [control protocol](control-protocol.md) lets you run a command and read
  what Auri said to it: `auri command run read.focus`.

## Look inside

`--log-level debug` writes to standard error what Auri does with each event.
`--log-level trace` adds every signal. Neither contains the text of protected
fields. `--stats-file FILE` writes counts and latencies as Auri ends, see
[performance](performance.md).

## Environment variables

These are for development and tests. Settings that users need are in the
configuration file.

| Variable | What it does |
|---|---|
| `AURI_CONTROL_SOCKET` | the control socket's path |
| `AURI_UI` | the program to start as the interface |
| `AURI_SESSION_TYPE` | `x11` or `wayland`, where Auri finds it out wrongly |
| `AURI_INPUTD_SOCKET` | the key helper's socket |
| `AURI_BRAILLE` | `off`: no braille display is looked for |
| `AURI_WINE`, `AURI_WINE_DIR` | `off`: Wine is left alone; where the host's programs are |
| `AURI_JAVA`, `AURI_JAVA_AGENT` | `off`: Java programs are left alone, `started`: only those started with the agent are read; the agent's path |
| `AURI_ESPEAK_OUTPUT` | a file that gets the sound instead of the audio output |
| `AURI_ELOQUENCE_DATA` | the folder of Eloquence's languages |
| `AURI_AGENT_KEYRING` | `off`: Auri Agent keeps no key in the keyring |
| `AURI_PAGE_COPY`, `AURI_PAGE_CHECK` | `1`: work on [the copy of a page](browse-mode.md) |
| `AURI_WRITE_GUIDE`, `AURI_WRITE_TABLES` | `1`: tests write their expected files anew, see [testing](testing.md#tests-that-keep-a-file) |
