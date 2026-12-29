# Control protocol

This page covers the Unix socket through which other programs reach a running
Auri: the messages, who is allowed what, how a client waits for Auri to be
done, and the `auri` subcommands, which are clients of the same socket. All
subcommands are listed in the
[user guide](../user-guide/en/command-line.md#CommandLineSubcommands).

The command line, Auri's own windows (see
[User interface](user-interface.md#talking-to-auri)) and users' programs speak
the same protocol. They differ in the tier each is granted.

## Where the code is

`crates/auri-protocol` holds the types of every message, the methods with
their tiers, the error codes, and a small blocking client. It depends on no
other crate of Auri, so a client can use it without the screen reader.

`crates/auri-control` is the server. It knows nothing about accessibility and
reaches the rest of Auri through four things it is given at the start:

- a `CoreLink`, which sends a `CoreRequest` to the state owner;
- an `OutputView`, which reads the output log;
- a `Configurator`, which answers the methods that change settings
  (`crates/auri/src/configure.rs` implements it);
- an `Interface`, which says whether a process is Auri's own interface.

The state owner's side is `crates/auri-core/src/control.rs`, the command line
`crates/auri/src/cli.rs`.

## The socket

The socket is `auri/control.sock` in `$XDG_RUNTIME_DIR`.
`AURI_CONTROL_SOCKET` names another path, for tests and for a second
instance. Without a runtime directory there is no socket, and Auri works
without one.

The server creates the directory with mode 0700 and refuses to use one that
belongs to another user. The socket has mode 0600, and each connection's user
is checked again with the peer credentials the kernel reports. A socket file
left by a crash is replaced only after nobody answers on it; a file of any
other kind at that path is never touched.

There must be no network listener. A loopback port could be reached by every
user of the machine and by pages in a browser.

## Messages

Messages are JSON-RPC 2.0, one message to a line, in both directions. Within
a protocol version (`PROTOCOL`, now `"1"`) changes only add: new methods, new
optional fields, new values. A client must ignore fields it does not know,
and the types in `auri-protocol` give every added field a default, so that a
new client also works with an older Auri.

The first message must be `hello`:

```json
{"jsonrpc":"2.0","id":1,"method":"hello","params":{"protocol":"1","client":{"name":"my-script"},"want":["observe"]}}
```

The answer names the version of Auri, the session, the tiers granted and the
capabilities. Being granted less than was asked is not an error, so look at
`granted`. A connection that says no `hello` within ten seconds is closed.

An error carries a JSON-RPC code, a sentence for people, and a stable name in
`data.kind` (`ErrorKind`), which is what programs should compare. A `denied`
error also names the missing tier in `data.tier`.

## Tiers

Every method and every command needs a tier (`Tier`). Each includes the ones
before it.

| Tier | Who gets it | What it opens |
|---|---|---|
| `basic` | every program of the user | status, the list of commands, the commands that open Auri's windows or stop it, `addons.open`, `addons.rescan` |
| `observe` | with `--automation observe` or `control` | the output log, `wait.settled`, `barrier` |
| `control` | with `--automation control` | running every other command, commands of add-ons included |
| `configure` | only the interface Auri started | settings, keys, profiles, dictionaries, add-ons, the icons in the system tray, and the contents of Auri's windows |

The table `METHODS` in `auri-protocol` is the only place where a method gets
its tier, and a method missing from it does not exist for the server.
`command.run` itself is `basic`; what it needs beyond that is the tier of the
command it is asked to run. That tier is in the command's row of the command
table: `command(...)` makes one that needs `control`, `lifecycle(...)` one
that `basic` may run.

### Consent

The user consents when Auri starts, by choosing `--automation observe` or
`--automation control`; the default is `off`. Auri says at each start that
programs may listen or control, and no key press cuts that sentence short, so
that whoever sits at the computer hears it. The level cannot be changed while
Auri runs. `automation.enable` and `automation.disable` exist and always
refuse, with a message that says how to do it, because a program that could
turn automation on would need no permission from anyone.

`session.elevate` asks for a higher tier in a running session. It grants only
what the level chosen at start allows.

### The interface process

`configure` does not depend on `--automation`. When a connection is accepted,
the server asks `Interface` whether the peer's process is one that this Auri
started. `is_ours` in `crates/auri/src/interface.rs` compares the process
number and the time the kernel says the process began, since a number may be
given again to another program. The answer is fixed for the life of the
connection and is not asked for again in `hello` or `session.elevate`,
because by then the number may belong to another process. A token passed to
the interface in its environment would not do: any program of the same user
can read it there.

## Keeping the state owner free

A client must not be able to make Auri slow for its user. Several rules serve
that, and a new method has to keep them.

- Reading the output log goes through `OutputView` and takes only the log's
  own lock. The state owner is not involved.
- Everything else goes to the state owner through a bounded channel of 64
  requests (`CONTROL_REQUESTS` in `run.rs`). When it is full the client is
  told `busy` at once.
- The state owner takes the user's keys before requests from programs, and
  after each request it gives everything else a turn before the next one
  (`programs_wait` in `core_run.rs`). Without that turn a client sending
  without pause would keep events from applications waiting for ever.
- A status request that the state owner does not answer within a second is
  answered anyway, with `"responsive": false`. That is how `auri status` can
  report a hang.

The server's own limits are constants at the top of
`crates/auri-control/src/server.rs`:

| Limit | Value |
|---|---|
| Connections at once | 32; the next is told `busy` and closed |
| Requests of a session | 200 a second, with a burst of 200; more are delayed |
| Length of a line, either way | 128 KiB (`MAX_LINE`) |
| Messages in a row that are not requests | 8, then the connection is closed |
| Entries in one page of output | 200 unless asked, at most 1,000 |
| Waiting for new output in one request | at most 30 seconds |

A request that is too long is answered with `too-large` and the connection is
closed. An answer that would be too long becomes a `too-large` error; lists
that can grow, such as output and the elements of a page, are cut to what
fits and marked `more` (`server_page.rs`).

## Running a command

`command.run` takes the command's `id` and a `repeat` from 1 to 9, as if its
key were pressed that many times quickly. Only `auri.quit` and `auri.restart` are
different: they are done at once, whatever has the focus, and `auri.quit` does
not open the window that its key opens. In secure mode `auri.restart` is refused
with `unavailable`. The answer comes when the command
has returned, and `output` spans the sequence numbers of what it presented:

```json
{"jsonrpc":"2.0","id":2,"result":{"output":{"first":41,"last":42}}}
```

What an application reports afterwards, such as the focus moving because a
button was pressed, is not in that range; use `wait.settled` for it.

Auri's log records the session, the client's name and the command's
identifier, never what the command made Auri say.

## Reading what Auri presented

`output.get` returns entries after a sequence number (`since`). Each has a
kind: `speech`, `skip` (something Auri decided not to say, with the reason),
`cue` (a sound) or `braille`. Without `kinds` only speech is returned. The
log keeps the last 2,000 entries, and `gap` is true when entries after
`since` have already gone.

With `wait_ms` the request waits until there is something new, so a client
follows the output with a loop of requests. The server pushes nothing,
because a client that reads slowly would then need a queue of its own in
Auri.

Speech entries have `untrusted` set, since a sentence may contain text that
an application or a web page chose. A client that hands it to a language model
or a shell has to treat it as data. The text of a password field is never in
the log (see [Security](security.md#protected-text)).

## Waiting for Auri

Two methods let a test wait without sleeping and hoping. `barrier` is answered
when Auri has handled every event that had arrived when the request was
reached.

`wait.settled` is answered when nothing is left to do and nothing has
happened for a quiet period (`quiet_ms`, 150 by default). Nothing left to do
means that no keys and no events are waiting, no timer for a window, a page
or a terminal is running, say all is not reading, and all speech has been
handed to the synthesizer. With `"speech": "finished"` it waits until the
speech has also been spoken to its end.

When the time is up (`timeout_ms`, 5 seconds by default) the answer is
`"settled": false` with `unmet`, which names the condition that failed and
explains it in a sentence. For `activity` the sentence names the application
whose events kept arriving. If you add a timer to the state owner that ends
in speech, add it to `unsettled` in `control.rs` as well; otherwise tests
will read the output too early, and only sometimes. At most 64 clients can
wait at once.

## The command line

`auri status`, `quit`, `restart`, `menu`, `settings`, `shortcuts`, `command`, `output`,
`wait` and `automation` are thin wrappers around one or two methods and hold
no logic of the screen reader. `auri addon` works on the installed files
itself and then asks a running Auri to look at them again (`addons.rescan`).
`auri config`, `java`, `wine`, `desktop` and `login-screen` work without a
running Auri.

| Exit code | Meaning |
|---|---|
| 0 | done |
| 1 | failed |
| 2 | wrong arguments |
| 8 | Auri is not running |
| 9 | the tier was denied |
| 10 | Auri did not settle, or did not answer, in time |
| 11 | the function is unavailable |

Text that came from applications is printed with its control characters
replaced (`plain` in `cli.rs`). A window title could otherwise send escape
sequences to the user's terminal.

## Writing a client

From a shell, use the subcommands:

```sh
auri run --automation control &
until auri status >/dev/null 2>&1; do sleep 0.1; done
auri wait settled --timeout 10s
auri command run read.focus
auri output --since 0 --json
```

From Rust, use `auri_protocol::Client`:

```rust
use auri_protocol::{method, socket_path, Client, Run, RunResult, Tier};

let path = socket_path().ok_or("no runtime directory")?;
let mut auri = Client::connect(&path, "my-client", &[Tier::Control])?;
if !auri.has(Tier::Control) {
    return Err("start Auri with --automation control".into());
}
let run = Run { id: "read.focus".into(), repeat: 1 };
let done: RunResult = auri.call(method::COMMAND_RUN, &run)?;
```

`call` gives up after five seconds. For a method that waits, use
`call_within` with a longer time than the one in the request.

In any other language, write one line for each request to the socket and read
one for each answer.

## Adding a method

1. Add its name to `method.rs` and its parameter and result types to
   `auri-protocol`, with a default for every field that can be left out.
2. Add the name and its tier to `METHODS`. Choose `configure` for anything
   that shows or changes the user's settings.
3. Answer it in the server. If only the state owner can, add a `CoreRequest`
   and handle it in `control.rs`; keep the handler short, because no key is
   handled while it runs.
4. Limit every list and every text it takes or returns.
5. If it needs parameters, add some to `good_params` in the test of tiers,
   which calls everything in `METHODS`.

## Tests

`crates/auri-control/tests/behavior/server.rs` checks the file modes, the
greeting, the limits, a flooding client, a state owner that does not answer,
and that arbitrary bytes never stop the server. `tiers.rs` beside it calls
every method below its tier and at it.

`e2e/harness/scenario_control.sh` runs the real program with each level of
automation against a GTK application and compares what the subcommands print
with `e2e/golden`. See [Testing](testing.md).
