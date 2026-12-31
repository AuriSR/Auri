# CI and releases

This page says what runs on GitHub, how a version is released, and what a
release consists of.

## What runs on GitHub

| Workflow | When | What |
|---|---|---|
| `checks.yml` | each push to `main`, each pull request | `scripts/check.sh`, and a build with the oldest Rust `Cargo.toml` promises |
| `docs.yml` | when `docs/` changes | pages, links, and the build of this book |
| `audit.yml` | when `Cargo.lock` changes, every Monday, before a release | known faults in the libraries Auri uses |
| `release.yml` | a tag `v*`, or by hand as a trial | builds, packs, tests and publishes |

The machines run Ubuntu 24.04. `scripts/ci-packages.sh` installs what they
need, in one place for all workflows. The end-to-end scenarios do not run
there: their golden transcripts belong to the versions of the applications
they were recorded with. Run them before a release on your own computer.

Every action is pinned to a commit, with its version in a comment. A tag can
be moved by whoever controls the action, a commit cannot. Dependabot proposes
new versions a week after they appear.

`.cargo/audit.toml` lists the advisories that are passed over, each with its
reason. Take an entry out when its crate leaves `Cargo.lock`. Do not add one
for a fault that somebody outside could make use of.

## Versions

Auri has one version, in `[workspace.package]` of `Cargo.toml`, and follows
[Semantic Versioning](https://semver.org/) from the user's point of view: a
new first number when something they rely on goes or works differently, the
second for something new, the third for corrections. A version to try has a
name behind it, `1.1.0-rc.1`; the installer never takes one unless asked.

`CHANGELOG.md` is written for users. Every change they would notice gets a
line under "Unreleased" when it is merged, not on the day of the release.

The first sentence of each entry is what an installed Auri shows before it
updates itself (see [What is new](updates.md#what-is-new)). Write it so that it
says by itself what is different, and put the rest after it. This shows the
sentences of every version:

```sh
cargo test -p auri-update changelog -- --nocapture
```

## Releasing

From `main`, with nothing uncommitted and the same as on GitHub:

```sh
e2e/run.sh --all                 # what GitHub cannot test
scripts/release.sh 1.1.0
```

The script raises the version, moves what is under "Unreleased" to a section
of its own, runs `scripts/check.sh`, and shows the text of the release. After
you answer yes, it commits, makes the tag, pushes both, and prints what the
workflow does until it is done. That takes about twenty minutes. If something
fails before the push, the files are put back.

To try the whole workflow without publishing, push a branch and run:

```sh
scripts/release.sh --dry-run my-branch
```

If the workflow fails after the tag was pushed, nothing was published. Correct
the fault on `main` and release the next number. If the fault was GitHub's,
run the failed jobs again. A tag that is on GitHub is never moved.

## What a release consists of

The job `build` makes one archive for each processor, x86_64 and aarch64, and
every other file is made from it with the same programs byte for byte.

| File | Made by | For |
|---|---|---|
| `install.sh` | `packaging/install.sh`, as it is | everyone; it downloads the archive |
| `auri-VERSION-linux-ARCH.tar.gz` | `scripts/assemble-release.sh` | the installer, and other distributions |
| `auri_VERSION_ARCH.deb`, `auri-inputd_…` | `scripts/build-packages.sh deb` | Debian, Ubuntu |
| `auri-VERSION-1.ARCH.rpm`, `auri-inputd-…` | `scripts/build-packages.sh rpm` | Fedora, openSUSE |
| `auri-VERSION-1-x86_64.pkg.tar.zst`, `auri-inputd-…`, `PKGBUILD` | `scripts/build-packages.sh arch` | Arch Linux |
| `CHANGELOG.md` | as it is in the repository | an installed Auri, which says [what is new](updates.md#what-is-new) |
| `SHA256SUMS` | the job `publish` | the installer checks its download against it |

`scripts/stage.sh` is the one place that says where a file is installed. The
packages and the installer all call it, and tell it who they are: that is how
an installed Auri knows [how to update itself](updates.md). The names of these
files are part of that. An Auri that is already installed looks for its update
under them, so a name that changes leaves everybody without updates.

An installed Auri relies on more than the names. Each of these must stay as it
was in every release since 1.1.0:

- the package release number `1` in the names of the rpm and Arch packages;
- the options `--archive`, `--prefix`, `--no-key-helper` and `--yes` of
  `install.sh`;
- in the archive, a folder named like the archive with `bin/auri-inputd` and
  `scripts/install-auri-inputd.sh`, which takes `--update`;
- what `auri --version` and `auri-inputd --version` print.

It relies on an address too. Auri moved from `whoknowsla/Auri` to
`AuriSR/Auri` after 1.4.1, and every Auri up to that version asks the old
address. GitHub redirects it for as long as `whoknowsla` has no other
repository named `Auri`. A new repository or a fork with that name would end
the updates of all these copies, so there must never be one.

The installer finds out what kind of session the person is in
(`session_kind`): from the environment, and where that says nothing, under
`sudo`, on a console or over ssh, from the sessions logind has of that person
and the socket of the compositor. In a Wayland session it installs the key
helper and wl-clipboard without another question, because Auri's keys do not
work without the first. The password for root is the consent, and with nobody
to type it nothing is installed. In an X11 session it installs neither. The two
are installed one after the other, so that Auri has its keys also where there
is no wl-clipboard. A key helper of the same version is left alone, since the
user may have turned it off; `--key-helper` installs it again and turns it on,
and so does the installer by itself when the service of the helper is missing.
An update of Auri gives `--no-key-helper`, since it brings the helper up to
date itself, so nothing is added to a system by an update.

The programs are built on Ubuntu 24.04, so they need the GNU C library 2.39
and GTK 4.14. The parts for Wine are built in a container of Arch Linux as it
was on one day (`wine/build-in-container.sh`), because Ubuntu's headers are
too old; the date in that script decides which compilers are used. They are in
the x86_64 release only.

Eloquence's languages are built once, by the job `eloquence`, and are in every
archive and package. They are data of IBM and ETI, made from OpenEVV's source,
and not under Auri's license (see [speech and sound](speech-and-sound.md#eloquence)).
To release without them, take the job out and the line that packs them in
`scripts/assemble-release.sh`: Auri then does not offer Eloquence.

The key helper is always a package of its own and never turned on by a
package. The packages make its user and stop there; the installer asks.

`scripts/test-packages.sh` installs everything in fresh containers of Ubuntu,
Debian, Fedora, openSUSE and Arch Linux, starts it, updates it, removes it,
and checks that the installer refuses a changed download and a system that is
too old. It checks too that what the installer prints is never drawn over
itself: package managers like to show progress that way, and a screen reader
reads every step of it. There is no systemd in these containers, so the script
plays `systemctl` and its like to see that an installation of the key helper
that failed is made good the next time. You can run it yourself:

```sh
cargo build --release && eloquence/build.sh && wine/build.sh && java/build.sh
scripts/assemble-release.sh && cp packaging/install.sh dist/
scripts/test-packages.sh dist x86_64 installer
```

`scripts/test-updates.sh` then has each kind of installation update itself to a
release made for the purpose, served inside the container. After that the
release that is out updates itself to the files that are to be published. If
that fails, people could not get this release from inside Auri.

Only the job `publish` can write to the repository, and it runs none of the
project's code. It signs a statement for each file that says which run built
it from which commit. `gh attestation verify FILE --repo AuriSR/Auri`
checks one. The files of 1.4.1 and before were signed under the old address,
and are checked with `--owner whoknowsla` instead of `--repo`.

## Other distributions

A package for another distribution needs `scripts/stage.sh DESTDIR /usr` after
a build, and the libraries [getting started](getting-started.md) names. Keep
`auri-inputd` separate and off, and leave `AURI_INSTALLED_AS` unset: Auri then
leaves updates to your distribution. If you maintain such a package, open an issue,
so that it can be named in the user guide.
