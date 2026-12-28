//! Translated from `src/eci/bridge/eci_deltaodds.c`.

use crate::delta::layout::{state, vars};
use crate::delta::{isdigit, vonstack};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const LINK_N: i32 = 0x118a;
const LINK_AT: i32 = 0x11a8;
const LINK_BYTES: i32 = 0x3c;
const REF_N: i32 = 0x1188;
const REF_AT: i32 = 0x1190;
const REF_BYTES: i32 = 0xc;

const DESC_AT: i32 = 0x119c;
const DESC_BYTES: i32 = 0xc;

const GLOBAL_BIT: i32 = 0x8000;
const NUMBER: i32 = 0x3fff;

const STREAM_STRIDE: i32 = 0x38;

/// C: `src/eci/bridge/eci_deltaodds.c`, `cleanLiteral`.
pub fn cleanLiteral(m: &mut Machine, s: Ref, open: i8, close: i8) -> R<i32> {
    let mut s = s;
    let mut input = s;
    let mut n: i32 = 0;

    if open != 0 {
        if m.mem.i8(input) != open {
            return Ok(-1);
        }
        input += 1;
    }

    let mut c = m.mem.i8(input);
    input += 1;
    while c != close && c != 0 {
        if c == b'\\' as i8 {
            c = m.mem.i8(input);
            input += 1;

            if c >= b'0' as i8 && c <= b'7' as i8 {
                c = (c as i32 - b'0' as i32) as i8;
                for _ in 1..3 {
                    let next = m.mem.i8(input);
                    if !isdigit(next as u8 as i32) || next > b'7' as i8 {
                        break;
                    }
                    c = ((c as i32).wrapping_mul(8) + (next as i32 - b'0' as i32)) as i8;
                    input += 1;
                }
            } else if c == b'b' as i8 {
                c = 8;
            } else if c == b'f' as i8 {
                c = 12;
            } else if c == b'n' as i8 {
                c = 10;
            } else if c == b'r' as i8 {
                c = 13;
            } else if c == b't' as i8 {
                c = 9;
            }
        }

        m.mem.set_i8(s, c);
        s += 1;
        n += 1;
        c = m.mem.i8(input);
        input += 1;
    }

    m.mem.set_i8(s, 0);
    Ok(n)
}

/// C: `src/eci/bridge/eci_deltaodds.c`, `vlinkinit`.
pub fn vlinkinit(m: &mut Machine, d: Ref) -> R<()> {
    let v = m.mem.i32(d + state::VARS);

    let mut i: i16 = 0;
    while i < m.mem.i16(v + LINK_N) {
        let link = v + LINK_AT + i as i32 * LINK_BYTES;
        let at = m.mem.i32(link + 4);

        if at != 0 {
            let p = m.mem.i32(at);
            m.mem.set_i32(p, link);
            let p = m.mem.i32(at + 4);
            let x = m.mem.i32(link + 0x1c);
            m.mem.set_i32(p, x);
            let p = m.mem.i32(at + 0xc);
            let x = m.mem.i32(at + 8);
            m.mem.set_i32(p, x);
        }
        i = i.wrapping_add(1);
    }

    i = 0;
    while i < m.mem.i16(v + REF_N) {
        let r = v + REF_AT + i as i32 * REF_BYTES;
        i = i.wrapping_add(1);

        if r == 0 || m.mem.i32(r) == 0 {
            continue;
        }

        let named = m.mem.i32(m.mem.i32(r) + 4);
        if named == 0 {
            continue;
        }

        let stream = m.mem.i32(named + 8).wrapping_add((m.mem.i16(r + 4) as i32).wrapping_mul(STREAM_STRIDE));
        m.mem.set_i32(r + 8, stream);
        let x = m.mem.i32(r);
        m.mem.set_i32(stream + 0x14, x);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_deltaodds.c`, `vardesc`.
pub fn vardesc(m: &mut Machine, d: Ref, hi: u8, lo: u8, frame: Ref) -> R<Ref> {
    let v = m.mem.i32(d + state::VARS);
    let code = ((hi as i32) << 8) | lo as i32;
    let mut frame = frame;

    if code & GLOBAL_BIT != 0 {
        return Ok(v + DESC_AT + (code & NUMBER) * DESC_BYTES);
    }

    if frame == 0 {
        frame = m.mem.i32(v + vars::RUNNING);
    }

    let base = if frame == m.mem.i32(v + vars::RUNNING) { m.mem.i32(m.mem.i32(v + vars::BACK) + 4) } else { vonstack(m, d, frame)? };

    if base == 0 {
        return Ok(0);
    }

    Ok(m.mem.i32(frame + 8).wrapping_add((code & NUMBER) * DESC_BYTES))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clean(text: &[u8], open: u8, close: u8) -> (i32, Vec<u8>) {
        let mut m = Machine::new();
        let s = m.mem.strdup(text);
        let n = cleanLiteral(&mut m, s, open as i8, close as i8).unwrap();
        (n, m.mem.cstr(s).to_vec())
    }

    #[test]
    fn clean_literal_quotes_and_escapes() {
        assert_eq!(clean(b"\"ab\\nc\"", b'"', b'"'), (4, b"ab\nc".to_vec()));
        assert_eq!(clean(b"x", b'"', b'"'), (-1, b"x".to_vec()));
        assert_eq!(clean(b"\\101\\7x", 0, 0), (3, b"A\x07x".to_vec()));
        assert_eq!(clean(b"\\18", 0, 0), (2, b"\x018".to_vec()));
        assert_eq!(clean(b"\\q'z", 0, b'\''), (1, b"q".to_vec()));
    }
}
