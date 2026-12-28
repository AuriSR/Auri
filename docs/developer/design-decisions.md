# Design decisions

This page collects the decisions that shape the whole program, each with the
alternatives that were tried or considered. The pages about each part explain
the smaller ones. Read the entry before you propose to undo a decision: the
reason may still hold.

## Processes and threads

### The interface is a program of its own

Auri's menu and settings are shown by `auri-ui`, which Auri reads like any
other application. In one process, a toolkit that waits for an answer from the
accessibility bus would wait for the screen reader, which waits for the
toolkit. Two processes cannot do that to each other, and an interface that
crashes takes no speech with it.

### One task owns the state

Everything the user is on and has heard belongs to one task, without locks.
Handlers read first and commit afterwards, so newer focus can drop an older
handler anywhere before its commit. A pool of tasks that share the state was
rejected: the order in which things are said would depend on which task runs
first, and such faults appear once a week and never in a test.

### Synthesizer libraries run in a process for each message

A library that is speaking cannot always be stopped, and one that crashes
takes its process with it. A process that speaks one message is killed when
the user presses a key. Starting the next one ahead makes this no slower than
a library in Auri.

### `unsafe` is forbidden, and C lives in helpers

A memory fault in a screen reader is silence. What can only be done with a C
library or from inside another program is a small program of its own.

## Reading the screen

### AT-SPI directly, with nothing cached between events

Auri speaks D-Bus to the applications itself and depends on crates only for
the types. What it learned about an object is trusted for the job at hand and
no longer. Toolkits forget to report changes, and a cache then says what was
true a minute ago, which is worse than asking again. The exceptions are the
position on a page and the copy of a page in Chromium, where asking is so slow
that a page of links would take minutes; see
[browse mode](browse-mode.md).

### What is said is computed, not collected

`auri_rules::present` takes a snapshot and gives fragments: a name, a role, a
state. It asks nothing and remembers nothing. Speech and braille are two ways
to write the same fragments, so they cannot disagree, and every rule can be
tested with a line of code.

### Oddities of applications are in modules with names

Where a toolkit or an application does something wrong or unusual, the code
that deals with it is in a module that says so, not an `if` in the general
path. A system of rules in data files was considered. The oddities have too
little in common: nearly each needs code.

### NVDA is the model

Reading order, wording, keys and settings follow NVDA. This is not for lack of
other ideas. A person who has used one screen reader for ten years should not
have to learn another one, and NVDA's choices have been tried by more users
than Auri will ever have. Its symbol tables, character descriptions and
several of its tests are used directly.

## Keys

### X11 and a helper for Wayland

On X11, Auri grabs its keys from the server. A Wayland compositor gives no
program that right, and the interfaces some compositors have for screen
readers are open to Orca only. Auri therefore has a helper, `auri-inputd`,
that takes the keyboards from the kernel. It is powerful, so it runs as its
own user with nothing but the devices, decides nothing about what a key means,
keeps no record, serves only the person at the screen, and lets go of the
keyboards when Auri is late, when it ends, or when both Shift keys and Escape
are pressed. It is a package of its own and never enabled without asking.

### The keymap is on the key thread

Whether a key is Auri's is decided from a copy of the key map on the thread
that sees the keys. Asking the state owner would make every key of every
application wait for it.

## Speech and sound

### Auri owns the queue

Auri sends the speech server one utterance at a time and decides itself what
is next, what is dropped and what is repeated. Speech Dispatcher has
priorities of its own, but no way to say "this replaces the last report of the
focus".

### Speech without a speech server

If no speech server answers, Auri speaks with eSpeak NG itself. The moment in
which speech fails is the moment in which the user can do least about it.

### Eloquence is translated, and its languages are built

Many screen reader users want Eloquence for its speed and clarity, and no free
library of it could be linked or relied on to be there. The engine in Rust needs
no library, cannot corrupt memory, and speaks Turkish, which Eloquence never
did. The languages stay out of the repository, because they are not ours.

### Sounds have words

