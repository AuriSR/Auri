//! The codes the kernel gives the keys the tests press
//! (`linux/input-event-codes.h`), by where the keys are on an American
//! keyboard: a code says where a key is, not what its layout prints on it.

pub(crate) use auri_inputd_proto::keys::{
    CAPS_LOCK, ENTER, ESC, INSERT, KP_0, LEFT_ALT, LEFT_CTRL, LEFT_META, LEFT_SHIFT, NUM_LOCK, RIGHT_ALT, RIGHT_CTRL, RIGHT_SHIFT, TAB,
};

pub(crate) const N1: u16 = 2;
pub(crate) const MINUS: u16 = 12;
pub(crate) const EQUAL: u16 = 13;
pub(crate) const Q: u16 = 16;
pub(crate) const E: u16 = 18;
pub(crate) const R: u16 = 19;
pub(crate) const T: u16 = 20;
pub(crate) const I: u16 = 23;
pub(crate) const LEFT_BRACE: u16 = 26;
pub(crate) const RIGHT_BRACE: u16 = 27;
pub(crate) const A: u16 = 30;
pub(crate) const S: u16 = 31;
pub(crate) const G: u16 = 34;
pub(crate) const H: u16 = 35;
pub(crate) const SEMICOLON: u16 = 39;
pub(crate) const APOSTROPHE: u16 = 40;
pub(crate) const Z: u16 = 44;
pub(crate) const X: u16 = 45;
pub(crate) const COMMA: u16 = 51;
pub(crate) const DOT: u16 = 52;
pub(crate) const SLASH: u16 = 53;
pub(crate) const SPACE: u16 = 57;
pub(crate) const F2: u16 = 60;
pub(crate) const KP_7: u16 = 71;
pub(crate) const KP_MINUS: u16 = 74;
pub(crate) const KP_4: u16 = 75;
pub(crate) const KP_5: u16 = 76;
pub(crate) const KP_1: u16 = 79;
pub(crate) const KP_2: u16 = 80;
pub(crate) const KP_ENTER: u16 = 96;
pub(crate) const UP: u16 = 103;
pub(crate) const LEFT: u16 = 105;
pub(crate) const DOWN: u16 = 108;
pub(crate) const DELETE: u16 = 111;
