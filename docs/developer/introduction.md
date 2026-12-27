# Introduction

Auri is a screen reader for Linux, written in Rust. This book is for people
who want to work on it: it says how the program is put together, which rules
the code keeps, what surprised the people who wrote it, and how each part is
tested. To use Auri rather than change it, read the
[user guide](../user-guide/en/introduction.md).

Paths are given from the root of the repository. Where this book and the code
disagree, the code is right, and the page is a bug.

## What the project holds itself to

**Auri must not go silent.** Its user may have no other way to find out what
happened. Every question to another program has a deadline, every queue has a
limit and a rule for what is dropped, and a part that fails is reported in
words and started again. A change that can hang the state owner is wrong even
if the hang is unlikely.

**It behaves as NVDA does, unless there is a reason not to.** Many of its
users come from Windows. Keys, the order of what is said, the wording and the
settings follow NVDA, and where NVDA has no answer for something Linux has,
Orca is the next place to look. Read what they do before designing something
new. If Auri departs from both, the page about that part says why.

**It says nothing when it could not read something.** An object that does not
answer is passed over in silence, except where the user asked about it. "Not
available" spoken twenty times an hour is noise.

**What the user typed and read stays private.** Protected fields are masked
where they are read, before anything else in Auri sees them. Logs hold no
content at the normal level. See [security](security.md).

**It never touches the desktop's own screen reader switch.** Auri can run
beside Orca's setting without changing it, and the user goes back by quitting
Auri.

## Where to read

Start with [getting started](getting-started.md) to build and run Auri from a
clone, [repository structure](repository-structure.md) to find things, and
[architecture](architecture.md) for the processes, tasks and threads. The
other pages can be read when you need them:

- what is read: [the accessibility bus](accessibility-bus.md),
  [events and presentation](events-and-presentation.md),
  [cursors and text](cursors-and-text.md), [browse mode](browse-mode.md),
  [applications with code of their own](applications.md)
- what goes in and out: [keyboard input](keyboard-input.md),
  [speech and sound](speech-and-sound.md), [braille](braille.md)
- what the user sees and sets:
  [configuration and localization](configuration-and-localization.md),
  [the interface](user-interface.md)
- other worlds: [Windows programs](wine.md), [Java programs](java.md),
  [add-ons](add-ons.md) and [how to write one](writing-add-ons.md),
  [the control protocol](control-protocol.md),
  [Remote Access](remote-access.md), [Auri Agent](agent.md)
- the work itself: [contributing](contributing.md), [testing](testing.md),
  [performance](performance.md), [CI and releases](ci-and-releases.md),
  [security](security.md), [design decisions](design-decisions.md)
