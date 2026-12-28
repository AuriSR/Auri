//! Translated from `src/eci/bridge/eci_deltadict.c`.

use crate::delta::layout::{fielddesc, stack, state, stmt, vars};
use crate::delta::{stmt_get, vstmtbl, TFLDS};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `E_STORE(e)`
fn e_store(m: &Machine, e: Ref) -> Ref {
    m.mem.i32(e + 0x04)
}

/// `E_STMT(e)`
fn e_stmt(m: &Machine, e: Ref) -> u8 {
    m.mem.u8(e + 0x08)
}

/// `E_ACTN(e)`
fn e_actn(m: &Machine, e: Ref) -> i32 {
    m.mem.i32(e + 0x0c)
}

/// `E_SETN(e)`
fn e_setn(m: &Machine, e: Ref) -> i32 {
    m.mem.i32(e + 0x10)
}

/// `E_WIDTH(e)`
fn e_width(m: &Machine, e: Ref) -> u8 {
    m.mem.u8(e + 0x18)
}

const BUF_BYTES: usize = 0x108;
const BUF_ROOM: i32 = 0xfe;

const BEFORE: i32 = -1;
const SAME: i32 = 0;
const AFTER: i32 = 1;

/// `vstmtbl[k].fields`
fn stmt_fields(m: &mut Machine, k: u8) -> R<Ref> {
    let e = vstmtbl(m)? + k as i32 * stmt::SIZE;
    Ok(m.mem.i32(e + stmt::FIELDS))
}

/// C: `eci_deltadict.c`, `scomp` (static).
fn scomp(m: &Machine, want: Ref, at: Ref) -> i32 {
    let mut want = want;
    let mut at = at;
    loop {
        if m.mem.u8(at) == 0 {
            return (m.mem.u8(want) != 0) as i32;
        }
        if m.mem.u8(want) == 0 || m.mem.u8(want) < m.mem.u8(at) {
            return BEFORE;
        }
        if m.mem.u8(want) > m.mem.u8(at) {
            return AFTER;
        }
        want += 1;
        at += 1;
    }
}

/// C: `eci_deltadict.c`, `extract` (static).
#[allow(clippy::too_many_arguments)]
fn extract(m: &mut Machine, d: Ref, l: i32, r: i32, field: u8, out: Ref, room: i32, width: i32) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let f = m.mem.i32(v + vars::FENCE_BASE).wrapping_add(field as i32);
    let Some(most) = room.checked_div(width) else {
        return Err(m.fault("extract: a width of nought"));
    };
    let mut n: i32 = 0;
    let mut l = l;
    let mut out = out;

    if m.mem.i32(l.wrapping_add(4 * f)) & 1 == 0 || m.mem.i32(r.wrapping_add(4 * f)) & 1 == 0 {
        return Ok(0);
    }

    let e = vstmtbl(m)? + field as i32 * stmt::SIZE;

    while l != m.mem.i32(m.mem.i32(d + state::STACK) + stack::SPINE_R) && l != r && n < most {
        let at = m.mem.i32(l.wrapping_add(4 * f)) & !3;

        if at != 0 && (m.mem.i32(at) & 2) != 0 {
            l = at;
        } else {
            let rec = TFLDS(m, at)?;
            let src = stmt_get(m, e, 0, rec)?;
            m.mem.copy(out, src, width as u32 as usize);
            out += width;
            l = m.mem.i32(at + 4) & !3;
        }
        n += 1;
    }

    m.mem.set_u8(out, 0);
    Ok(1)
}

/// C: `eci_deltadict.c`, `bs` (static).
fn bs(m: &Machine, store: Ref, count: i32, want: Ref) -> i32 {
    let mut lo: i32 = 0;
    let mut hi: i32 = count - 1;
    let mut found = 0;
    let mut last: i32 = -1;

    loop {
        let mut mid = (hi + lo) >> 1;

        if hi < lo {
            break;
        }

        while mid >= 0 && m.mem.u8(store + mid) != 0 {
            mid -= 1;
        }
        mid += 1;

        if mid == last {
            break;
        }
        last = mid;

        let r = scomp(m, want, store + mid);
        if r == BEFORE {
            hi = mid - 1;
        } else if r == SAME {
            found = 1;
        } else if r == AFTER {
            while m.mem.u8(store + mid) != 0 {
                mid += 1;
            }
            lo = mid + 1;
        }

        if found != 0 {
            break;
        }
    }

    found
}

