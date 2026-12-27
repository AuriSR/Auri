# Security

Auri reads everything on the screen, takes keys from the whole desktop and can
act in other programs. A fault in it can matter more than a fault in most
applications.

## Reporting a fault

Please do not open a public issue. Use GitHub's private report instead:
[Report a vulnerability](https://github.com/whoknowsla/Auri/security/advisories/new).
Say what can be done with it, how to see it, and which version of Auri and
which desktop you used. Do not send real passwords or private text, also not
in a log.

You will get an answer within a week. Once a corrected release is out, the
report is published, with your name if you want that.

## Which versions get corrections

The latest release.

## What counts

- Text of a protected field in speech, braille, a log, a transcript, or in
  the answer to another program.
- A program that gets more from Auri's control socket than its level allows,
  or that acts through it unnoticed.
- Another user of the computer, or a program that is not Auri, getting keys
  from `auri-inputd` or sending keys through it.
- Something of the session that can be read or used while the screen is
  locked, or from the login screen.
- Another computer that gets into a Remote Access session without its key.
- A release that is not what its checksum says.

How Auri protects these things is described in
[docs/developer/security.md](docs/developer/security.md). Add-ons run with
your rights and are not confined; an add-on that does harm is a fault of the
add-on, unless it could do so without having been installed by you.
