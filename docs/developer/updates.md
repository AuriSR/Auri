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
(Fedora Silverblue and its like), in secure mode and in safe mode.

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

A version is told of once. "Remind me later" and "Postpone update" make the
next automatic check tell of it again; "Close" does not. The user's own check
in the menu always tells.

## What is kept

`~/.local/state/auri/update/` holds `state.json`, with the time of the last
check, the version found, the version the user knows of and the update that
waits, and a folder named after each version with its files. Auri removes every
folder but that of the waiting update as it starts. For root all of this is in
`/var/cache/auri`, so that `sudo auri update install` leaves no files of root's
in the user's home.

## The installation

Each file is compared with its checksum when it is downloaded and again right
before it is used. What is done then depends on how Auri was installed:

- An Auri in the user's home folder is updated by the release's own
  `install.sh --archive`. No password is needed. Only when the release has
  another key helper than the one installed is the administrator asked, and
  that comes first: if the password is not given, nothing has changed.
- Everything else belongs to root. `pkexec auri update as-root` gets the files
  and their checksums, copies the files into a folder only root can write to,
  compares the copies, and calls the installer or `apt-get`, `dnf`, `zypper`
  or `pacman` with them. Comparing the copies matters: between the password
  and the installation, nobody else can put another file in their place.

On a terminal, `sudo` is used where `pkexec` is missing or cannot ask. A
desktop where nothing asks for a password gives the window that says to type
`auri update install` in a terminal.

`auri update install` ends by asking the installed program for its version, and
reports a failure if it is not the new one.

## The new Auri

The window then calls `interface.restart`. Auri started by systemd has its unit
restarted. Otherwise Auri starts the installed program with its own arguments,
and that takes the place of the running one as every second Auri does (see
[Shutdown](architecture.md#shutdown)). If the new one does not start, the old
one goes on reading, and the window says that Auri has to be started again.

## Testing it

`AURI_RELEASES` names another place with the same files: `https`, or `http` on
127.0.0.1. The unit tests of `auri-update` and the scenario `ui_update` serve a
release from there; the scenario goes from the automatic check to the first
words of the new Auri. `scripts/test-updates.sh` installs an update with each
package manager in a container. What GitHub itself answers is asked by one test
that runs only when it is named: `cargo test -p auri-update -- --ignored`.
