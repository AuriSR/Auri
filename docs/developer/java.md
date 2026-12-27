# Java programs

This page covers the agent in `java/` and the `java_*.rs` modules in
`crates/auri/src`: how the agent gets into a program, how it talks to Auri,
and how it reads Swing and JavaFX. The user's side of it is in the
[user guide](../user-guide/en/applications.md#Java).

On Linux a Swing program reaches AT-SPI only through the Java ATK Wrapper. It
is a separate package, it has to match the program's Java version, and the
runtimes that large programs bundle do not include it. JavaFX has no
accessibility on Linux at all: its window is an empty frame on the bus. SWT
draws with GTK, so Eclipse and similar programs are read over the bus and
need nothing from this page.

Auri therefore loads an agent of its own into the Java virtual machine. The
agent is written in Java. Native code calling in through JNI was rejected: a
fault there would crash the user's program, while an exception in the agent
is caught. It would also need `unsafe` Rust, which the workspace forbids.

## What is built

`java/build.sh` needs a JDK and writes two files to `target/java`.

`auri-java.jar` is the agent, compiled for Java 8. At the top of the archive
are only `auri.agent.Entry` and `auri.agent.Loader` (`java/src`). Everything
else (`java/impl`) lies under `impl/` in the archive, and `Loader` loads it
with a class loader of its own. A program that keeps running through an
upgrade of Auri can then be given the new agent, and `Loader` stops the old
one first. The methods that `Loader` calls, `Agent.start`, `update` and
`stop`, must therefore never change.

`libauri-java.so` (`java/native/auri_java.c`) is a small JVMTI library that
loads the archive and calls `Loader`. It exists because many bundled runtimes
leave out the `java.instrument` module, without which a Java agent cannot be
loaded. It is skipped when there is no C compiler or no JDK headers, and Auri
then falls back to the plain Java agent.

JavaFX is not part of a JDK. The agent is compiled against the declarations
in `java/stubs`, which are not shipped. Anything that newer versions added is
looked up by name at run time (`java/impl/auri/java/fx/Attr.java`). When you
use another JavaFX method, add its declaration to the stubs if every
supported version has it, and look it up by name otherwise.

## Into a running program

`java_discovery.rs` looks every two seconds for the user's HotSpot processes,
which leave a file in `/tmp/hsperfdata_<user>`, and at once when a window of
an unknown process comes to the front. `java_attach.rs` then speaks HotSpot's
attach protocol, the one `jcmd` uses: it creates `.attach_pid<n>`, sends
SIGQUIT, waits for the socket `.java_pid<n>`, and asks for the library to be
loaded.

SIGQUIT ends a process that does not catch it. So `java_attach::target`
checks first, and a process gets the signal only when all of this is true:

- it belongs to the user and to Auri's session (`XDG_RUNTIME_DIR`);
- it has loaded HotSpot's `libjvm.so`, and is not OpenJ9;
- it has loaded a window library of AWT or JavaFX;
- it was not started with `-XX:+DisableAttachMechanism` or `-Xrs`;
- it catches SIGQUIT according to `/proc/<pid>/status`.

Just before the signal the start time and the signal mask are read again, in
case the number now belongs to another process. A program that was asked and
did not open its socket is not asked again, because each SIGQUIT makes it
print a thread dump.

The socket and the files live in directories other programs can write to.
Auri connects only when the socket belongs to the user and the kernel says
that the process that was examined is listening on it. A process in a
container that sees other files gets its own copies in
`/tmp/.auri-java-<uid>`, written through `openat2` with `RESOLVE_IN_ROOT` so
that no link leads out of what the process sees.

Programs that cannot be reached this way can be started with
`auri java run COMMAND`, which adds the agent to `JAVA_TOOL_OPTIONS`. `auri
java status` says for each Java program whether the agent is in it, and why
not. `auri java attach PID` tries one program now. All three are in
`java_setup.rs`.

JDK 21 and later print a warning to the program's error output when an agent
is loaded into it while it runs.

## The bridge

The connection works like the one for Wine and shares its code
([the bridge](wine.md#the-bridge)): a TCP port on the loopback address, a
greeting in which each side proves that it knows a secret, and frames.
`java.rs` accepts connections, `java_access.rs` keeps one link for each
program, and `java_wire.rs` reads and writes the messages.

The secret differs from Wine's in one respect. Every program that is given
the agent gets a secret of its own, derived from the bridge's secret and the
process number (`java::secret_of`), and names its process in the greeting.
One program can therefore not pose as another, nor as Auri. An agent that
was started with its program has nobody to give it a secret, so it reads the
bridge's own from `$XDG_RUNTIME_DIR/auri/java.json`. It accepts that file only
when the file and its directory belong to the user.

An object is named by the number of a component and a path of child indexes
below it: `java:<link>` is the application, `<component>/<index>/...` the
path. Rows, cells and tree nodes are parts of the component that holds them,
because Swing and JavaFX have no lasting object for them. `Ids` holds
components weakly, so Auri never keeps a program's memory alive.

`JavaAccess` turns events into `AxEvent`s, and `java_provider.rs` answers the
`Provider` trait for `java:` nodes and passes everything else to the
providers for the bus and Wine. The core sees one object model and knows
nothing of Java. A new method of `Provider` has to be added there too (see
[reading controls](wine.md#reading-controls)).

The numbers of questions, events, roles and states exist on both sides:
`Ask.java` and `Kind.java` in the agent, `java_wire.rs` in Auri. Change them
together. An answer from the agent is parsed with every length checked,
because a program in a bad state must not be able to upset Auri.

## Threads in the agent

One daemon thread, "Auri Java", sleeps until the program has windows of a
toolkit the agent reads, then connects. `Toolkits` finds that out from the
names of threads, because asking a toolkit would start it. While connected,
three threads serve the link: one reads, one answers and one writes.

A component may be touched only on its toolkit's own thread. `Edt.call` posts
each question there and waits 1.5 seconds at most. After one timeout every
further question is answered "busy" at once, until the toolkit's thread has
run again, so a hung program costs Auri one wait instead of many. Auri gives
the agent 2.5 seconds, so the agent's own answer comes first.

The program never waits for Auri. Events go into a bounded queue and are
dropped when it is full. Answers are never dropped.

An action that may open a window is posted for later, and the question is
answered before it runs. A modal dialog would otherwise hold the answer until
the user closed it. Keep to this when you add an action to either `Acts`.

## Swing and AWT

`java/impl/auri/java/swing` reads through the Java Accessibility API, and
asks Swing itself where that API says too little.

- An item of a list, a tree node and a table cell all call themselves
  "label", because that is what draws them. `Roles` derives the real role
  from the holder.
- Many fields have no `labelFor`. `Names` then takes the label to the left on
  the same line, or above. Text made of icon-font characters is no name, and
  the tool tip is used in its place.
- Swing's menus never take the keyboard. `Watch` follows the menu selection
  and reports the chosen item as the focus, then the real focus again when
  the menus close.
- A list of completions beside an editor also leaves the keyboard in the
  text. `Popups` reports its chosen item as a selection next to the text, so
  that typed characters are still echoed.
- `Tracked` follows Swing's own text components through their document. An
  editor component of the program's own only reports that something changed,
  so the agent compares the text before and after, up to 2,000,000
  characters.
- The JetBrains IDEs describe their components only when they believe that a
  screen reader is running. On Linux they never find one, and `Ide` switches
  their support on.

## JavaFX

`java/impl/auri/java/fx` asks each node the questions JavaFX answers for
screen readers on Windows and macOS (`queryAccessibleAttribute`). Rows that
are not on screen have no node, so a row is named by its place and its node
is looked up each time.

JavaFX reports no changes on Linux. `Follow` compares what the user is on
with what it was, whenever a window has been drawn again. The listener for
that exists from JavaFX 9 on. Older versions are checked every 50 ms while a
window of the program is in front. When something changes in a JavaFX program
and Auri stays silent, start with `Follow` and `Watched`.

`WebView` offers nothing and is not read. In an X session an open JavaFX menu
closes when an Auri command is pressed: the key grab looks to JavaFX like the
window losing the keyboard.

## Programs that are read twice

A Swing program may also be on the bus through the ATK Wrapper, and a JavaFX
window is on the bus as an empty GTK frame. The user would hear both.
`java_mute.rs` asks each application on the bus for its process and toolkit
when a link is made, and `run.rs` drops the events of those the agent already
covers. GTK is silenced only for a JavaFX program that has not loaded SWT,
since an SWT program's windows are read over the bus.

A lock screen withholds Java programs as it does Windows programs:
`JavaAccess::ask_link` refuses while the screen is locked.

## Switching it off, and testing

- `AURI_JAVA=off` opens no bridge. `AURI_JAVA=started` serves only programs
  started with the agent.
- `AURI_JAVA_AGENT` names another archive; without it Auri looks in `../java`
  beside its binary, then in the installed places.
- `AURI_JAVA_NOTES=1` in the environment of the Java program makes the agent
  print its own failures. It is silent otherwise, because the output belongs
  to the program.

Unit tests cover the greeting and the frames, the parsing of messages, and
the rules for attaching, with `/proc` contents given as text
(`java_access_tests.rs`, `java_wire_tests.rs`, `java_attach_tests.rs`). The
agent's Java code has no unit tests. It is tested end to end:

```sh
cargo build --release
e2e/run.sh java
```

This builds the agent and the fixtures in `e2e/fixtures/java`, runs them in
isolated sessions, and compares what was spoken with the golden transcripts. The JavaFX scenarios need OpenJFX, in one of the usual
places or in the directory `AURI_E2E_JAVAFX` names, and are skipped without
it. `SwingIde` and `SwingEditor` imitate what IntelliJ IDEA and Burp Suite do
with components of their own. When a real program shows a new habit, add it to
one of these fixtures.
