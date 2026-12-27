# Windows programs under Wine

This page covers the C code in `wine/` and the `wine_*.rs` modules in
`crates/auri/src`. Together they do two jobs: programs written for NVDA speak
through Auri, and the controls of any Windows program are read as NVDA would
read them on Windows. What this gives the user is in the
[user guide](../user-guide/en/applications.md#Wine).

Wine does not connect Windows accessibility to AT-SPI. So Auri runs a program
of its own inside the Wine prefix, which talks to Auri over a local TCP
connection.

## The three binaries

`wine/build.sh` builds three programs, each for 64 and 32 bits, into
`target/wine`:

- **The host**, `auri-wine-host64.exe` and `auri-wine-host32.exe`. One host
  runs for each desktop of a prefix. It answers calls meant for NVDA, reads
  controls, and holds the connection to Auri. The main loop is in
  `wine/host.c`, the connection in `wine/link.c`, and reading starts in
  `wine/access.c`.
- **The hook library**, `auri-wine-hook64.dll` and `auri-wine-hook32.dll`.
  The host has Wine load it into the program in front, for the things only
  that process can see: menus, documents, most of UI Automation. It starts in
  `wine/hook.c`.
- **The client library**, `nvdaControllerClient64.dll` and
  `nvdaControllerClient32.dll`, built from `wine/client.c`. It has the
  functions and names of NVDA's own client library, for programs that expect
  one to be installed.

A 64-bit host serves programs of both widths. Wine cannot load a 64-bit
library into a 32-bit program, so the host starts `auri-wine-host32.exe
--hooks` as a helper that hooks those (`wine/access_hooks.c`).

The build needs MinGW-w64 for both widths, `widl`, and Wine's development
files for `iaccessible2.idl` (`WINE_IDL` names another place for them). `widl`
generates the RPC stubs from `wine/nvda_controller.idl`, which declares NVDA's
interfaces and one of Auri's own, `AuriMarks`.

Auri looks for these files in `AURI_WINE_DIR`, then in `../wine` beside its
own binary, which finds `target/wine` in a build tree, and then where packages
install them (`wine_discovery::programs`).

## Programs written for NVDA

Such a program calls NVDA through `nvdaControllerClient.dll`, over local RPC
at the endpoint `NvdaCtlr.<session>.<desktop>`. The host serves that endpoint
and passes each call on to Auri.

Speech libraries for games often check that a screen reader is running before
they use it. While a program of the user's runs, the host therefore keeps a
hidden window of class `wxWindowClassNR` titled "NVDA" and sets the system's
screen reader flag.

Three points about this side cost time to find out:

- The hidden window keeps Wine's desktop process alive, and with it the whole
  prefix. So the host makes itself a Wine system process, which does not
  count as a user of the prefix, and when no program of the user's is left it
  ends the window's thread and closes the desktop.
- NVDA tells a program about each mark in spoken SSML by calling back into
  the client during the call. Wine's RPC has no such callbacks. Auri's own
  client library fetches the marks with separate calls to the `AuriMarks`
  interface (`wine/host_marks.c`). A program that ships NVDA's library gets
  its speech but not its marks.
- Under Wine a call through NVDA's client library returns 0 even if nothing
  answered. Auri's library checks for the host's window first.

`wine_client.rs` copies the client library into the prefix's system
directories. It replaces and removes only files that are Auri's, which it
recognises by a string inside them (`OURS`). A program that ships its own copy
uses that one, because Windows looks in the program's directory first.

## The bridge

Wine gives Windows programs no Unix sockets, so the bridge is a TCP listener
on the loopback address at a random port (`wine::serve`). Its address is
written to `$XDG_RUNTIME_DIR/auri/wine/wine.json` with a random secret, in a
directory only the user can read. The file has a directory of its own because
`auri wine run` shows that directory to a game's container, and nothing else
of Auri's runtime files should come with it.

Any user of the computer can connect to the port, and someone else could
listen on it after Auri has stopped. So both sides prove that they know the
secret and neither sends it: each answers the other's random number with the
SHA-256 of its role, the secret and that number. A connection gets 3 seconds
for this, and at most 8 may be in the greeting at once. The Java bridge
reuses the same functions ([Java](java.md#the-bridge)).

After the greeting everything is a frame: one byte of kind, a 32-bit
little-endian length, and at most 64 KiB of payload. The kinds are listed in
the module comment of `wine.rs`. Speech and braille from the program become
`HostNews` messages to the state owner.

One kind, `W`, turns the connection into the reading link. From then on Auri
sends numbered questions (`R`), the host sends numbered answers (`r`) and
events (`E`). `link_pump.rs` matches answers to questions, for this link and
for Java's. The layout of questions, answers and events is documented at the
top of `wine/access.c`, except for event 18, a UI Automation notification.
The enum `Ask` in `wine_access.rs` must stay in step with the host's numbers.

## Finding prefixes

`wine_discovery.rs` looks once a second for the user's `wineserver`
processes. When one runs a program that is the user's rather than Wine's own
(`WINE_OWN`, `PROTON_OWN`), Auri starts its host in that prefix. What the
program asks before the host is up is lost; `auri wine setup` avoids that by
having Wine start the host with the prefix.

Starting the host means running a program chosen by what another process says
about itself, so the rules are strict:

- The `wine` that runs the host is the one beside the running `wineserver`,
  never the one the environment names in `WINELOADER`. Outside a container it
  must belong to root and be writable by nobody else. A Wine unpacked in the
  user's home is served only after `auri wine setup`.
- Only the variables in `PASSED_ON` reach the host: the display, the
  language, the synchronisation mode and a few more. `LD_PRELOAD`,
  `WINEDLLPATH` and the like never do.
- A host is not started for a server that is more confined than the host
  would be: one with its own network, process or IPC namespace, or with a
  seccomp filter (`wine_container::confined`). Otherwise a sandboxed program
  could have its own code run outside the sandbox.
- A program in a container can plant links in its prefix.
  `wine_prefix_files.rs` follows none. Use it for anything Auri reads or
  writes inside a prefix.

Steam runs Proton games in a mount namespace of its own. When that container
shows the prefix at the same path and is not otherwise confined,
`wine_container.rs` copies the host and the bridge's file into the prefix and
starts the host inside the container with `nsenter`. A container Auri may not
enter is left to `auri wine run %command%`, which the user puts in the game's
launch options: it shows the bridge's directory to the container and has
Proton start the host beside the game.

Nothing is started in a Proton prefix while `wineboot.exe` runs there,
because a host that starts too early can break the game.

## Setting up a prefix

`auri wine setup`, `unsetup`, `list` and `run` are in `wine_setup.rs`. The
"Wine prefixes" window (`crates/auri-ui/src/wine.rs`) runs the same commands
in a separate process.

Setup copies the host to `C:\Program Files\Auri`, registers it under
`RunServices`, and records the prefix (`wine_records.rs`). While Auri runs, it
keeps a copy of the bridge's file in `C:\ProgramData\Auri` of every recorded
prefix, for hosts that cannot see the runtime directory.

A Wine that opens a prefix made by another Wine converts it, which can break
the programs in it. So commands are run in a prefix only with its own Wine.
`wine_launchers.rs` finds that by reading the files of Bottles, Steam, Lutris
and Heroic. When the right Wine is unknown, setup stops with status 4 and
asks for `--loader`. When the prefix is in use by a server that would not be
reached, it stops with status 3, because two servers would write the same
registry. A Wine that a Flatpak's launcher names is run inside that Flatpak
(`wine_runner.rs`), since its path means nothing outside.

## Reading controls

`WineAccess` in `wine_access.rs` keeps the links and turns the host's events
into the same `AxEvent`s the accessibility bus produces. An object is a
`NodeId` whose application is `wine:<link>:<process>` and whose path is
`<window>.<item>`. `provider_mux.rs` implements the `Provider` trait and
sends each question to the bus or to the host by that prefix. The core does
not know that Wine exists.

When you add a method to `Provider`, add it to `Mux` in `provider_mux.rs` and
to `Sources` in `java_provider.rs`, which wraps `Mux`. Many methods of the
trait have a default body, so a forgotten one compiles, and then answers "not
offered" for every application, those on the bus included.

One thread of the host, the access thread, does all the reading. It owns the
event hooks and the COM apartment. Requests arrive as messages on its own
queue so that COM's waiting cannot run one request inside another. A window
message to a program waits half a second at most (`ACCESS_ANSWER_MS`), and a
program that does not answer it is not asked through COM, which has no
timeout. Auri itself waits 2 seconds for an answer.

A control is read in one of four ways:

- **Windows' own controls** by class, style and window messages
  (`access_read.c`, `access_kinds.c`). Wine's MSAA describes every standard
  control as a nameless client area, so it is not used for them. Items of
  list views, trees and tab lists need structures placed in the program's
  own memory, laid out for its width (`access_remote.c`).
- **MSAA** for a window of another class that offers an object of its own
  (`access_msaa.c`).
- **IAccessible2** for browsers and programs made with them
  (`access_ia2*.c`). Wine carries it between processes.
- **UI Automation** for windows that offer only that, as Qt's and WPF's do
  (`access_uia*.c`). Wine's client gives another process an element's
  properties but not its patterns, so value, state, text and actions are
  asked of the hook library inside the program (`hook_uia.c`,
  `hook_text.c`).

Wine reports less than Windows. Wine 11 sends no event when the caret of an
edit field moves, when its text changes, when the arrows move in a list, or
when a progress bar advances. The host therefore looks at the focused control
and the progress bars of the front window every 100 ms (`access_poll.c`). When
some change goes unspoken under Wine, look there first.

Offsets on the wire count characters, as everywhere in Auri; the host converts
from and to Windows' UTF-16 units. A password's characters are never read: the
host sends one star for each.

## What the hook library may do

The library runs inside someone else's program, so it has rules of its own.
It does nothing when the host is gone. A menu is reported with a 200 ms
timeout, so that a hung host does not hang the program. Live regions and
notifications are sent from a thread of its own (`hook_teller.c`), because
the host may be waiting for the program's thread at that moment.

`hook_patch.c` overwrites the first instructions of a few UI Automation
functions with a jump, since Wine offers no other way to hear
`UiaRaiseNotificationEvent` (`hook_note.c`) or to get a window's root element
(`hook_uia.c`). It does so only while the program's other threads are stopped
and none of them is inside those instructions.

The library also drops the release of a key whose press Auri took. Otherwise
Space on a check box would toggle it a second time when the key comes up.

## Documents and browse mode

Browse mode asks many small questions, and each would cross two process
boundaries. So the host copies a whole document at once (`doc.h`,
`doc_walk.c`) and Auri answers from the copy (`wine_document.rs`,
`wine_pieces.rs`, `wine_runs.rs`). The hook library makes the copy inside the
program, where reading an object costs no marshalling. The host makes it
through COM when the library is not loaded, with the same code.

A copy holds at most 50,000 objects, 64 levels deep. Auri keeps four, and
makes one anew after a change, at most every 400 ms. The whole copy must
arrive within 4 seconds (`COPY_WHOLE`), since the state owner waits for it and
the watchdog calls its heartbeat stale after 5.

Pages shown by MSHTML, in Wine's Internet Explorer, the help viewer and
programs that embed the browser control, need a walk of their own
(`doc_walk_html.c`, `doc_html_read.c`). Wine's MSHTML offers no accessibility
object, so the library reads the page's elements and gives them roles the way
a browser would. Auri names these objects by their record number in the copy,
which `COPY_TAG` marks in questions about them.

## Virtual desktops, focus and the lock screen

A program started in a Wine virtual desktop has its windows, events and NVDA
endpoint on that desktop only. So the host on the default desktop starts
another on each other desktop (`host_desktops.c`).

The X server decides which of several prefixes is in front. If its host said
nothing, Auri asks it for its window and focus (`run_parts::follow_windows`).

While a lock screen is up, `WineAccess` refuses every question and has no
front window, also for copies made earlier.

While Wine creates or updates a prefix no host can run in it. `wine_window.rs`
recognises Wine's own windows then by the command line of the process, since
their titles are translated.

## Switching it off, and testing

`AURI_WINE=off` opens no bridge and starts no host. `--log-level debug` logs
each event a host sends.

The unit tests in the `wine_*.rs` modules need no Wine. For the rest,
`e2e/run.sh wine` builds `wine/` and the fixture programs in
`e2e/fixtures/wine_*.c`, and runs each in a fresh prefix against a golden
transcript. The MSHTML scenarios also need wine-gecko's installers in
`~/.cache/auri-e2e` and are skipped without them. Give a name to run one:
`e2e/run.sh wine_menu`.

The scenario `wine_container` imitates Steam's container with `bwrap`.
