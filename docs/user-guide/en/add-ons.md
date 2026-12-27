<a id="AddOns"></a>

# Add-ons

Add-ons are small programs that add to what Auri does: new commands with their keys, things said when something happens, and settings of their own.
Anyone can write one, in the Rust programming language; see [Writing Add-ons](https://github.com/whoknowsla/Auri/blob/main/docs/developer/writing-add-ons.md).

An add-on is a program.
It runs with your rights on this computer, like any program you start, so install add-ons only from people you trust.
Auri also limits what an add-on learns through Auri: before you install one, Auri tells you what it asks to be allowed to do.

Add-ons do not run on the login screen, in [secure mode](applications.md#SecureMode) or in [safe mode](command-line.md#SafeMode).

<a id="AddOnsInstalling"></a>

## Installing an Add-on

An add-on comes as one file whose name ends in `.auri-addon`.
There are three ways to install it:

* In the [Add-ons window](#AddOnsWindow), press "Install from external source" and choose the file.
* Open the file in your file manager while Auri is running.
* In a terminal: `auri addon install FILE`.

Auri looks into the file without running anything from it, and asks: "Are you sure you want to install this add-on? Only install add-ons from trusted sources."
The question also names the add-on, its version and its author, says what the add-on asks to be allowed to do, and says which version it replaces when one is installed already.
Yes installs it; No and Escape do not.
When the question comes up by itself (a file opened in the file manager or from a terminal), No is chosen at first, so that a key meant for another window installs nothing: press Shift+Tab to reach Yes.

The add-on runs at once: Auri does not have to be restarted.
The Add-ons window then shows it, chosen in the list.

An add-on that cannot run here is not installed, and Auri says why: it needs a newer Auri, or it has no program for this computer's processor.

<a id="AddOnsWindow"></a>

## The Add-ons Window

Open it from the [Auri menu](getting-started.md#AuriMenu): Tools, then "Add-ons...".
The command Add-ons opens it too; it has no key, but you can give it one in [Input Gestures](getting-started.md#InputGestures).

The list "Installed add-ons" has a row for each add-on: its name, its status and its version, for example "Greeter, Enabled, version 1.0.0".
The status is one of:

* Enabled: the add-on runs.
* Disabled: it is installed and does not run.
* Incompatible: it cannot run with this Auri.
* Not working: it could not be started, or it stopped by itself.
* Enabled, not running: Auri was started with add-ons disabled.

Tab moves from the list to Details, a read-only text you read with the arrow keys: the description of the add-on, its status and why it does not run, its version, author and homepage, what it is allowed to do, its commands, and what changed in this version.

After the details come the buttons:

* Enable: runs an add-on that is disabled, and starts one again that is not working.
* Disable: stops the add-on. It stays installed.
* Remove, or the Delete key in the list: removes the add-on with its settings, after asking. No is the default answer.
* Help: shows the documentation of the add-on.
* Settings...: opens the [settings of the add-on](#AddOnsSettings), when it has some and is running.
* Install from external source: installs an add-on from a file.
* Close, or Escape.

Enter, the Applications key or Shift+F10 on an add-on opens a menu with the same actions.
After each action the focus returns to the row of the add-on, so that you hear its new status.

<a id="AddOnsCommands"></a>

## Add-on Commands and Keys

The commands of an add-on are listed in [Input Gestures](getting-started.md#InputGestures) under the name of the add-on, where you can give them keys, change their keys or take them away, as for Auri's own commands.
Input help (Auri+1) says their names and descriptions.

An add-on can propose a key for a command.
Auri gives the command that key only when no other command has it: an add-on never takes a key away from Auri or from you.
When a proposed key is taken, Auri tells you which commands were left without a key, and you can give them one in Input Gestures.

A command can be for certain programs only; elsewhere its key does nothing and Auri says nothing.

An add-on that was allowed to can take the keyboard for a while, for a command that is finished with a second key.
Every key then goes to the add-on, and nothing else happens on it.
Escape always gives the keyboard back to you, whatever the add-on does; so do input help and the lock screen.

An add-on can ask you something in a window: a question with buttons, a line of text, or a choice from a list.
The title of such a window ends with the name of the add-on that asks.
Escape closes it without an answer.

<a id="AddOnsSettings"></a>

## Add-on Settings

An add-on can have settings.
Choose it in the Add-ons window and press "Settings...".
The window that opens is made by Auri from what the add-on declared: check boxes, lists of choices, numbers and text fields.
OK, or Enter, saves what you changed and tells the add-on; Cancel and Escape change nothing.

<a id="AddOnsProblems"></a>

## When an Add-on Causes Problems

An add-on runs apart from Auri.
When it stops working, Auri goes on without it and says once "The add-on NAME stopped working"; its commands say "The add-on of this command is not running".
Press Enable in the Add-ons window to start it again.

If an add-on makes Auri hard to use, start Auri with `auri --disable-addons`.
No add-on is run then, and the Add-ons window opens with "Note: Auri was started with add-ons disabled", so that you can disable or remove the one that causes trouble.
`auri addon disable ID` and `auri addon remove ID` do the same from a terminal, whether Auri runs or not.

<a id="AddOnsCommandLine"></a>

## Add-on Commands of the Command Line

| Command | Description |
|---|---|
| `auri addon list` | Lists the add-ons that are installed, with their status. `--json` prints them as JSON. |
| `auri addon info ID-OR-FILE` | Says what an add-on is, and what it asks to be allowed to do: one that is installed, or a file. A name is taken as an installed add-on first; write a file with its path (`./clock`) or its ending `.auri-addon`. |
| `auri addon install FILE` | Installs an add-on after asking. `--yes` does not ask. |
| `auri addon remove ID` | Removes an add-on, its settings and the shortcuts you gave its commands. |
| `auri addon enable ID` | Enables an add-on. |
| `auri addon disable ID` | Disables an add-on. |

ID is the identifier of the add-on, which `auri addon list` shows.
A running Auri follows these commands at once, and the command says so.
An Auri started with `--config FILE` keeps its add-ons beside that file; the commands change the add-ons beside your usual settings, and say when the running Auri keeps its own elsewhere.
The commands for people who write add-ons are in [Writing Add-ons](https://github.com/whoknowsla/Auri/blob/main/docs/developer/writing-add-ons.md).

<a id="AddOnsFiles"></a>

## Add-on Files

Add-ons are kept beside your settings, in `~/.config/auri/` (or `$XDG_CONFIG_HOME/auri/`):

* `addons/ID/`: one directory for each add-on, with its program, its documentation and its other files.
* `addons-data/ID/`: the files an add-on keeps for itself. They stay when the add-on is updated, and go when it is removed.
* `addons-state.toml`: which add-ons are disabled, and the settings of each add-on.

Auri runs add-ons only from directories that are yours and that nobody else can write to.
When the settings file is named in a place others can write to, such as `auri --config /tmp/auri.toml`, Auri runs without add-ons.
