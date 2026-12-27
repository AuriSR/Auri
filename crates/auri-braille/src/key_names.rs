//! The names of BRLTTY's commands, as BrlAPI's constants name them
//! (`brlapi_constants.h`, BRLTTY 6.9) and NVDA's BRLTTY driver names its
//! gestures: `br(brltty):fwinlt`, `br(brltty):route`. Where two constants
//! have one value, the later one's name is kept, as NVDA's table keeps it.
//! The commands that pass raw keyboard keys and the typed dots are not
//! here: those are no gestures.

/// The source of the gestures of a display BRLTTY drives, as NVDA writes it.
pub const SOURCE: &str = "br(brltty)";

/// A BrlAPI key code's type: a command.
const TYPE_CMD: u32 = 0x2000_0000;

/// The commands without an argument: the argument in block 0, and the name.
const PLAIN: &[(u16, &str)] = &[
    (0x01, "lnup"),
    (0x02, "lndn"),
    (0x03, "winup"),
    (0x04, "windn"),
    (0x05, "prdifln"),
    (0x06, "nxdifln"),
    (0x07, "attrup"),
    (0x08, "attrdn"),
    (0x09, "top"),
    (0x0a, "bot"),
    (0x0b, "top_left"),
    (0x0c, "bot_left"),
    (0x0d, "prpgrph"),
    (0x0e, "nxpgrph"),
    (0x0f, "prprompt"),
    (0x10, "nxprompt"),
    (0x11, "prsearch"),
    (0x12, "nxsearch"),
    (0x13, "chrlt"),
    (0x14, "chrrt"),
    (0x15, "hwinlt"),
    (0x16, "hwinrt"),
    (0x17, "fwinlt"),
    (0x18, "fwinrt"),
    (0x19, "fwinltskip"),
    (0x1a, "fwinrtskip"),
    (0x1b, "lnbeg"),
    (0x1c, "lnend"),
    (0x1d, "home"),
    (0x1e, "back"),
    (0x1f, "return"),
    (0x20, "freeze"),
    (0x21, "dispmd"),
    (0x22, "sixdots"),
    (0x23, "slidewin"),
    (0x24, "skpidlns"),
    (0x25, "skpblnkwins"),
    (0x26, "csrvis"),
    (0x27, "csrhide"),
    (0x28, "csrtrk"),
    (0x29, "csrsize"),
    (0x2a, "csrblink"),
    (0x2b, "attrvis"),
    (0x2c, "attrblink"),
    (0x2d, "capblink"),
    (0x2e, "tunes"),
    (0x2f, "autorepeat"),
    (0x30, "autospeak"),
    (0x31, "help"),
    (0x32, "info"),
    (0x33, "learn"),
    (0x34, "prefmenu"),
    (0x35, "prefsave"),
    (0x36, "prefload"),
    (0x37, "menu_first_item"),
    (0x38, "menu_last_item"),
    (0x39, "menu_prev_item"),
    (0x3a, "menu_next_item"),
    (0x3b, "menu_prev_setting"),
    (0x3c, "menu_next_setting"),
    (0x3d, "mute"),
    (0x3e, "spkhome"),
    (0x3f, "say_line"),
    (0x40, "say_above"),
    (0x41, "say_below"),
    (0x42, "say_slower"),
    (0x43, "say_faster"),
    (0x44, "say_softer"),
    (0x45, "say_louder"),
    (0x46, "switchvt_prev"),
    (0x47, "switchvt_next"),
    (0x48, "csrjmp_vert"),
    (0x49, "paste"),
    (0x4a, "restartbrl"),
    (0x4b, "restartspeech"),
    (0x4c, "offline"),
    (0x4d, "shift"),
    (0x4e, "upper"),
    (0x4f, "control"),
    (0x50, "meta"),
    (0x51, "time"),
    (0x52, "menu_prev_level"),
    (0x53, "aspk_sel_line"),
    (0x54, "aspk_sel_char"),
    (0x55, "aspk_ins_chars"),
    (0x56, "aspk_del_chars"),
    (0x57, "aspk_rep_chars"),
    (0x58, "aspk_cmp_words"),
    (0x59, "speak_curr_char"),
    (0x5a, "speak_prev_char"),
    (0x5b, "speak_next_char"),
    (0x5c, "speak_curr_word"),
    (0x5d, "speak_prev_word"),
    (0x5e, "speak_next_word"),
    (0x5f, "speak_curr_line"),
    (0x60, "speak_prev_line"),
    (0x61, "speak_next_line"),
    (0x62, "speak_frst_char"),
    (0x63, "speak_last_char"),
    (0x64, "speak_frst_line"),
    (0x65, "speak_last_line"),
    (0x66, "desc_curr_char"),
    (0x67, "spell_curr_word"),
    (0x68, "route_curr_locn"),
    (0x69, "speak_curr_locn"),
    (0x6a, "show_curr_locn"),
    (0x6b, "clip_save"),
    (0x6c, "clip_restore"),
    (0x6d, "brlucdots"),
    (0x6e, "brlkbd"),
    (0x6f, "unstick"),
    (0x70, "altgr"),
    (0x71, "gui"),
    (0x72, "brl_stop"),
    (0x73, "brl_start"),
    (0x74, "spk_stop"),
    (0x75, "spk_start"),
    (0x76, "scr_stop"),
    (0x77, "scr_start"),
    (0x78, "selectvt_prev"),
    (0x79, "selectvt_next"),
    (0x7a, "prnbwin"),
    (0x7b, "nxnbwin"),
    (0x7c, "touch_nav"),
    (0x7d, "speak_indent"),
    (0x7e, "aspk_indent"),
    (0x7f, "refresh"),
    (0x80, "indicators"),
    (0x81, "txtsel_clear"),
    (0x82, "txtsel_all"),
    (0x83, "host_copy"),
    (0x84, "host_cut"),
    (0x85, "host_paste"),
    (0x86, "gui_title"),
    (0x87, "gui_brl_actions"),
    (0x88, "gui_home"),
    (0x89, "gui_back"),
    (0x8a, "gui_dev_settings"),
    (0x8b, "gui_dev_options"),
    (0x8c, "gui_app_list"),
    (0x8d, "gui_app_menu"),
    (0x8e, "gui_app_alerts"),
    (0x8f, "gui_area_actv"),
    (0x90, "gui_area_prev"),
    (0x91, "gui_area_next"),
    (0x92, "gui_item_frst"),
    (0x93, "gui_item_prev"),
    (0x94, "gui_item_next"),
    (0x95, "gui_item_last"),
    (0x96, "say_lower"),
    (0x97, "say_higher"),
    (0x98, "say_all"),
    (0x99, "contracted"),
    (0x9a, "compbrl6"),
    (0x9b, "prefreset"),
    (0x9c, "aspk_emp_line"),
    (0x9d, "spk_punct_level"),
    (0x9e, "paste_altmode"),
    (0x9f, "speak_curr_pwrd"),
    (0xa0, "speak_prev_pwrd"),
    (0xa1, "speak_next_pwrd"),
    (0xa2, "spell_curr_pwrd"),
    (0xa3, "spell_curr_line"),
    (0xa4, "clip_clear"),
    (0xa5, "clip_show"),
];