/// C: `src/eci/bridge/eci_deltadict.c`, `bs2`.
pub fn bs2(m: &mut Machine, index: Ref, store: Ref, count: i32, want: Ref, out: Ref) -> R<i32> {
    let mut lo: i32 = 0;
    let mut hi: i32 = count - 1;
    let mut found = 0;

    loop {
        if hi < lo {
            break;
        }

        let mid = (hi + lo) >> 1;
        let off = m.mem.i16(index + mid * 2) as i32;

        let r = scomp(m, want, store + off);
        if r == BEFORE {
            hi = mid - 1;
        } else if r == SAME {
            let mut p = store + off;
            loop {
                p += 1;
                if m.mem.u8(p) == 0 {
                    break;
                }
            }
            p += 1;
            m.mem.set_i32(out, p);
            found = 1;
        } else if r == AFTER {
            lo = mid + 1;
        }

        if found != 0 {
            break;
        }
    }

    Ok(found)
}

/// C: `src/eci/bridge/eci_deltadict.c`, `setdlookup`.
pub fn setdlookup(m: &mut Machine, d: Ref, from: i32, to: i32, set: Ref, arg: i32) -> R<i32> {
    let fd = stmt_fields(m, e_stmt(m, set))?;
    if m.mem.i16(fd + fielddesc::KIND) != -1 {
        return Ok(0);
    }

    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(BUF_BYTES);

    let width = e_width(m, set) as i32;
    if extract(m, d, from, to, arg as u8, buf, BUF_ROOM, width)? == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    let count = (e_width(m, set) as i32).wrapping_mul(e_setn(m, set));
    let found = bs(m, e_store(m, set), count, buf);
    m.mem.stack_release(mark);
    Ok(found)
}

/// C: `src/eci/bridge/eci_deltadict.c`, `actdlookup`.
pub fn actdlookup(m: &mut Machine, d: Ref, l: i32, r: i32, entry: Ref) -> R<Ref> {
    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(BUF_BYTES);
    let value = m.mem.stack_alloc(4);
    m.mem.set_i32(value, 0);

    let fd = stmt_fields(m, e_stmt(m, entry))?;
    if m.mem.i16(fd + fielddesc::KIND) != -1 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    let width = e_width(m, entry) as i32;
    if extract(m, d, l, r, e_stmt(m, entry), buf, BUF_ROOM, width)? == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    let store = e_store(m, entry);
    let actn = e_actn(m, entry);
    if bs2(m, store, store.wrapping_add(actn.wrapping_mul(2)), actn, buf, value)? == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    let found = m.mem.i32(value);
    m.mem.stack_release(mark);
    Ok(found)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scomp_prefix_matches() {
        let mut m = Machine::new();
        let ab = m.mem.strdup(b"ab");
        let abc = m.mem.strdup(b"abc");
        let b = m.mem.strdup(b"b");
        assert_eq!(scomp(&m, abc, ab), 1);
        assert_eq!(scomp(&m, ab, ab), SAME);
        assert_eq!(scomp(&m, ab, abc), BEFORE);
        assert_eq!(scomp(&m, b, ab), AFTER);
        assert_eq!(scomp(&m, ab, b), BEFORE);
    }

    #[test]
    fn bs_finds_entries() {
        let mut m = Machine::new();
        let block = b"ab\0cat\0dog\0zebra\0";
        let store = m.mem.alloc(block.len());
        m.mem.write(store, block);
        let count = block.len() as i32 - 1;
        for (word, hit) in [(&b"cat"[..], 1), (b"dog", 1), (b"ab", 1), (b"zebra", 1), (b"cow", 0)] {
            let w = m.mem.strdup(word);
            assert_eq!(bs(&m, store, count, w), hit, "{word:?}");
        }
    }

    #[test]
    fn bs2_returns_value() {
        let mut m = Machine::new();
        let store_bytes = b"ab\0X\0cd\0Y\0";
        let index = m.mem.alloc(4 + store_bytes.len());
        m.mem.set_i16(index, 0);
        m.mem.set_i16(index + 2, 5);
        let store = index + 4;
        m.mem.write(store, store_bytes);
        let out = m.mem.alloc(4);
        let cd = m.mem.strdup(b"cd");
        assert_eq!(bs2(&mut m, index, store, 2, cd, out).unwrap(), 1);
        assert_eq!(m.mem.cstr(m.mem.i32(out)), b"Y");
        let zz = m.mem.strdup(b"zz");
        assert_eq!(bs2(&mut m, index, store, 2, zz, out).unwrap(), 0);
    }
}
