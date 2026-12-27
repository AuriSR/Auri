#!/usr/bin/env python3
"""A list of networks as `nmtui-connect` draws it, with the library that one
is drawn with (newt): how strong each is, in blocks, and beside the list a
scroll bar whose blocks stand in the rows of the networks. The networks are
made up."""
import locale

import snack

NETWORKS = [
    ("Wired connection 1", ""),
    ("Homenest", "▂▄▆_"),
    ("Office visitor", "▂▄▆_"),
    ("Library Wifi", "▂▄▆█"),
    ("attic", "▂▄▆█"),
    ("Cafe-Wifi", "▂▄__"),
    ("Tv-Salon", "▂▄__"),
    ("Someone's Phone Hotspot", "▂▄__"),
    ("Roof-Annex", "▂___"),
    ("RoofGroup-Guest", "▂___"),
    ("Garden", "▂___"),
    ("Workshop", "▂___"),
]

locale.setlocale(locale.LC_ALL, "")
screen = snack.SnackScreen()
listed = snack.Listbox(height=8, scroll=1)
for name, strength in NETWORKS:
    listed.append(f"  {name:<24} {strength}".ljust(36), name)
buttons = snack.Grid(1, 2)
buttons.setField(snack.CompactButton("Activate"), 0, 0, anchorTop=1, padding=(0, 0, 0, 5))
buttons.setField(snack.CompactButton("Quit"), 0, 1)
form = snack.GridForm(screen, "", 2, 1)
form.add(listed, 0, 0, padding=(0, 0, 2, 0))
form.add(buttons, 1, 0)
form.addHotKey("ESC")
form.run()
screen.finish()
