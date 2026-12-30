<a id="Installing"></a>

# Installing and Starting Auri

<a id="InstallingCommand"></a>

## Installing with One Command

Open a terminal, type or paste this line and press Enter:

```sh
curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh
```

It works on Debian 13, Ubuntu 24.04, Fedora 40, openSUSE Leap 16 and Arch Linux, or anything newer, with an x86_64 or aarch64 processor.

The installer:

* downloads the newest Auri and checks that it is what was published;
* names the packages Auri needs that you do not have, and asks before it installs them with `sudo`;
* installs Auri in your home folder, under `~/.local`, for you alone;
* finds out whether your session is a Wayland or an X11 one, and says which;
* in a Wayland session, installs the [key helper](#KeyHelper), without which Auri's keys do not work there, and wl-clipboard, for the clipboard. This needs your password. In an X11 session nothing else is needed;
* says how to start Auri.

It starts nothing and changes none of your settings. Everything it says is plain text, one line after the other, so you can follow it with Orca. At a question, type y or n and press Enter.

Auri tells you when there is a newer version: see [Updating Auri](#Updating). Running the same line again updates it too. To pass an option, end the line with `sh -s --` and the option instead of `sh`. The options are:

* `--uninstall` removes Auri. Your settings stay in `~/.config/auri`.
* `--yes` does everything the installer would ask about, without asking.
* `--key-helper` installs the key helper also when you are not in a Wayland session now, and turns it on again if it was turned off. `--no-key-helper` leaves it out.
* `--version` and a number install that version instead of the newest.
* `--help` lists the others.

For example, this removes Auri:

```sh
curl -fsSL https://github.com/whoknowsla/Auri/releases/latest/download/install.sh | sh -s -- --uninstall
```

An Auri in your home folder cannot read the [login screen](#LoginScreen). To install it for every user of the computer, in `/usr/local`, end the line with `sudo sh` instead of `sh`.

<a id="InstallingPackage"></a>

## Installing a Package

Each version of Auri is also published as packages, on the page [Releases](https://github.com/whoknowsla/Auri/releases/latest). Download the one for your system and processor, then install it from the folder it is in. The package manager installs what Auri needs. In these commands, write the names of the files you downloaded:

* Debian and Ubuntu: `sudo apt install ./auri_1.0.0_amd64.deb`
* Fedora: `sudo dnf install ./auri-1.0.0-1.x86_64.rpm`
* openSUSE: `sudo zypper install --allow-unsigned-rpm ./auri-1.0.0-1.x86_64.rpm`
* Arch Linux: `sudo pacman -U ./auri-1.0.0-1-x86_64.pkg.tar.zst`

For a Wayland session, install the package `auri-inputd` in the same way and turn it on as [below](#KeyHelper). An Auri from one of these packages also [updates itself](#Updating).

Installing a package starts nothing and enables nothing. It puts in place the programs `auri` and `auri-ui`, an entry "Auri" in the Accessibility group of your applications menu, and a service with which systemd can start Auri for you.

<a id="Updating"></a>

## Updating Auri

Once a day Auri looks whether there is a newer version. When there is one, a window opens that says which. The keyboard is in a text that says what's new in it, a line for each change, so that you know what you would install. Read it with the arrow keys. If you skipped a version, what was new in that one is there too. Then press Tab to go to these buttons:

* "Download update" downloads it. Auri says how far it is. Then choose "Update now" to install it, or "Postpone update" to do that later.
* "Remind me later" closes the window. Auri tells you again a day later.
* "Close" closes it too, and Auri does not tell you of this version again by itself.

You can look for a newer version whenever you like: open the Auri menu, then Help, and choose "Check for update...".

An update you postponed is not lost. Choose "Install pending update" in the Auri menu to install it. Auri also tells you of it when it starts.

While an update is installed, a window asks you to wait. If Auri is installed for every user of the computer, or as a package, the desktop first asks for the administrator's password. When it is done, the new Auri starts by itself and says "Auri ready". Your settings stay as they are.

If Auri is in your home folder and the installer also put the [key helper](#KeyHelper) in place, the password is asked for to update that. Without the password Auri itself is still updated, as long as the old key helper works with the new Auri. If it does not, Auri says so and nothing is changed.

You can also update Auri from a terminal, for example when its windows do not open. `auri update check` says whether there is a newer version and what's new in it, and `auri update install` downloads and installs it. After that, run `auri restart`.

Good to know:

* To look for new versions, Auri asks GitHub, where its releases are. It sends nothing about you or your computer. To turn this off, uncheck [Automatically check for updates to Auri](settings.md#update.auto_check) in the General settings. Whether Auri tells you at its start of an update you postponed is the setting after it, [Notify for pending update on startup](settings.md#update.startup_notification).
* Before anything is installed, Auri compares the download with the checksum published with the release.
* An Auri you built from its source, or got from a package of your distribution, does not update itself, and has none of these items and settings. The same is so for a package on a system that is updated as a whole, such as Fedora Silverblue. Update Auri there the way you installed it.
* If you are being helped through Remote Access, Auri warns you first: the connection may end with the update.

<a id="Requirements"></a>

## What Auri Uses

Auri needs GTK 4.14 or newer, the accessibility bus of the desktop (at-spi2-core), ALSA, libxkbcommon, eSpeak NG, and Speech Dispatcher, the speech server of the desktop. The installer and the packages see to them.

These add something if you install them:

* BRLTTY and the tables of liblouis, for braille displays;
* Tesseract and the data of your languages, for [content recognition](content-recognition.md#ContentRecognition);
* wl-clipboard, for the clipboard in a Wayland session;
* Wine, for Windows programs.

<a id="InstallingForYourself"></a>

## Installing from the Source

If you have built Auri from its source, `packaging/install.sh --build` installs what you built in the same place as the installer. The [developer guide](../../developer/getting-started.md) says how to build it.

<a id="KeyHelper"></a>

## The Key Helper for Wayland

In a Wayland session, Auri's keys come through its key helper, `auri-inputd`. You need it only in a Wayland session. There the installer puts it in place and turns it on. If you installed Auri as a package, install the package `auri-inputd` too and turn it on once with `sudo systemctl enable --now auri-inputd.service`. From a build of the source, `sudo scripts/install-auri-inputd.sh` installs it and starts it.

What you should know about the key helper:

* It never runs as root. It serves only the screen reader of the user whose session is in front.
* It keeps and logs no key.
* If the keyboard ever stops answering, hold both Shift keys and press Escape. The helper lets go of every keyboard at once, whatever Auri is doing.
* When Auri has no keys, it says why. If the helper is missing, it says "Auri keyboard commands are not available: the key helper, auri-inputd, is not installed or not running". When the helper starts, Auri says "Auri commands are on", and its keys work.
* After both Shift keys and Escape, Auri's commands stay off. To switch them on again, press Alt+F2, type `auri` and press Enter.
* If Auri's commands do not work on one of your keyboards, Auri says so once, with the name of the keyboard. This happens when the keyboard is a pointing device too, or when another program holds it.
* The key helper also moves and clicks the pointer for Auri.
* A program from a Flatpak or Snap sandbox is not served. Do not start Auri from a terminal that is itself a snap.

<a id="StartingAndQuitting"></a>

## Starting and Quitting Auri

Start Auri by choosing "Auri" in your applications menu, or by running `auri` from a terminal or the run dialog of your desktop. Auri says "Auri ready" and then what has the focus. If you do not want to hear "Auri ready" and "Auri exiting", uncheck [Announce when Auri starts and exits](settings.md#general.announce_start_and_exit) in the General settings.

Some things to know:

* Start Auri before Chromium and other programs built on Chromium. They decide when they start whether to be accessible. Auri tells you when one that is running has to be started again.
* Starting Auri while it runs replaces the running Auri, as starting NVDA again does. If Auri ever stops responding, simply start it again.
* Auri does not start when another screen reader, such as Orca, is running in your session. To run both anyway, start Auri with `auri --alongside`.
* Auri does not run as root.

To quit Auri, do one of these:

* press Auri+Q;
* choose Exit in the [Auri menu](getting-started.md#AuriMenu);
* run `auri quit` in a terminal.

Auri+Q and Exit open a window that asks "What would you like to do?". Exit is chosen when it opens, so pressing Enter quits Auri, which says "Auri exiting". With the down arrow you can choose something else:

* "Restart" starts Auri again, for example when something in it no longer works as it should. It starts as it was started before, with your settings, and says "Auri ready". Auri goes on reading until the new one takes its place. If no new one comes, it says "Auri could not be restarted".
* "Restart in debug mode" starts Auri again and records what it does in a file, for finding out why something goes wrong. See [Debug Mode](troubleshooting.md#DebugMode).
* "Install pending update" is there while an update you postponed waits.

Escape or Cancel closes the window, and Auri goes on.

If you do not want to be asked, uncheck [Show exit options when exiting Auri](settings.md#general.show_exit_options) in the General settings. Auri+Q and Exit then quit Auri at once. `auri quit` never asks, nor does Auri when its window cannot open: if nothing happens after Auri+Q, press it again a few seconds later.

To restart Auri at once, without being asked, press Auri+Control+Q, or run `auri restart` in a terminal.

<a id="StartAfterSignIn"></a>

## Starting Auri After You Sign In

To have Auri start every time you sign in, check [Start Auri after I sign in](settings.md#general.start_after_sign_in) in the General settings. This writes an autostart entry for Auri into `~/.config/autostart`; unchecking it turns that entry off.

Where systemd starts your desktop session, you can instead run `systemctl --user enable auri.service`. systemd then starts Auri with the session, and starts it again if it fails or hangs, but not when you quit it. Use one of the two ways, not both. On MATE this command has no effect, because systemd does not start the session there: use the setting.

On the MATE desktop, `auri desktop register` also makes Auri the screen reader MATE knows as its own; `auri desktop unregister` puts MATE's own choice back.

<a id="LoginScreen"></a>

## The Login Screen

Auri can read the login screen of GDM, which GNOME uses, and that of LightDM's GTK greeter. For this, Auri must be installed by the administrator, from a package or by the installer run with `sudo`; an installation in your home folder is refused, because the login screen hears every password.

Then check [Use Auri during sign-in (requires administrator privileges)](settings.md#general.use_during_sign_in) in the General settings. This setting is shown only where GDM or LightDM's GTK greeter is installed. Auri asks for the administrator's password, and copies your saved settings and shortcuts for the login screen to use. From a terminal, the same is done by `sudo auri login-screen enable --settings ~/.config/auri/config.toml`; `auri login-screen disable` turns it off and `auri login-screen status` tells what is set.

On the login screen Auri runs in secure mode: it reads its settings but saves nothing, and the menu has only Settings, Reset configuration to factory defaults, About Auri and Exit. Things that could reveal or change your files, such as the speech viewer, the speech dictionaries and Input Gestures, say "Action unavailable in secure context".

On GDM's login screen Auri has no keys of its own and no menu. It reads what gets the focus, so move with Tab and the arrow keys. In every field, also the one for the user name, it says "star" for each character you type and never reads what is there. It speaks with eSpeak NG unless your saved settings choose a synthesizer or a voice. If you turn on the screen reader in GDM's own accessibility menu, Orca reads the login screen and Auri ends. A change of this setting takes effect the next time the login screen starts, for example after a restart of the computer.

When your session is locked, Auri reads the lock screen, and only a few safe commands work there, as in NVDA.

<a id="SpeechCannotStart"></a>

## When Speech Cannot Start

When Auri starts, it connects to Speech Dispatcher, and starts the speech server if it is not running. If Speech Dispatcher cannot be reached, Auri speaks with eSpeak NG itself, as NVDA falls back to eSpeak NG. Only when neither can speak does Auri give up and exit.

To check your speech without starting the screen reader, run `auri speech-test`. It speaks one sentence.

If you choose a synthesizer in the settings that cannot start, the one that was speaking goes on speaking and says, for example, "Could not load the eSpeak NG synthesizer."

The same is said when eSpeak NG or Eloquence stops working while Auri runs: after a few messages without sound, another synthesizer speaks instead. While one synthesizer speaks in place of another, the voice settings you see and change are those of the one that speaks. Choose yours again with Auri+Control+S when it works again.
