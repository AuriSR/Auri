# Updates

This page explains how Auri finds, downloads and installs a newer version of
itself. It follows NVDA's `updateCheck.py`: the same times, windows, words and
buttons. NVDA asks a server of its own. Auri asks the
[releases](ci-and-releases.md#what-a-release-consists-of) on GitHub, so there
is nothing to run or to keep in step.

## The parts

- `crates/auri-update` does the work: it asks for the newest release, keeps
  what is remembered, downloads, checks and installs. It knows nothing of the
  screen reader.
- `auri update` (`crates/auri/src/cli_update.rs`) is that crate on the command
  line. Whatever is done for an update is one of its commands, in a process of
  its own, so nothing the network does can hold up the Auri that reads the
  screen.
- `crates/auri/src/update.rs` keeps the time of the automatic check, opens the
  window when it found something, and starts the new Auri.
- `crates/auri-ui/src/update.rs` holds the windows. They run `auri update` and
  show how far it is.

## Which Auri updates itself

`PREFIX/lib/auri/installed-as` says how an Auri was installed: `installer`,
`deb`, `rpm` or `arch`. `scripts/stage.sh` writes it when `AURI_INSTALLED_AS`
names one of them, which only the installer and the project's own package
recipes do. An Auri without that file was built from the source or packed by
somebody else. It must be updated the way it was installed, so it offers no
updates: the menu items and the settings are not there, and nothing is asked
of GitHub. The same holds for a package on a system that is updated as a whole
(Fedora Silverblue, or one with a read-only `/usr`), in secure mode and in safe
mode.

## The check

`SHA256SUMS` of the newest release is all that is fetched. Its names tell the
version and which files there are, and its checksums are what the files are
compared with later. GitHub redirects `releases/latest/download/` to the newest
release that is not a version to try, needs no key for it, and does not limit
how often it may be asked, as its API does.

The automatic check runs a day after the last one, or ten seconds after Auri
started when that is longer ago. One that failed runs again after ten minutes.
The time is compared with the clock every five minutes, because a timer of a
day does not run while the computer sleeps. An update that was downloaded and
waits makes Auri check as it starts, if the user wants to be told of it.

An automatic check tells of a version until the user has chosen "Close" for it.
A window that nobody answered, because the computer was turned off for one, is
no answer. An update that waits is told of at each start, also after "Close";
the setting `update.startup_notification` turns that off. The user's own check
in the menu always tells.

A release may lack the file an installation needs: for a processor that is no
longer built for, or because a name was changed. That is told of too, with the
page to get it from. Otherwise such an Auri would call itself up to date for
ever.

## What is new

The window that tells of a version shows what is new in it, in a read-only text
that has the keyboard: it is read with the arrows, and Tab goes on to the
buttons. `auri update check` prints the same.

The text comes from the file `CHANGELOG.md` of the release, which is compared
with its checksum like every other file. `crates/auri-update/src/changes.rs`
takes the first sentence of each entry, without the marks of Markdown, of every
version newer than the Auri that runs: a user who skipped a version hears of
that one too, under its number. It is asked for once for each version found and
kept in `state.json`. The text is in English, and its label says so in the
other languages.

A changelog that is missing, damaged or does not come within ten seconds leaves
the text away. The update is told of all the same. It is asked for before the
files of an update, so that nothing is waited for once those are here.

## What is kept

`~/.local/state/auri/update/` holds `state.json`, with the time of the last
check, the version found and what is new in it, the version the user knows of and the update that
waits, and a folder named after each version with its files. Files that are
still coming are in a folder that ends in `.part`, so an update that is
downloaded again stays usable until the new files are complete. Auri removes
every folder but that of the waiting update as it starts. Whoever writes, uses
or removes these folders holds the file `lock`; a second update started
meanwhile says so and ends.

For root all of this is in `/var/cache/auri`. Root does not update an Auri in
the folder of another user, because files of root's would be left there, which
the user's next update could not replace.

## The installation

Each file is compared with its checksum when it is downloaded and again right
before it is used. What is done then depends on how Auri was installed:

- An Auri in the user's home folder is updated by the release's own
  `install.sh --archive`. No password is needed.
- Everything else belongs to root. `pkexec auri update as-root` gets the files
  and their checksums, copies the files into a folder only root can write to,
  compares the copies, and calls the installer or `apt-get`, `dnf`, `zypper`
  or `pacman` with them. Comparing the copies matters: between the password
  and the installation, nobody else can put another file in their place.

On a terminal, `sudo` is used where `pkexec` is missing or cannot ask, and `su`
where there is no `sudo`. A desktop where nothing asks for a password gives the
window that says to type `auri update install` in a terminal.

`scripts/stage.sh`, which puts the files in place, writes each one beside its
place first and moves them all at the end. A full disk or a computer that goes
off leaves the old Auri whole.

## The key helper

The packages of Auri and of its key helper are installed together. The
installer's key helper, in `/usr/local/bin`, belongs to root, so an Auri in the
home folder needs the password for it, and asks before anything else is done.
What happens without the password depends on the protocol the helpers speak,
which `auri-inputd --version` prints:

- The same protocol: the old helper goes on working. Auri is updated without
  it, and the next release asks again.
- Another one: Auri's keys would stop working in Wayland sessions. Nothing is
  installed.

A helper from a package beside an Auri from the installer is not updated from
here. If the new Auri would not understand it, the update stops and names the
package to install first. A helper that is turned off stays off:
`scripts/install-auri-inputd.sh --update` replaces it and starts only one that
was running.

`auri update install` ends by asking the installed program for its version, and
reports a failure if it is not the new one.

## The new Auri

The window then calls `interface.restart`. If systemd started this very process
as a service, its unit is restarted. Otherwise Auri starts the installed program
with its own arguments, and that takes the place of the running one, as when the
user restarts Auri (see [Restart](architecture.md#restart)).

Until then the installed program has only been asked for its version. A new Auri
that cannot be started at all, cannot speak or cannot reach the accessibility
bus leaves the old one reading, and after twenty seconds the window says that
Auri has to be started again. One that ends after it took the place, because of
a fault of its own, leaves nobody reading; only systemd would start it again.
That is why every release is started on each system it is for before it is
published.

## Differences from NVDA

- NVDA warns before an update that add-ons will stop working, and wants that
  confirmed. Auri does not yet: no release has raised `API_BACK_COMPAT_TO`
  so far. Before the first one does, the releases have to say so in a way an
  installed Auri can read, and the window has to warn.
- NVDA counts a version as told of as soon as its check has found it. Auri waits
  for the answer.
- NVDA downloads in its own process. Here everything is a command.
- Failures say why, when it is not the network.

## Testing it

`AURI_RELEASES` names another place with the same files: `https`, or `http` on
127.0.0.1. The unit tests of `auri-update` and the scenario `ui_update` serve a
release from there; the scenario goes from the automatic check to the first
words of the new Auri. `scripts/test-updates.sh` installs an update with each
package manager in a container; with `--from latest` it starts from the release
that is out, which is how a change that would leave its users without updates is
found before it is published. What GitHub itself answers is asked by one test
that runs only when it is named: `cargo test -p auri-update -- --ignored`.
