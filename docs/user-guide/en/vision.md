<a id="Vision"></a>

# Vision

Auri is made for people who use speech and braille, but it can also help someone who looks at the screen beside you.
Both features below work in an X11 session and, in a Wayland session, on GNOME, KDE Plasma and sway. What is different there is [below](#VisionWayland).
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
This is the case on some virtual machines, whose graphics card has no colors to set.

<a id="VisionWayland"></a>

## In a Wayland Session

Visual Highlight draws its frames on GNOME, KDE Plasma and sway. Other desktops do not tell where a window is, so there are frames only in programs written for X11, if there are any at all.

* Frames are drawn in the window in front.
* On GNOME there are no frames in what GNOME shows itself: the top bar, its menus and the overview.
* In the menus of programs that use GTK 4, the frame is a little too low and too far to the right, because the program tells the place so.

Screen Curtain is made in the way the desktop has for it:

* GNOME and sway make the colors of the screen black, as in an X11 session. GNOME cannot do that with every graphics card: Auri then says "Could not enable screen curtain". On sway Auri lays a black sheet over the screen in that case.
* On KDE Plasma, Auri lays a black sheet over the whole screen, above all windows, panels and notifications. The mouse pointer can still be seen on it, and Plasma's lock screen is above it.
* Other desktops have one of these ways or none.

Behind a black sheet the screen is black in pictures too. KDE Plasma leaves the sheet out of them from version 6.6 on, so that [content recognition](content-recognition.md#ContentRecognition) goes on working. Elsewhere Auri says: "Content recognition is unavailable while Screen Curtain is enabled on this system. Please disable Screen Curtain and try again."
