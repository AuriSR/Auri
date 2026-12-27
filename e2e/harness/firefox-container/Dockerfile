# Firefox for the scenarios, which then need none on the host.
# GTK 4 is there for Auri's interface (auri-ui), whose windows the browse mode scenarios use.
FROM archlinux:latest
RUN pacman -Syu --noconfirm --needed firefox gtk4 at-spi2-core xorg-server-xvfb dbus xdotool i3-wm ttf-dejavu python util-linux procps-ng && pacman -Scc --noconfirm
RUN useradd -m -u 1000 tester
USER tester
WORKDIR /work
