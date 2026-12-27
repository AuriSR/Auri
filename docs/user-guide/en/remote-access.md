<a id="RemoteAccess"></a>

# Remote Access

With Remote Access you can control another computer, or let someone control yours, to give or get help.
Auri speaks NVDA's Remote Access protocol: the other computer can run NVDA on Windows, NVDA on Linux, or Auri.
The two computers meet on a relay server: a public one, one on your network, or one Auri hosts on your computer.

One computer is the controlling computer (in the settings file, the leader): its keyboard works the other computer, and it hears what the other computer's screen reader says.
The other is the controlled computer (the follower).

<a id="RemoteAccessGettingStarted"></a>

## Getting Started

Remote Access is off by default, for your security.
Turn on [Enable Remote Access](settings.md#remote.enabled) in the [Remote Access category](settings.md#settings-remote) of the settings.
While it is off, its commands say "Action unavailable when Remote Access is disabled".
Turning it off ends a session that is going on.

<a id="RemoteAccessConnecting"></a>

## Connecting

Press Auri+Alt+R, or choose Connect... in the Remote Access submenu of the Auri menu.
The "Connect to Another Computer" dialog opens, filled in with the connection you made last:

* Mode: "Allow this computer to be controlled", or "Control another computer".
* Server: "Use existing", or "Host locally".
* Host: the address of the server, as host or host:port. For Host locally, Port instead.
* Key: the key of the session. Both computers must use the same key.
* Generate Key: asks the server for a new key.
* OK and Cancel.

When connected as the controlled computer, Auri says "Connected as controlled computer".
When connected as the controlling computer, it says "Connected".
Press Auri+Alt+R again to disconnect.
On the controlled computer, Auri first asks "Are you sure you want to disconnect from the Remote Access session?", unless [Confirm before disconnecting when controlled](settings.md#remote.confirm_disconnect_as_follower) is off.

<a id="RemoteAccessHostLocally"></a>

## Hosting a Server on This Computer

With "Host locally", Auri runs the relay server itself, on port 6837 unless you choose another, on every address of the computer.
Auri joins it by itself, and the other computer connects to your computer's address.
The other computer must be able to reach yours on that port.
A key generated for a server hosted here is seven digits long.

<a id="RemoteAccessCertificates"></a>

## Server Certificates

Connections are encrypted.
If a server's certificate cannot be verified, Auri shows NVDA's security warning with the server's fingerprint and asks "Continue connecting anyway?".
If you answer Yes, Auri trusts that fingerprint for that server from then on.
"Delete all trusted fingerprints" in the Remote Access settings makes Auri forget them all, after asking.

<a id="RemoteAccessUsing"></a>

## Using a Session

On the controlling computer:

* Auri+Alt+Tab switches the keyboard between the two computers: "Controlling remote computer", "Controlling local computer".
* While you control the other computer, every key goes there, the Auri key and its shortcuts too. Only Auri+Alt+Tab, and Control+Alt+Delete, stay on your computer.
* You hear what the other computer says, in its language, with its beeps and its browse mode and focus mode sounds.
* Mute remote silences the other computer here; choose it again to hear it.
* With [Mute when controlling the local computer](settings.md#remote.mute_on_local_control), the other computer is muted while your keyboard works your own computer: "Muted remote", "Unmuted remote".
* If nobody is left to control, or the connection is lost, the keyboard comes back to your computer by itself.

On the controlled computer, the keys sent from the other computer are typed here, and everything Auri says is also sent there, with its sounds.

Both computers can share the clipboard:

* Send clipboard sends the text on your clipboard to the other computer: "Clipboard sent".
* A clipboard sent from the other computer is put on yours: "Clipboard received".

Copy link puts a link to the session on the clipboard, to send to the other person.

<a id="RemoteAccessBraille"></a>

## Braille in a Session

Braille is shared as NVDA shares it.
While you control another computer, your braille display shows what the other computer shows, and its keys and braille keyboard work there.
A controlled computer writes for the smallest of the displays of the computers controlling it, and their display keys work on it.

<a id="RemoteAccessKeys"></a>

## Remote Access Keys

| Name | Key | Description |
|---|---|---|
| Toggle Remote Access | Auri+Alt+R | Opens the Connect dialog, or disconnects. |
| Switch control between local and remote computer | Auri+Alt+Tab | Switches whether the keyboard controls the local or remote computer. |
| Connect to another computer | none | Opens the Connect dialog. |
| Disconnect Remote Access | none | Ends the session. |
| Mute remote | none | Mutes or unmutes the speech of the remote computer. |
| Send clipboard | none | Sends the text on the clipboard to the remote computer. |
| Copy link | none | Copies a link to the session to the clipboard. |
| Send control+alt+delete | none | Sends Control+Alt+Delete to a controlled Windows computer. |

The same actions are in the Remote Access submenu of the Auri menu, with Settings..., which opens the Remote Access settings.
What cannot be done at the moment is shown as unavailable.
A controlled Auri cannot receive Control+Alt+Delete: that key is Windows' own.

<a id="RemoteAccessSettings"></a>

## Remote Access Settings

The [Remote Access category](settings.md#settings-remote) holds NVDA's settings, with NVDA's defaults:

* [Enable Remote Access](settings.md#remote.enabled), off.
* [Confirm before disconnecting when controlled](settings.md#remote.confirm_disconnect_as_follower), on.
* [Mute when controlling the local computer](settings.md#remote.mute_on_local_control), off.
* [Automatically connect after Auri starts](settings.md#remote.autoconnect), off, with its [Mode](settings.md#remote.mode), [Server](settings.md#remote.server), [Host](settings.md#remote.host) or [Port](settings.md#remote.port), and [Key](settings.md#remote.key).
* Delete all trusted fingerprints.

These settings are the same in every configuration profile.

<a id="RemoteAccessLinkFile"></a>

## Joining a Session at Start

NVDA's "Copy link" gives a link of the form `nvdaremote://host:port?key=...&mode=master` (or `mode=slave`).
To join such a session when Auri starts, save the link in a file and start Auri with `auri --remote-link-file FILE`; with `-` in place of a file name, the link is read from standard input.
The link is never given on the command line itself, because every user of the computer can read command lines, and the key in the link lets anyone into the session.
