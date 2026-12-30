<a id="Troubleshooting"></a>

# Troubleshooting

<a id="TroubleshootingSilent"></a>

## When Auri Says Nothing

* Check that Auri runs: `auri status` in a terminal. If it does not, start it with `auri`.
* Speech may be turned off. Auri+S goes through the speech modes: talk, on-demand, off and beeps. Auri always starts in talk.
* The program may be in sleep mode, in which Auri says nothing of it. Press Auri+Shift+S (laptop: Auri+Shift+Z) there to wake it.
* Auri says nothing about what it cannot read: it does not guess.
* A program built on Chromium, such as Chrome, Edge or an Electron program, that was started before Auri cannot be read. Auri tells you so when it starts: "... is not accessible because it was started before Auri. Close it and start it again."
* A program that offers no accessibility information is read only by its window title. See [Windows Without Accessibility](applications.md#WindowsWithoutAccessibility).

<a id="TroubleshootingKeys"></a>

## When Auri's Keys Do Nothing

* While another program holds the whole keyboard, such as an open menu, a password prompt or a screen locker, Auri's keys cannot reach Auri.
* Both Shift keys together with Escape is the emergency chord: Auri lets go of the keyboard at once and says "Keyboard released. Auri commands are off until Auri is restarted". It still announces the focus. Start Auri again to get its keys back.
* In a Wayland session, Auri's keys need its key helper, `auri-inputd`. Without it Auri says "Auri keyboard commands are not available: the key helper, auri-inputd, is not installed or not running", and keeps announcing the focus. See [Installing Auri](installation.md#Installing) for the key helper. As soon as the helper runs, Auri says "Auri commands are on".
* If Auri was killed while Caps Lock was the Auri key, Caps Lock may no longer lock. `auri recover` puts it right; Auri also does it by itself the next time it starts.

<a id="TroubleshootingBusLost"></a>

## Accessibility Bus Lost

Auri learns everything about programs through the accessibility bus.
If its connection to the bus breaks, Auri says "Accessibility connection lost", and tries again: after half a second, then waiting longer each time, up to ten seconds.
Its own keys still work meanwhile.
When it is connected again, Auri says "Accessibility connection restored" and tells you where you are.

This usually happens when one program on the bus stops reading what is sent to it: the bus then disconnects many programs at once.
After the connection is back, Auri writes who was on the bus to `accessibility-bus-lost.txt` in its state folder, `~/.local/state/auri/`.
The file can help you find the program that caused it.

If the bus itself is broken for every program, you can start it again without restarting the computer:

`systemctl --user restart at-spi-dbus-bus.service`

Auri connects to the new bus by itself.
Programs that were started before that need to be started again.

<a id="TroubleshootingSpeech"></a>

## Speech Server Not Reachable

Auri normally speaks through Speech Dispatcher.
If Speech Dispatcher cannot be reached when Auri starts, Auri speaks with eSpeak NG by itself, as NVDA falls back to eSpeak NG, and the log says why.
Auri ends only if neither can speak; it then ends with exit code 4.

* `auri speech-test` speaks one sentence through Speech Dispatcher and tells you whether that works.
* Press Auri+Control+S to [choose another synthesizer](speech.md#SelectSynthesizer), for example eSpeak NG in Auri itself, which needs no speech server.
* If you choose a synthesizer that cannot start, the one before keeps speaking and says "Could not load the eSpeak NG synthesizer." (or the name of the one that failed).

<a id="DebugMode"></a>

## Debug Mode

When something goes wrong again and again, debug mode records what Auri did, so that you or somebody who helps you can find out why.

1. Press Auri+Q, choose "Restart in debug mode" and press Enter. In a terminal, `auri restart --debug` does the same.
2. Auri starts again and says "Debug mode", and where the file is.
3. Do what goes wrong.
4. Press Auri+Q, choose "Restart" and press Enter. Auri is in its normal mode again, and the file is complete.

The file is called `auri-debug.log`. It is in `~/.local/state/auri/`, or in the folder you chose under [Folder for the debug log](settings.md#general.debug_log_folder) in the General settings. When Auri cannot save it there, it uses `~/.local/state/auri/`, and says so when it starts. The file from the time before is kept as `auri-debug.old.log`.

The file says which events came from the programs, which commands ran, what kind of object had the focus, when Auri spoke and why it stayed silent. It does not hold the text on your screen, what Auri said or what you typed. It does name the programs you used and the settings you changed, though not what you set them to.

There is no debug mode on the login screen.

<a id="TroubleshootingLogs"></a>

## Logs

Auri writes its log to standard error.
By default it logs only warnings and errors; `--log-level info` or `--log-level debug` logs more.

* Started by its systemd user unit (see [Starting Auri After You Sign In](installation.md#StartAfterSignIn)), the log goes to the journal: `journalctl --user -u auri.service`.
* Started from a terminal, the log appears in the terminal. Because a new Auri takes the place of the one running, you can start one from a terminal at any time, for example `auri --log-level debug 2> ~/auri.log`, to keep a log in a file.

<a id="TroubleshootingFiles"></a>

## Where Files Are

Auri's settings are in `~/.config/auri/` (or `$XDG_CONFIG_HOME/auri/`):

* `config.toml`: your settings. It holds only what differs from the defaults, and can be edited by hand.
* `keymap.toml`: the shortcuts you changed.
* `profiles/` and `profile-triggers.toml`: your [configuration profiles](configuration-profiles.md#ProfilesFiles).
* `dictionaries/` and `symbols-LANGUAGE.dic`: your speech dictionaries and symbols.
* `translations/`: a [translation](https://github.com/whoknowsla/Auri/blob/main/docs/developer/translating.md) of Auri that you work on yourself.
* `addons/` and `addons-state.toml`: your [add-ons](add-ons.md#AddOnsFiles) and their settings.

What Auri remembers between runs is in `~/.local/state/auri/` (or `$XDG_STATE_HOME/auri/`):

* `config.last-good.toml`: a copy of the last configuration file that was read without any problem.
* `accessibility-bus-lost.txt`: who was on the bus when the connection was last lost.
* `remote/`: Remote Access's last connection, the trusted fingerprints, and the certificate of a server hosted here.

`auri config path` prints where the configuration file is.

<a id="TroubleshootingConfig"></a>

## Problems in the Configuration File

Nothing in the configuration file can keep Auri from starting and speaking.
A value that is wrong costs only its own setting, which takes its default, and Auri says once at start: "The configuration file has 2 problems. Run auri config check to hear them".
`auri config check` then says each problem.
A file that cannot be read at all is renamed to `config.toml.broken-` followed by the time, never deleted, and the defaults are used.

<a id="ExitCodes"></a>

## Exit Codes

When Auri itself ends, its exit code says why:

| Code | Meaning |
|---|---|
| 0 | Auri ended normally. |
| 2 | A wrong option, or Auri was started as root. |
| 3 | Auri is already running, and the running one could not be stopped. |
| 4 | Nothing can speak: neither Speech Dispatcher nor eSpeak NG. |
| 5 | The accessibility bus cannot be reached. |
| 6 | Orca is running. Use `--alongside` to start anyway. |

The commands that talk to the running Auri end with these codes:

| Code | Meaning |
|---|---|
| 0 | Done. |
| 1 | Failed. |
| 2 | A wrong option, or an unknown command. |
| 8 | Auri is not running. |
| 9 | Not allowed: start Auri with a higher `--automation` level. |
| 10 | Timed out. |
| 11 | Auri is busy, not responding, or does not offer this. |

<a id="ResettingConfiguration"></a>

## Resetting the Configuration

* To try Auri without your settings, start it in [safe mode](command-line.md#SafeMode). Nothing is changed.
* To put every setting back to its default, choose "Reset configuration to factory defaults" in the Auri menu and answer Yes. Auri says "Configuration restored to factory defaults". This also deactivates every configuration profile, but keeps your profiles and your shortcuts.
* To put your shortcuts back, use "Reset to factory defaults" in the Input Gestures dialog.
* To start completely afresh, stop Auri and move the folder `~/.config/auri/` somewhere else. Auri starts with the defaults, and you can copy back what you want to keep.
