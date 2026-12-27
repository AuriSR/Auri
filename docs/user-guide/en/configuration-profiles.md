<a id="ConfigurationProfiles"></a>

# Configuration Profiles

Sometimes you want different settings in different situations: a slower voice in one program, more formatting while you proofread.
Configuration profiles let you do this, as in NVDA.

A profile holds only the settings you changed while editing it.
Everything else comes from your normal configuration.
A profile can be activated by hand, or by a trigger: when you switch to a certain program, or while say all reads.

Most settings can be different in a profile.
These are always taken from the normal configuration: the General, Remote Access and Auri Agent categories, the Screen Curtain settings, whether the speech viewer opens when Auri starts, and in the Keyboard and Mouse category the Auri keys and whether Auri takes keys at all.

<a id="ProfilesDialog"></a>

## The Configuration Profiles Dialog

Open it with Auri+Control+P, or with "Configuration profiles..." in the [Auri menu](getting-started.md#AuriMenu).

The list shows "(normal configuration)" and your profiles.
After each active profile, Auri says how it is active: "Work (editing, manual)", "Gedit (triggered)".
When the dialog opens, the profile you are editing is chosen.

* Manual activate, or Manual deactivate for a profile that is active: see below. Enter on the list does the same. The dialog then closes.
* New: creates a profile.
* Rename, or F2: renames the chosen profile.
* Delete, or the Delete key: deletes the chosen profile after asking.
* Triggers...: opens the Profile Triggers dialog.
* Temporarily disable all triggers: a check box.
* Close, or Escape.

The Applications key or Shift+F10 on the list opens a context menu with the same actions.

<a id="ProfilesCreating"></a>

## Creating a Profile

Press New.
In the New Profile dialog, type the name in "Profile name:", and under "Use this profile for:" choose one of:

* Manual activation: you activate the profile yourself.
* Current application: the profile is active while you are in the program you came from, for example "Current application (gedit)".
* Say all: the profile is active while say all reads.

If you have not typed a name, choosing a trigger fills one in.
If the trigger already has a profile, Auri warns you that it will be moved to the new one.
For a profile with manual activation, Auri asks whether to activate it now, so that you can edit it.

<a id="ProfilesManual"></a>

## Manual Activation

Choose a profile and press Manual activate.
Its settings are then in force, over any triggered profiles, and every setting you change is saved in it.
Settings the profile does not hold still come from the triggered profiles and the normal configuration.
To go back, choose it again and press Manual deactivate.
Only one profile can be activated by hand at a time.

<a id="ProfilesTriggers"></a>

## Triggers

The Triggers... button opens the Profile Triggers dialog.
Its list shows the triggers: the current program, the programs that have a profile, and say all.
Choose a trigger, then choose its profile in the Profile list, or "(normal configuration)" for none.

* A program's profile is in force before Auri says anything in that program. Programs are known by the name they give on the accessibility bus.
* The say all profile is in force for any kind of say all: of the caret, of browse mode, of a page that loaded, of a table's row or column, and of the Auri Cursor. It ends when say all ends, however it ends.

Several triggered profiles can be active together; the one triggered last wins.
Switching profiles says nothing.

While one of Auri's own windows has the focus, such as the settings, triggers wait: the profile of the program you came from stays in force, and that is the profile you edit.

<a id="ProfilesEditing"></a>

## Editing a Profile

Every setting you change goes into the profile on top:

* the profile you activated by hand, if there is one;
* otherwise the profile triggered last;
* otherwise the normal configuration.

The title of the settings window names the profile you are editing, for example "Auri Settings: Speech (Gedit)", or "(normal configuration)".
When you choose another category and the profile changes, Auri says "Editing profile Gedit".
Changes made by commands, such as the synth settings ring, go into the same profile.

Every change is saved at once.
Unlike NVDA, there is no "Save configuration" and no "Revert to saved configuration".

To edit the say all profile, activate it by hand first.

<a id="ProfilesDisablingTriggers"></a>

## Temporarily Disabling Triggers

Check "Temporarily disable all triggers" in the Configuration Profiles dialog to stop triggered profiles from switching, for example while you edit your normal configuration.
This lasts until Auri is restarted.

<a id="ProfilesCommands"></a>

## Profile Commands

| Name | Key | Description |
|---|---|---|
| Configuration profiles | Auri+Control+P | Shows the Configuration Profiles dialog. |
| Temporarily disable all triggers | none | Turns triggers off and on: "Configuration profile triggers disabled". |
| Report the configuration profile | none | Says which profile is active: "Gedit configuration profile active", "normal configuration profile active". |

Each profile also has its own command in the Input Gestures dialog, in the Configuration profiles category: "Activates or deactivates the Work configuration profile".
Give it a key to switch that profile on and off from anywhere: "Work profile activated", "Work profile deactivated".
The key stays with the profile when you rename it, and is removed when you delete the profile.

<a id="ProfilesFiles"></a>

## Profile Files

Profiles are kept beside the configuration file: each profile in `~/.config/auri/profiles/` as a file of its own, and the triggers in `~/.config/auri/profile-triggers.toml`.
"Reset configuration to factory defaults" in the Auri menu also deactivates every profile, but does not delete them.
In [safe mode](command-line.md#SafeMode) no profile is read.