/// The commands with an argument (a cell, a terminal, a table): the block, and the name.
const BLOCKS: &[(u16, &str)] = &[
    (0x01, "route"),
    (0x02, "cutbegin"),
    (0x03, "cutappend"),
    (0x04, "cutrect"),
    (0x05, "cutline"),
    (0x06, "switchvt"),
    (0x07, "prindent"),
    (0x08, "nxindent"),
    (0x09, "descchar"),
    (0x0a, "setleft"),
    (0x0b, "setmark"),
    (0x0c, "gotomark"),
    (0x0d, "gotoline"),
    (0x0e, "prdifchar"),
    (0x0f, "nxdifchar"),
    (0x10, "copychars"),
    (0x11, "apndchars"),
    (0x12, "paste_history"),
    (0x13, "set_text_table"),
    (0x14, "set_attributes_table"),
    (0x15, "set_contraction_table"),
    (0x16, "set_keyboard_table"),
    (0x17, "set_language_profile"),
    (0x18, "route_line"),
    (0x19, "refresh_line"),
    (0x1a, "txtsel_start"),
    (0x1b, "txtsel_set"),
    (0x1c, "route_speech"),
    (0x1d, "paste_history_altmode"),
    (0x1e, "selectvt"),
    (0x1f, "alert"),
    (0x26, "context"),
    (0x27, "touch_at"),
    (0x28, "macro"),
    (0x29, "hostcmd"),
    (0x2a, "color"),
    (0x2b, "copy_smart_new"),
    (0x2c, "copy_smart_add"),
];

