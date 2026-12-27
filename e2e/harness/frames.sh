#!/usr/bin/env bash
# The frames of Auri's visual highlight that are on the screen: each one's
# name and where its window is, counted from the top left corner of the
# active window, so that where the window manager put that window does not
# count. Prints "none" when there is none. Run only inside the isolated session.
# usage: frames.sh WORD
set -u
geometry() { xdotool getwindowgeometry --shell "$1" | sed -n 's/^\(X\|Y\|WIDTH\|HEIGHT\)=\([0-9-]*\)$/\1=\2/p'; }
AX=0; AY=0
if active="$(xdotool getactivewindow 2>/dev/null)"; then eval "$(geometry "$active")"; AX=$X; AY=$Y; fi
{
  for id in $(xdotool search --onlyvisible --name '^Auri highlight: ' 2>/dev/null); do
    name="$(xdotool getwindowname "$id")"; eval "$(geometry "$id")"
    echo "${1:-} ${name#Auri highlight: } at $((X - AX)),$((Y - AY)) size ${WIDTH}x${HEIGHT}"
  done
} | sort | grep . || echo "${1:-} none"
