# Applications as they are: Pluma, LibreOffice, a chat program.

# Pluma: rows of GTK 3's list of files, a place of the side bar, the fields of the Replace dialog, the status
# bar read from it; its find bar in Turkish; line indentation by speech and tones, also in Turkish.
pluma() { needs pluma || return; steps "$CURRENT" "$1" e2e/harness/pluma.sh; said "$CURRENT"; }
add pluma APP_START_DELAY=4 pluma pluma
with_config() { local c; c="$(config "$1")"; AURI_CONFIG="$c" "${@:2}"; }
TURKISH=$'[general]\nlanguage = "tr"\n'; INDENTATION=$'[formatting]\nline_indentation = "speech-and-tones"\n'
add tr_pluma_find APP_START_DELAY=4 KEY_DELAY=0.8 with_config "$TURKISH" pluma pluma_find
add pluma_indentation KEYMAP=indentation_keymap PLUMA_AUTO_INDENT=1 APP_START_DELAY=4 with_config "$INDENTATION" pluma pluma_indentation
add tr_pluma_indentation KEYMAP=indentation_keymap PLUMA_AUTO_INDENT=1 APP_START_DELAY=4 with_config "$TURKISH$INDENTATION" pluma pluma_indentation

# Messages of a chat program (a stand-in for Pidgin's window), that somebody is typing, and what is neither.
chat() { steps chat chat python3 e2e/fixtures/chat.py; said chat; }
add chat KEY_DELAY=1.2 with_config "$QUIET_TOML" chat
# The same of a channel of Konversation (a stand-in, built with Qt), whose text is read with the arrows as well.
channel_qt6() { steps channel_qt6 channel_qt6 python3 e2e/fixtures/qt6_channel.py; said channel_qt6; }
add channel_qt6 KEY_DELAY=1.2 with_config "$QUIET_TOML" channel_qt6

# LibreOffice through GTK 3, on the documents of e2e/fixtures/libreoffice/ with a new profile. Writer:
# formatting, misspelled words, the spelling dialog, links, comments, lists, tables; browse mode; chapters;
# tables with headings and over two pages. Calc: cells, formulas, comments, ranges, sheets. Impress.
needs_libreoffice() {
  needs soffice || return
  compgen -G '/usr/lib*/libreoffice/program/libvclplug_gtk3lo.so' >/dev/null || compgen -G '/opt/libreoffice*/program/libvclplug_gtk3lo.so' >/dev/null \
    || { skip "$CURRENT: LibreOffice has no GTK 3 toolkit here"; return 1; }
}
libreoffice() { needs_libreoffice || return; steps "$CURRENT" "$CURRENT" e2e/harness/libreoffice.sh "$1"; said "$CURRENT"; }
for a in writer browse chapters tables calc impress; do add "libreoffice_$a" APP_START_DELAY=6 KEY_DELAY=1 SETTLE=1 libreoffice "$a"; done