/// The code of the command named so, without its argument or its flags.
pub fn code(name: &str) -> Option<u32> {
    if let Some((argument, _)) = PLAIN.iter().find(|(_, n)| *n == name) {
        return Some(TYPE_CMD | u32::from(*argument));
    }
    BLOCKS.iter().find(|(_, n)| *n == name).map(|(block, _)| TYPE_CMD | (u32::from(*block) << 16))
}

/// Whether the command named so takes an argument (a block): its key codes are a range.
pub fn takes_argument(name: &str) -> bool {
    BLOCKS.iter().any(|(_, n)| *n == name)
}

/// The name of a command, by its code without flags (a block's argument is not looked at).
pub fn name(code: u32) -> Option<&'static str> {
    if code & 0xE000_0000 != TYPE_CMD {
        return None;
    }
    let block = ((code >> 16) & 0x1FFF) as u16;
    if block == 0 {
        let argument = (code & 0xFFFF) as u16;
        return PLAIN.iter().find(|(a, _)| *a == argument).map(|(_, n)| *n);
    }
    BLOCKS.iter().find(|(b, _)| *b == block).map(|(_, n)| *n)
}

/// A key's gesture, as a keymap writes it: `br(brltty):fwinlt`.
pub fn gesture(name: &str) -> String {
    format!("{SOURCE}:{name}")
}

/// The name of the key a gesture is, when it is one of a display's.
pub fn of_gesture(gesture: &str) -> Option<&'static str> {
    let name = gesture.strip_prefix(SOURCE)?.strip_prefix(':')?.trim().to_ascii_lowercase();
    code(&name).and_then(self::name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_brlapi_s() {
        assert_eq!(code("fwinlt"), Some(0x2000_0017));
        assert_eq!(code("lnup"), Some(0x2000_0001));
        assert_eq!(code("route"), Some(0x2001_0000));
        assert_eq!(name(0x2001_0027), Some("route"));
        assert_eq!(name(0x2000_0051), Some("time"));
        assert_eq!(name(0x2000_0000), None);
        assert_eq!(name(0x0000_FF08), None);
        // Raw keyboard keys and typed dots are no gestures.
        assert_eq!(name(0x2022_0001), None);
        assert_eq!(code("passdots"), None);
        assert!(takes_argument("route") && !takes_argument("fwinrt"));
        assert_eq!(gesture("say_line"), "br(brltty):say_line");
        assert_eq!(of_gesture("br(brltty):FWINLT"), Some("fwinlt"));
        assert_eq!(of_gesture("br(brltty):nothing"), None);
        assert_eq!(of_gesture("auri+t"), None);
    }

    #[test]
    fn every_name_is_one_command() {
        for (_, n) in PLAIN.iter().chain(BLOCKS) {
            assert_eq!(code(n).and_then(name), Some(*n), "{n}");
        }
    }
}
