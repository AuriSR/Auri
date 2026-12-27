#!/usr/bin/env python3
"""Whether the screen of the session's X server is black: the gamma ramps of
every CRTC that has ramps all zero ("black"), or not ("shown"). The Screen
Curtain sets them so. Run only inside the isolated session."""
import sys
from Xlib import display
from Xlib.ext import randr

d = display.Display()
black = []
for number in range(d.screen_count()):
    for crtc in randr.get_screen_resources_current(d.screen(number).root).crtcs:
        if randr.get_crtc_gamma_size(d, crtc).size:
            ramps = randr.get_crtc_gamma(d, crtc)
            black.append(not any(ramps.red) and not any(ramps.green) and not any(ramps.blue))
print(sys.argv[1] if len(sys.argv) > 1 else "", "black" if black and all(black) else "shown")
