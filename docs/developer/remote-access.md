# Remote Access

This page covers controlling another computer and being controlled: the crate
`crates/auri-remote`, the task in `crates/auri/src/remote.rs` that keeps a
session, and what the state owner and the keyboard do for it. How it is used
is in the [user guide](../user-guide/en/remote-access.md#RemoteAccess).

Auri speaks version 2 of the protocol of NVDA's Remote Access, so the other
computer can run NVDA or Auri. A protocol of Auri's own would have had nobody
to talk to. The implementation is new; NVDA's code and sounds were not
copied, because NVDA's licence is GPL-2 and Auri's is GPL-3.0-or-later.

Two words are used throughout the code. The *leader* is the computer that
controls, `master` on the wire. The *follower* is the one being controlled,
`slave` on the wire.

## How a session works

Both computers connect to a relay server and join a channel by giving its
key. After that the server passes everything one client sends to all others
in the channel and adds the sender's number as `origin`.

The wire is TLS over TCP, port 6837 by default, with one JSON object to a
line. The field `type` names the kind of message. The follower sends what its
screen reader says and the sounds it plays; the leader sends keys.

## The crate

`auri-remote` knows nothing about the rest of Auri and can be tested without
a screen.

| Module | What it does |
|---|---|
| `protocol.rs` | message kinds, roles, addresses, `nvdaremote://` links, keys for a channel |
| `message.rs` | writes messages as lines, and reads lines into `Incoming` |
| `lines.rs` | reads a stream line by line with a length limit |
| `speech.rs` | NVDA's speech sequences to parts with a language, and back |
| `keys.rs` | evdev codes to Windows keys, and back |
| `braille.rs` | braille keys, named by NVDA's scripts |
| `session.rs` | decides what a leader or follower does with each message |
| `tls.rs` | checks certificates, and makes the one of a hosted server |
| `client.rs` | keeps a connection, and connects again when it is lost |
| `relay.rs`, `relay_guard.rs` | the server Auri can host |

`Session` is a state machine. It takes an `Incoming` message or a local event
and returns a list of `Action` values: say this, type this key, send this
line, close. It does nothing itself. Put a new decision there and not in the
task, so that a unit test can reach it.

A message with an unknown `type` becomes `Incoming::Other` and is ignored,
since NVDA adds kinds from time to time.

## The parts of Auri

The task in `remote.rs` (`Manager`) runs beside the state owner. It holds the
connection, the relay if one is hosted, and the `Session`, and it carries out
the actions (`remote_act.rs`). `remote_commands.rs` answers the user's
commands, `remote_store.rs` keeps what is remembered between runs, and
`configure_remote.rs` answers the Connect dialog and the settings.

The state owner sends the task a `RemoteRequest` (a command, a key, braille)
and receives a `RemoteOutput` (say this, play this, open this window). What
the other computer says therefore passes through the state owner and appears
in the output log like all other speech.

The other computer must not be able to occupy Auri. Three limits serve that:

- `RemoteOutput` goes through a channel of 128 places (`REMOTE_OUTPUTS`).
  What another computer causes may fill three quarters of it, and its speech
  32 places. Beyond that it is dropped.
- What Auri itself has to tell, such as "Controlling local computer", is
  never dropped. It waits in `Outputs` until there is room, in order.
- One message is spoken up to 10,000 characters, and spelled up to 1,000.

When you add an output, choose `own` or `peer` in `remote_act.rs` by who
caused it. A state the user must know about is always `own`, even when a
message from the other side triggered it (`connection_state`).

## Being controlled

While at least one leader is in the channel, `forward` installs a mirror in
the speech queue and one for sounds. Everything Auri says is sent as a speech
sequence, in parts with their languages (`LangChangeCommand`), after a
`cancel` where Auri interrupts itself. The sounds for browse mode and focus
mode are sent as the names of NVDA's own files, which the other side has;
other sounds are sent as beeps.

Keys that arrive are typed through the keyboard backend (`remote_type`): with
XTEST on X11, on the key helper's virtual keyboard on Wayland. Auri's own key
handling sees them like any other key. That is how a leader uses the
follower's Auri commands, and no second path for commands exists.

`Session` remembers which keys it pressed (`typed`) and releases them when
the last leader leaves or the connection is lost. Without this a lost
connection could leave Control held down.

## Controlling

"Switch control" sends the keyboard to the other computer. The backend then
holds the whole keyboard and reports every key, pressed and released, as
`InputEvent::RemoteKey` with its evdev code. The Auri key goes to the other
side too, since the user wants the commands of the screen reader there. Only
the two commands in `REMOTE_LOCAL_COMMANDS` still run here: switching back,
and sending Control+Alt+Delete.

If the keyboard cannot be held, Auri says so and switches back. It must not
say "Controlling remote computer" while keys still reach local windows.

The keyboard comes home at once when the last follower leaves, when the
connection is lost, or when the emergency chord is pressed. NVDA keeps
sending keys into the empty session. Auri differs on purpose: a user who
cannot see would have a keyboard that does nothing and no way to find out.

A release is sent only for a key whose press was sent, and with the same code
as the press, even if Num Lock or the layout changed in between.

## Naming keys

NVDA names a key as the Windows keyboard hook does: a virtual-key code, a
scan code and an extended flag. Linux names it by position, as an evdev code.
The tables in `keys.rs` translate.

For most keys the position decides everything. Letters and digits are
different, since Windows takes their virtual-key code from the layout. When
sending, Auri asks what the key types on its first level in the layout in use
and sends that letter. When receiving, it types the key that produces that
letter here. The layout is asked for at every key press, because the user may
have switched it a moment ago.

Two keys that Windows sends are typed as nothing: "no key", which NVDA sends
so that a modifier alone has no effect, and the left Control that Windows
reports along with AltGr. With that Control held, the next letter would be a
shortcut.

## Braille

The leader tells the follower the name and size of its display. The follower
writes for the smallest display of all its leaders, and for its own display
if it has one, in a single row, and sends the cells. The state owner's side
is `crates/auri-core/src/braille_remote.rs`.

Keys of the leader's display travel with the name of an NVDA script.
`SCRIPTS` in `braille.rs` pairs Auri's commands with those names, so a
display works in both directions between Auri and NVDA. A command without a
counterpart is sent under a name only another Auri understands. When you add
a braille command that NVDA also has, add its pair to this table.

While the leader controls the other computer, its display shows the other
computer's cells. A message of Auri's own is shown over them until it times
out, and the panning keys stay local for that time.

## Certificates

`tls.rs` checks a server's certificate against the system's authorities. When
that fails, the connection ends, Auri opens a window with the SHA-256
fingerprint, and the user decides. A yes stores the fingerprint for that
address and connects again. The same certificate is then accepted without a
question; a different one leads to a new question.

A link may contain `insecure=true`, which NVDA writes into links to a server
hosted on somebody's computer. Then no certificate is checked. This is NVDA's
behaviour and is kept, because such a server has a certificate that nobody
signed. Encryption without a check does not protect against somebody in the
middle of the connection.

## Hosting a server

"Host locally" starts `Relay` on every IPv4 and IPv6 address of the computer,
and Auri joins it over the loopback address. Its certificate is made once and
kept. The channel's key is the server's only password, and a generated one is
seven digits long as in NVDA, which could be guessed if tries were free.
`relay_guard.rs` prevents that:

- Three tries from one place are answered at once. After that the wait
  doubles with each try, from one second to one minute.
- Tries from all places together are answered at most once a second after a
  run of ten.
- The wait comes before the key is looked at, so a right key is not answered
  sooner than a wrong one.
- A try that would have to wait longer than ten seconds is closed and not
  counted. Otherwise an attacker could fill the queue and lock out the
  computer that has the key.
- A place is an IPv4 address or the first 64 bits of an IPv6 address.
- After ten wrong keys Auri tells the user, at most every ten minutes.

A client has to join within 30 seconds. Before it has joined, a line may be
64 KiB long; after that 10 MB, since a clipboard can be large. A client that
does not read is closed once two of the longest lines wait for it. Kinds that
only the server may send are not passed on when a client sends them.

## What is stored

`remote_store.rs` writes to `remote/` in Auri's state directory: the last
connection with its key, the trusted fingerprints, the messages of the day
already heard, and the hosted server's certificate and private key. The file
with the session key (`remote.json`) and the private key are readable by
their owner only. In safe mode nothing is stored.

The key of a session lets anybody in who has it. `--remote-link-file`
therefore takes the name of a file, or `-` for standard input, and refuses a
link given in its place, because every user of a computer can read the
command lines of its processes. For the same reason, never write a key or a
link to the log.

## Limits

- A follower running Auri cannot be sent Control+Alt+Delete. On Windows it is
  a special call to the system, and Linux has no counterpart.
- The message of the day of a server is spoken and not shown in a window.
- On the login screen and in secure mode there is no Remote Access.
- A session goes on while the screen is locked. What a leader can do then is
  what the local user can do (see [Security](security.md#remote-access)).

## Tests

The unit tests in `auri-remote` cover messages, speech sequences, the key
tables in both directions and the session (`session_tests.rs`).
`crates/auri-remote/tests/relay.rs` runs the relay and clients over TLS on the
loopback address, including wrong keys, a client that does not read, and tries
from many places. `braille_remote.rs` in the tests of `auri-core` covers
braille in both roles.

`e2e/harness/remote_peer.py` plays a server with an NVDA in the channel, as
leader or follower, with or without a braille display. The scenarios are in
`e2e/scenarios/remote.sh`, and those named `wl_remote*` run with the key
helper.

To try Auri against another program, use the example
`crates/auri-remote/examples/remote_probe.rs`. It connects to a server and
prints every event, or hosts a relay.