Every sound of Auri's has words that are said when the audio output is gone. A
change between browse mode and focus mode that nobody hears leaves the user
typing letters into a page that takes them for commands.

## Files and words

### A file holds only what the user changed

The configuration is TOML and contains no defaults, so an update can improve a
default. A value that is wrong costs that setting only. A file that cannot be
read at all is set aside and never deleted.

### English is in the code, the other languages in files

Each sentence is a function in `auri-i18n`, so the compiler finds a missing
argument. Its English text stands in the function, and is what the other
languages are looked up by. They are gettext files in `po/`, because
translators have programs for these, and because someone who speaks a language
rarely writes Rust. Until version 1.2.0 every language was in the code. That
was safe, but nobody but the authors could have added one.

The program does not use the gettext library. That one looks files up on the
disk, by the language of the C library, and says nothing when a translation
has lost a value. Auri has all languages built in, so the language can change
while it runs, and its tests check each text before it is released. A text
with a fault, or without a translation, is said in English.

### Translations by a machine are used, and marked

A screen reader in imperfect German helps someone who does not know English
more than one in English. So Auri ships what a language model translated, uses
NVDA's words wherever NVDA has the text, and notes above every text which of
the two it is. Translators see what still needs a reader.

### No translated piece is put into another

In Turkish the ending of a word depends on what it follows. A sentence made
from pieces is wrong in half of the languages, so each announcement is one
sentence with places for names and numbers.

## Other programs

### Updates come from GitHub's releases

NVDA asks a server of its own, which also counts its users. Auri has no server,
and the releases have all that is needed: the newest version, its files and
their checksums. The list of checksums is fetched rather than GitHub's API,
which allows an address sixty questions an hour; many people can share one.

### An update is a command

Everything an update does is `auri update` in a process of its own. A download
that hangs or an installation that fails cannot take the speech away, a window
can stop it by ending the process, and somebody without the windows can do the
same in a terminal.

### Only the project's own packages update themselves

A package of a distribution is that distribution's to update, and an Auri built
from the source is its builder's. So an Auri updates itself only if a file in
it says that it came from a release, and how.

### The control protocol is a socket of the user's

Programs reach Auri through a Unix socket in the runtime directory, with JSON
lines. There is no network listener and no D-Bus interface: a socket's rights
are the file system's, and the tiers in [the control
protocol](control-protocol.md) limit what a program may do beyond that.

### Add-ons are programs

An add-on is a program Auri starts and talks to, with permissions the user
sees before it is installed. Code loaded into Auri could block or crash it, a
script language would bring a runtime, and a sandboxed runtime would keep
add-ons from doing most of what they exist for.

### Remote Access speaks NVDA's protocol

A protocol of Auri's own could have been simpler. It would also have connected
Auri only with Auri, and the person who helps you probably has Windows.

### Windows programs through a host in the prefix

Programs written for NVDA talk to it through a library and look for its
window. A host inside the Wine prefix answers them in NVDA's place and reads
the windows as NVDA does. Wine's own AT-SPI support is not there yet, and a
program that asks for NVDA would not use it.

### Java programs through an agent of Auri's

The Java access bridge for ATK is not maintained, is missing from many
distributions, and crashes new versions of Java. Auri gives running programs
an agent that reads Java's accessibility interface directly. The user has
nothing to install or switch on.

### Auri Agent works from what Auri reads

The language model gets a window as the list of objects Auri reads there, and
names an object by its number. Pictures are for windows that tell a screen
reader nothing, and have a setting of their own that is off. An agent that
works from pictures alone pays for one at every step, and small models click
beside what they mean. The agent is off until the user turns it on. Before
that, nothing is sent anywhere.

## The project

### GPL, version 3 or later

Auri uses tables, texts and tests of NVDA, which is under the GPL, version 2
or later. A screen reader that somebody could close is also not what the
project is for.

### No Flatpak and no Snap

Both put a program into a sandbox. A screen reader reads all windows, takes
keys from all programs and starts helpers in other programs' processes. A
sandbox with holes for all of that is no sandbox, and the parts that find Wine
prefixes and Java programs still would not work.
