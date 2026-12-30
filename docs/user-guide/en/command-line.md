<a id="CommandLine"></a>

# Command Line and Automation

Auri is the program `auri`.
Started without anything after it, it starts the screen reader.
With a command after it, it talks to the Auri that is running, or does a task on its own.
`auri --help` lists the commands, and `auri COMMAND --help` describes one.

<a id="CommandLineStarting"></a>

## Starting Auri

`auri` and `auri run` both start Auri in the current session.
If Auri is already running, the new one takes its place, as a new NVDA does.

Auri refuses to start as root, and refuses to start while Orca is running in the session.
Stop Orca first, or start Auri with `--alongside` to run both.

<a id="CommandLineOptions"></a>

## Start Options

These options go after `auri` or `auri run`.
Where an option has a setting, the option wins over the configuration file until you change that setting.

| Option | Description |
|---|---|
| `--config FILE` | Reads this configuration file instead of the usual one. |
| `--safe-mode` | Starts with the default settings and shortcuts: no file is read and nothing is saved. |
| `--secure` | Starts in [secure mode](applications.md#SecureMode). |
| `--disable-addons` | Runs no [add-on](add-ons.md#AddOnsProblems). They stay installed, and can be disabled or removed. |
| `--speech-module NAME` | The output module of Speech Dispatcher. |
| `--speech-language CODE` | The language to speak in, such as `en` or `tr`. |
| `--speech-rate N` | The speech rate, from -100 to 100. |
| `--no-autospawn` | Does not start Speech Dispatcher when it is not running. |
| `--auri-key KEY` | The Auri key: `insert`, `kp-insert` or `capslock`. Can be given more than once. |
| `--layout NAME` | The keyboard layout: `desktop` or `laptop`. |
| `--echo WHAT` | Typing echo: `characters`, `words`, `both` or `none`. |
| `--no-keyboard` | Takes no keys: Auri announces the focus, and has no commands. |
| `--quiet-lifecycle` | Does not say "Auri ready" and "Auri exiting". |
| `--no-interface` | Does not start Auri's windows together with Auri; they start the first time they are needed. |
| `--alongside` | Starts even while Orca is running. |
| `--remote-link-file FILE` | Joins a [Remote Access](remote-access.md#RemoteAccessLinkFile) session at start, by the link in FILE. |
| `--automation LEVEL` | What other programs may do with Auri: `off`, `observe` or `control`. See [below](#ControlSocket). |
| `--debug-logging` | [Debug mode](troubleshooting.md#DebugMode): writes what Auri does to the file `auri-debug.log`. |
| `--log-level LEVEL` | How much Auri writes to its log: `error`, `warn` (the default), `info`, `debug` or `trace`. |
| `--transcript FILE` | Writes what Auri presents, and what it decided not to say, to FILE. |

<a id="SafeMode"></a>

## Safe Mode

If your settings make Auri hard to use, start it with `auri --safe-mode`.
Auri then starts with the default settings and the default shortcuts, reads no configuration file, profile or dictionary, and saves nothing you change.
Your files are left as they are.
Start Auri normally again to go back to your settings.

<a id="CommandLineSubcommands"></a>

## Commands for the Running Auri

| Command | Description |
|---|---|
| `auri status` | Says whether Auri is running, how long, which speech it uses, whether its keys work, and the active program. |
| `auri quit` | Stops Auri, without asking. |
| `auri restart` | Stops Auri and starts it again, as it was started before. With `--debug`, in [debug mode](troubleshooting.md#DebugMode). |
| `auri menu` | Opens the Auri menu. |
| `auri settings` | Opens the settings. |
| `auri shortcuts` | Opens the Input Gestures dialog. |
| `auri version` | Says the version of this program and of the Auri that is running. |
| `auri automation status` | Says what programs may do with the running Auri. |
| `auri command list` | Lists every command, with its name and description. |
| `auri command describe ID` | Describes one command. |
| `auri command run ID` | Runs a command as if its key were pressed, and prints what Auri said. Add `--repeat 2` for a double press. Needs `--automation control`. |
| `auri output` | Prints what Auri said, each line with its number. `--follow` keeps printing as Auri speaks. Needs `--automation observe` or `control`. |
| `auri wait settled` | Waits until Auri has handled everything and has been quiet for a moment. `--speech-finished` also waits for speech to end. |

Most of them take `--json` to print what Auri answered as JSON.
Their output is plain lines, easy to read with a screen reader.

<a id="CommandLineConfig"></a>

## Configuration Commands

These need no running Auri, and never change a file.

| Command | Description |
|---|---|
| `auri config path` | Prints where the configuration file is. |
| `auri config check` | Says each problem in the configuration file, the shortcuts file and a translation of your own. Ends with exit code 1 when there is one. |
| `auri config show` | Prints every setting, its value, and whether it comes from the file. |
| `auri config default` | Prints a complete configuration file with every setting at its default, each with its description. |

<a id="CommandLineOther"></a>

## Other Commands

| Command | Description |
|---|---|
| `auri speech-test` | Speaks one sentence through Speech Dispatcher and reports how long it took. Does not start the screen reader. |
| `auri sound-test` | Plays Auri's sounds one after the other. |
| `auri update check` | Says whether there is a newer version of Auri. See [Updating Auri](installation.md#Updating). |
| `auri update install` | Installs the newest version, and downloads it first if that was not done yet. |
| `auri update download` | Only downloads it. |
| `auri recover` | Undoes a change to the keyboard left by an Auri that did not end cleanly, for example Caps Lock that no longer locks. |
| `auri wine setup [PREFIX]`, `auri wine unsetup [PREFIX]` | Puts Auri's helper in a Wine prefix, or takes it out. See [Windows Programs under Wine](applications.md#Wine). |
| `auri wine list` | Lists the Wine prefixes there are, those of Bottles, Steam, Lutris and Heroic among them. See [The Wine Prefixes Window](applications.md#WinePrefixes). |
| `auri wine run COMMAND` | Runs a command, such as a game from Steam, so that what it runs under Wine finds Auri. |
| `auri java status` | Lists the Java programs that run and says of each whether Auri reads it. See [Java Programs](applications.md#Java). |
| `auri java run COMMAND` | Runs a command so that the Java programs it starts have Auri's helper in them from their start. |
| `auri java attach PID` | Puts Auri's helper into the Java program with that process number, now. |
| `auri addon ...` | Installs, lists and removes [add-ons](add-ons.md#AddOnsCommandLine), and makes them: see [Writing Add-ons](https://github.com/whoknowsla/Auri/blob/main/docs/developer/writing-add-ons.md). |
| `auri desktop register`, `auri desktop unregister` | In MATE: makes Auri the desktop's screen reader, started as you sign in, or puts Orca back. |
| `auri login-screen status` | Says whether the login screen starts Auri. |
| `auri login-screen enable`, `disable`, `copy-settings FILE` | As the administrator: has the login screen start Auri, stop starting it, or use the settings in FILE. See [The Login Screen](installation.md#LoginScreen). |

<a id="ControlSocket"></a>

## Automation and the Control Socket

A running Auri listens on a socket that only your own user can use, `$XDG_RUNTIME_DIR/auri/control.sock`.
The commands above use it, and so can your own programs and scripts.
There is no network access to it.

What a program may do is chosen when you start Auri, with `--automation`:

| Level | Programs you run may |
|---|---|
| `off` (default) | ask whether Auri runs and its version, list its commands, open its menu and windows, stop it |
| `observe` | also read what Auri says, and wait for it |
| `control` | also run any of Auri's commands |

With `observe` or `control`, Auri says so once when it starts.
The level holds for every program of your user until Auri stops, so leave it off unless you need it.
At no level can a program change settings or shortcuts directly: that is left to Auri's own windows. With `control`, though, a program can run any command, and some commands change a setting, as their keys do.

<a id="EnvironmentVariables"></a>

## Environment Variables

| Variable | Effect |
|---|---|
| `AURI_BRAILLE=off` | Auri leaves BRLTTY's display alone. |
| `AURI_WINE=off` | Auri leaves Windows programs under Wine alone. |
| `AURI_JAVA=off` | Auri leaves Java programs alone. `AURI_JAVA=started` reads only those started with `auri java run`. |
| `AURI_ORCA_SERVICE=off` | Auri does not answer programs written for Orca. |
| `AURI_SESSION_TYPE` | `x11` or `wayland`: the kind of session, when Auri guesses wrong. |
| `BRLAPI_HOST`, `BRLAPI_AUTH` | Where BRLTTY is and its key file, as for any BRLTTY program. |
| `LOUIS_TABLE_PATH` | Where more liblouis braille tables are. |
