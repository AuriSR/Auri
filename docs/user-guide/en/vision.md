<a id="Vision"></a>

# Vision

Auri is made for people who use speech and braille, but it can also help someone who looks at the screen beside you.
Both features below work in an X11 session only. In a Wayland session no program may draw over the others or change the colors of the screen.
Their settings are in the [Vision and OCR](settings.md#settings-vision) category.

<a id="VisualHighlight"></a>

## Visual Highlight

Visual Highlight draws frames on the screen around where you are, in NVDA's colours:

* Dashed blue: the object that has the focus.
* Solid pink: the navigator object, the object the [Auri Cursor](auri-cursor.md#AuriCursor) is on.
* Solid blue: the focus and the navigator object together, when they are on the same object, as they mostly are.
* Thin yellow: the browse mode cursor, the character your reading position is on in [browse mode](browse-mode.md#BrowseMode).

Frames move as soon as what they are around changes.
The frames do not cover anything and every click goes through them.

Turn it on with [Enable Highlighting](settings.md#visual_highlight.enabled) in the Vision category.
Then [Highlight system focus](settings.md#visual_highlight.focus), [Highlight navigator object](settings.md#visual_highlight.navigator) and [Highlight browse mode cursor](settings.md#visual_highlight.browse_mode) choose which frames are drawn; all three are on by default.
These settings can be different in each [configuration profile](configuration-profiles.md#ConfigurationProfiles).

<a id="ScreenCurtain"></a>

## Screen Curtain

Screen Curtain makes the screen completely black while Auri goes on reading it.
Nobody can look over your shoulder, and every program works as before.
The curtain also covers a monitor plugged in later, and no window can appear above it.

| Name | Key | Description |
|---|---|---|
| Screen curtain | Auri+Control+Escape | Pressed once, the screen is black until Auri ends: "Temporary Screen curtain, enabled until next restart". Pressed twice, the screen stays black, also after Auri starts again: "Screen curtain enabled". Pressed while the curtain is on, the screen shows again: "Screen curtain disabled". |
| Report screen curtain state | none | Says whether the curtain is on. |

Before the screen goes black, Auri shows a warning and asks whether to continue; No is the default.
Uncheck "Always show a warning when enabling Screen Curtain" in the warning, and answer Yes, if you do not want to be asked again.
By default a sound is played as the curtain goes on and off.

The settings are in the [Vision and OCR](settings.md#settings-vision) category:

* [Make screen black](settings.md#screen_curtain.enabled): the curtain is on from the moment Auri starts. The change takes effect when you press OK or Apply.
* [Always show a warning when enabling Screen Curtain](settings.md#screen_curtain.warn_on_load), on by default.
* [Play sound when toggling Screen Curtain](settings.md#screen_curtain.play_toggle_sounds), on by default.

These settings are the same in every configuration profile.

Auri makes sure the screen is never left black by mistake.
While the curtain is on, a program that changes the colours of the screen, such as a night light, is overruled within a second.
If Auri is ended in any way, a small helper process shows the screen again.
If even that helper was killed, the next time Auri starts it shows the screen again.

Where the screen cannot be made black, Auri says "Screen curtain not available" or "Could not enable screen curtain".
This is the case in a Wayland session.
