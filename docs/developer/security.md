# Security

This page covers what Auri protects and against whom, the boundary at each
place where something outside talks to it, and what it does not defend
against. Read it before you change anything that listens, stores, logs or
runs a program.

A screen reader reads everything its user reads and sees the keys its user
presses. Two things follow. Whoever can command Auri can read the screen and
act as the user. And whatever Auri writes down may contain private content.

## Against whom

**Other users of the computer** are kept out by the operating system. The
control socket and the files with secrets are open to their owner only, and
where a port on the loopback address cannot be avoided, both sides have to
prove that they know a secret.

**Computers on the network** can reach Auri only when the user starts a
Remote Access session or hosts a server for one.

**Applications and web pages** choose the text that Auri reads, and may
choose it to deceive. That text must never become a command, a path, an
escape sequence or an instruction to a model.

**Programs of the same user** cannot be kept out. Without a sandbox they can
read the accessibility bus themselves, read the user's files and, on X11,
read and send keys. Auri only avoids being the easiest way: automation is
off, turning it on takes a decision when Auri is started, and Auri says so
aloud.

Auri refuses to run as root. `unsafe` Rust is forbidden in every crate, and
code in C runs in other processes (see
[Architecture](architecture.md#where-unsafe-code-lives)).

## Protected text

The text of a password field must not be spoken, shown in braille, logged,
copied or sent anywhere. The rules are applied where text enters the core, so
that nothing behind that point can leak what it never had.

- A snapshot carries a `Protection`. A field with a password role is
  `Protected`, and no text query is made for its content when it gets focus.
  On the accessibility bus every other editable object is `Possible`, because
  some toolkits show password fields with an ordinary role.
- `auri_text::classify` looks at the text that was read. A field of one line
  that holds only mask characters is treated as a password field, whatever
  its role. The judgment is made again at each reading, since a field may
  start or stop hiding its content.
- What the user types there is spoken as "star".

Text in change events needs special care. Toolkits put the inserted or
removed text into them, and Qt 6 puts the real password there while its text
interface returns bullets. Auri needs short changes all the same: a deleted
character can no longer be read from the object. `ChangedText` therefore
carries at most 64 characters, its `Debug` output hides them, and
`text_edits.rs` checks that the field hides nothing before it uses them. If
you take text from an event, you must do the same.

A password shown in an ordinary field as ordinary text cannot be recognized.
No assistive technology can know that it is one.

## The lock screen

While the screen is locked, only the programs that draw the lock screen are
read. This is enforced in the provider: every call to another application
fails as if it were gone. The Wine and Java providers refuse all questions
for that time. In the core, `safe_while_locked` lists the commands that still
run, and add-ons and the agent are told nothing.

If you add a command, leave it out of that list unless it reads only what is
on the lock screen itself. If you add another way to read, put it behind
`Provider`, so that it stops with everything else.

Whether the session is locked is learned from screen savers and logind.
Until one of them answers, it counts as unlocked. The opposite choice would
leave a user without speech whenever a desktop has no such service.

Programs that ask Auri to say something, through Orca's service or NVDA's
client library under Wine, are heard on the lock screen too. NVDA does the
same.

## The login screen

There Auri runs in secure mode. It reads settings that an administrator
installed, saves nothing, and does without Remote Access, add-ons and the
agent. Programs get only the `basic` tier. `secure.rs` in the core lists the
commands that are unavailable, `login_screen::refused_method` the requests
that are refused.

`auri login-screen enable` runs as the administrator. It refuses a copy of
Auri that anybody else could replace, or that lies in a directory somebody
else can write to, since the program on the login screen hears every
password typed there.

GDM's login screen can show the password that is typed. Its field then has the
same role as the field for the user name, and nothing that the object says
tells them apart. So every field of a GNOME login screen is hidden, the one
for the user name too. `hidden_fields.rs` in `auri-atspi` enforces it for
every question: no text of a field is asked for, and the text that a report of
typing brings along is dropped. The rest of Auri sees a protected field. If
you add a call that returns text, it is covered as long as it goes through
`Caller`.

The unit that starts Auri on GDM's login screen lies in `/etc/systemd/user`,
which every user's service manager reads. It does nothing in a user's own
session. Only GDM's session target wants it, it refuses to be started by hand,
and Auri ends when logind says that somebody signed in to its session. While
another session is in front, Auri says nothing.

## The control socket

The socket lives in a directory with mode 0700, has mode 0600 itself, and the
kernel's word about the peer's user is checked for each connection. What a
session may do depends on its tier. Reading the output is refused without
`--automation`, because reading what a screen reader says is reading the
screen. Settings can be changed only by the interface process that Auri
itself started. See [Control protocol](control-protocol.md#tiers).

Text that came from an application is marked `untrusted` in the output, and
the command line removes control characters before it prints it.

## The accessibility bus

Every program of the user can read every accessible application through the
bus and act in it. This is how the platform works, and Auri can neither
change nor hide it.

What Auri does have to guard against is a bad answer. An application may
return a tree without an end, a parent that is its own child, or nothing at
all. Calls have deadlines and walks have limits (see
[Accessibility bus](accessibility-bus.md#deadlines-and-hung-applications)).
Give every new loop over objects a bound.

## The key helper

`auri-inputd` can read every keyboard of the seat, and types and clicks for
Auri, so it is a separate program with one task. It does not run as root but
as a user of its own, and its systemd unit takes away the network, the home
directories, all capabilities and the privileged system calls. Of the devices
it is given the input devices and a node of its own for uinput, which nobody
else may open.

Any local user may connect to its socket. Whom it serves is decided by asking
the system and never the client: the caller's session must be an ordinary
one of that user (`class` is `user`), in front on the seat and not remote,
and polkit must allow it (`admission.rs`). A login screen is not served for
that reason, even though this leaves Auri without keys on GDM's login screen.

A program in a Flatpak or Snap sandbox is refused too. It runs as the user, in
the user's session, but was never given the keyboard. It is known by its
control group (`admission/sandbox.rs`). This also refuses a program started
from a terminal that is itself a snap.

The pointer goes with the keys: whoever is served may have both, and the
polkit action says so. It is moved and clicked only while the keyboards are
held for that client, and a button that is down is let go of with them.

It writes no key to its log, and no core file is made. It lets go of the
keyboards when its client is silent for two seconds, because a user whose
keyboard is dead cannot do anything about it. Details are in
[Keyboard input](keyboard-input.md#the-key-helper-for-wayland).

## Add-ons

An add-on is a program with all the rights of the user. Its permissions limit
what Auri tells it and does for it, and they are no sandbox. The question
before installing says so. What Auri does enforce: password fields, the lock
screen and sleep mode stay hidden from add-ons, some commands and settings
are closed to them, and a program is run only from directories that nobody
else can write to. See [Add-ons](add-ons.md#permissions).

Any program of the user may ask Auri to open an add-on file. That only leads
to a question to the user, whose default answer is No.

## Remote Access

Remote Access is off until it is enabled. A leader can type anything on the
follower's computer and hears everything Auri says there. The key of the
channel is the only thing that lets a computer in, so it is stored readable
by the owner only and refused on the command line.

A session does not end when the screen is locked. The leader can type the
password as somebody at the keyboard could, and hears only the lock screen.

The relay limits how fast keys can be tried. A certificate that no authority
signed is accepted only after the user has seen its fingerprint, or when the
link asks for no check. See
[Remote Access](remote-access.md#certificates).

## Wine and Java

Both bridges listen on a loopback port, which every user of the computer can
reach. Each side proves in the greeting that it knows the secret, without
sending it. The secret is in a file only the user can read. See
[Wine](wine.md#the-bridge).

Setting them up means running programs and writing files in places that
other programs control, and most of the care is there:

- Wine is started only as the `wine` beside a `wineserver` that is already
  running, and outside containers only when it belongs to root and nobody
  else can write to it.
- Files in a prefix are written without following links
  (`wine_prefix_files.rs`). A Windows program could otherwise plant a link and
  have Auri overwrite a file of the user.
- Prefixes whose server is more confined than Auri are left alone. Help from
  outside must not lead out of a sandbox.
- A Java process gets a signal only after checks that it is one and will
  catch it, and each program gets a secret of its own
  ([Java](java.md#into-a-running-program)).

What comes back over a bridge is data from a program that may be faulty or
hostile. Every length is checked before it is used.

## Auri Agent

The agent is off until it is enabled. What is in the window is then sent to
the provider the user chose. Text of password fields is never sent, nor
anything from behind a lock screen. A picture of the window shows whatever
the window shows, and is sent only if the user allowed pictures.

Text in a window may try to instruct the model. The instructions tell the
model to ignore it, but that cannot be relied on. The question before steps
that matter is the control that holds. See
[Auri Agent](agent.md#text-on-the-screen-is-not-an-instruction).

API keys are stored in the desktop's password store. They are sent to their
provider only, over HTTPS.

## Logs and files

Auri's log must never contain what is on the screen, what was typed or what
was said, at any log level. A user should be able to attach a log to a bug
report without reading it first. Log numbers, kinds, identifiers of commands
and process numbers. Titles of windows count as content, since they contain
file names and subjects of mail.

- Types that hold such text print a placeholder for `Debug`, as `ChangedText`
  and `Content` do. Give a new type of this sort the same.
- The libraries for D-Bus and X11 can log whole messages. `init_logging`
  keeps them at warnings whatever level is asked for.
- `--transcript` and `--stats-file` write to files the user names. The
  transcript does contain what was said; it exists for tests.
- The output log is kept in memory only.

Create a file that holds a secret with mode 0600 from the start, since a mode
changed afterwards leaves a moment in which others can read it. Write it under
another name and rename it, so that a half-written file is never read.

A picture of the screen is asked for only when the user has text recognized or
has allowed the agent pictures. On a login screen that can show the password,
GDM's, no text is recognized. In a Wayland session the desktop leaves it as
a file; `wayland_picture.rs` deletes that before it looks at the picture. What
the desktop was allowed holds for every program it cannot tell from Auri, so
the question is GNOME's to ask and not answered for the user.

Auri sends no telemetry. It connects to other computers for Remote Access and
for the agent, to a BRLTTY elsewhere when `BRLAPI_HOST` names one, and once a
day to GitHub to look for a newer version, unless the user turned that off.

## Updates

An update is a program that will read everything the user does, and part of it
is installed as root. See [updates](updates.md) for how it goes.

- Files come from the project's releases on GitHub, over HTTPS, wherever
  GitHub redirects to. The address is fixed in the program. `AURI_RELEASES`
  changes it for tests, to another `https` address or to this computer.
- Each file is compared with the checksum the release lists. That finds a
  damaged download. It does not defend against somebody who can publish
  releases of the project: whoever can change the files can change the list.
- `auri update as-root` runs as root after the password. It trusts nothing it
  is told but the checksums: it copies each file to a place of its own before
  it compares, refuses names that could be options or lead elsewhere, and
  gives them to the package manager as arguments, never as part of a command
  a shell reads.
- Nothing is installed unless the user chose it in a window or on the command
  line. The control method that starts the new Auri is for Auri's own
  interface only.

## Not defended against

- A program of the same user that reads the bus, the screen, the keys on X11
  or the user's files.
- An add-on the user installed that means harm.
- A program of the same user that shows a question for the password in Auri's
  name, or changes an Auri in the user's own folder before root runs it to
  update the key helper.
- A program that makes Auri speak in order to deceive. Orca's service on the
  session bus accepts a message from any program of the user, as Orca does.
- A secret that an application shows as ordinary text.
- A Remote Access partner or a server whose certificate is not checked.
- What a model provider does with what it receives.
- The screen curtain hides the screen from people in the room. It does not
  stop programs from taking a picture of it.

## When you change something

| Change | Look at |
|---|---|
| A new command | `safe_while_locked` in `lock.rs`, `secure.rs`, `NOT_FOR_ADDONS`, `NOT_FOR_THE_AGENT`, its tier |
| A new control method | its tier in `METHODS`, `login_screen::refused_method`, limits on size |
| A new way to read text | `classify`, `Protection`, the lock screen |
| A new event from an application | whether it carries text, and what its `Debug` prints |
| A new setting | whether an add-on may set it (`closed_setting`), whether it is for the login screen |
| A new listener or file | who can reach it, its mode, whether links are followed |
| Starting a program | where the path comes from, who can write there, which environment it gets |
| A new tool of the agent | whether the user must be asked, `fence` for text it returns |
