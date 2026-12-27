//! Translated from `src/eci/bridge/eci_deltacb.c`.

use crate::bridge::layout::eloqc;
use crate::bridge::*;
use crate::delta::disptok;
use crate::delta::layout::state;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `CB_WORD`.
const CB_WORD: i32 = 0x14;
/// `CB_ANNO`.
const CB_ANNO: i32 = 0x2c;
/// `CB_SPR`.
const CB_SPR: i32 = 0x34;
/// `CB_VOICE`.
const CB_VOICE: i32 = 0x3c;
const PHONEME_NAME_MAX: i8 = 4;
/// `PHONEME_SCALE`.
const PHONEME_SCALE: u32 = 1000;

/// `CB_DATA(off)`.
const fn cb_data(off: i32) -> i32 {
    off + 4
}

/// `ELOQC(d)`.
fn eloqc_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::ELOQC)
}

/// `ELOQ_CB(d, off)`.
fn eloq_cb(m: &Machine, d: Ref, off: i32) -> Ref {
    m.mem.i32(eloqc_of(m, d) + eloqc::CB + (off - 0x14) / 4 * 4)
}

/// `TOKEN_VALUE(t)`
fn token_value(m: &Machine, t: Ref) -> i32 {
    m.mem.i16(t.wrapping_add(2)) as i32
}

/// C: `src/eci/bridge/eci_deltacb.c`, `synthesizingWord`.
pub fn synthesizingWord(m: &mut Machine, d: Ref, tok: Ref) -> R<i32> {
    let cb = eloq_cb(m, d, CB_WORD);
    if cb != 0 {
        let data = eloq_cb(m, d, cb_data(CB_WORD));
        m.call_handle(cb, &[token_value(m, tok), data])?;
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltacb.c`, `annoCallback`.
pub fn annoCallback(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    let cb = eloq_cb(m, d, CB_ANNO);
    if cb != 0 {
        let data = eloq_cb(m, d, cb_data(CB_ANNO));
        m.call_handle(cb, &[token_value(m, a), token_value(m, b), data])?;
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltacb.c`, `esprCallback`.
pub fn esprCallback(m: &mut Machine, d: Ref) -> R<i32> {
    let cb = eloq_cb(m, d, CB_SPR);
    if cb != 0 {
        let data = eloq_cb(m, d, cb_data(CB_SPR));
        m.call_handle(cb, &[data])?;
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltacb.c`, `voiceChangeCallback`.
pub fn voiceChangeCallback(m: &mut Machine, d: Ref, value: Ref, b: Ref, c: Ref, e: Ref, f: Ref, g: Ref) -> R<i32> {
    let cb = eloq_cb(m, d, CB_VOICE);
    if cb == 0 {
        return Ok(eloqc_of(m, d));
    }

    let data = eloq_cb(m, d, cb_data(CB_VOICE));
    m.call_handle(cb, &[token_value(m, value), b.wrapping_add(2), c.wrapping_add(2), e.wrapping_add(2), f.wrapping_add(2), g.wrapping_add(2), data])
}

/// C: `src/eci/bridge/eci_deltacb.c`, `placePhoneme`.
pub fn placePhoneme(m: &mut Machine, d: Ref, tok: Ref, a: Ref, b: Ref) -> R<i32> {
    if m.mem.i32(eloqc_of(m, d) + eloqc::WANT_PHONEMES) == 0 {
        return Ok(0);
    }

    let stream = m.mem.i16(tok) as i32;
    if stream < 0 || stream >= m.mem.u8(d + state::NSTMTS) as i32 {
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let name = m.mem.stack_alloc(0x38);
    m.mem.fill(name, 0, 0x38);
    disptok(m, d, tok.wrapping_add(4), stream, 0, name)?;

    let mut len = m.mem.strlen(name) as i8;
    if len > PHONEME_NAME_MAX {
        m.mem.stack_release(mark);
        return Ok(1);
    }
    while len < PHONEME_NAME_MAX {
        m.mem.set_i8(name + len as i32, 0);
        len += 1;
    }
    let packed = m.mem.i32(name);

    let mut proportion = token_value(m, a) as u32;
    let length = token_value(m, b) as u32;
    proportion = proportion.wrapping_mul(length) / PHONEME_SCALE;

    m.mem.stack_release(mark);
    insertPhoneme(m, d, packed, proportion as i32)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltacb.c`, `placePhonemeText`.
pub fn placePhonemeText(m: &mut Machine, d: Ref, tok: Ref, a: Ref, b: Ref) -> R<i32> {
    placePhoneme(m, d, tok, a, b)
}
