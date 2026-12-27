//! Translated from `src/eci/bridge/eci_stmgen.c`.

use crate::bridge::layout::delta_lang;
use crate::bridge::*;
use crate::delta::layout::{stack, state, stmt, vars};
use crate::delta::{stmt_get, vgetsc, vmovel, vstmtbl, STMTYP, TFLDS, VLSYNC};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const FRAME_PARMS: i32 = 0x3e;
const NO_STREAM: i8 = -10;
const NO_VALUE: u32 = 0xffff_8001;
const OWN_WORDS: i32 = 3;
/// `LINK_MASK`.
const LINK_MASK: i32 = !3;
/// `FENCED`.
const FENCED: i32 = 1;
/// `SPACER`.
const SPACER: i32 = 2;

/// `Cursor`
mod cursor {
    pub const LEFT: i32 = 0x00;
    pub const LEFT_AT: i32 = 0x04;
    pub const LEFT_VALUE: i32 = 0x08;
    pub const RIGHT: i32 = 0x0c;
    pub const RIGHT_AT: i32 = 0x10;
    pub const RIGHT_VALUE: i32 = 0x14;
    pub const AT_LEFT: i32 = 0x18;
    pub const SPAN: i32 = 0x1c;
    pub const RISE: i32 = 0x20;
    pub const SIZE: i32 = 0x24;
}

/// `ValueSet`
mod vset {
    pub const CURSORS: i32 = 0x00;
    pub const FIELD: i32 = 0x04;
    pub const START: i32 = 0x08;
    pub const END: i32 = 0x0c;
    pub const SIZE: i32 = 0x10;
}

/// `FIELD(n, f)`
fn field(m: &Machine, n: i32, f: i32) -> i32 {
    m.mem.i32(n.wrapping_add(4 * f))
}

/// `d->vars->fence_base`.
fn fence_base(m: &Machine, d: Ref) -> i32 {
    m.mem.i32(m.mem.i32(d + state::VARS) + vars::FENCE_BASE)
}

/// `d->stack->spine_r`.
fn spine_r(m: &Machine, d: Ref) -> i32 {
    m.mem.i32(m.mem.i32(d + state::STACK) + stack::SPINE_R)
}

/// `GEN(d)`
fn gen_lang(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::DLANG)
}

/// `GEN_SET(d)` (`set_b`).
fn gen_set(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(gen_lang(m, d) + delta_lang::SET_B)
}

/// `MAP_STREAM(m, i)`.
fn map_stream(m: &Machine, map: Ref, i: i32) -> i8 {
    m.mem.i8(map + 4 + i * 4)
}

/// `MAP_FIELD(m)`.
fn map_field(m: &Machine, map: Ref) -> i8 {
    m.mem.i8(map + 0xfc)
}

/// C: `src/eci/bridge/eci_stmgen.c`, `integerValue`.
fn integerValue(m: &mut Machine, node: i32, field: i8) -> R<i32> {
    let kind = STMTYP(m, field)? as i32;

    if kind != -4 && kind != -3 {
        return Ok(0);
    }

    let e = vstmtbl(m)?.wrapping_add(stmt::SIZE * field as i32);
    let rec = TFLDS(m, node)?;
    let p = stmt_get(m, e, 0, rec)?;

    Ok(if kind == -4 { m.mem.i16(p) as i32 } else { m.mem.i32(p) })
}

/// C: `src/eci/bridge/eci_stmgen.c`, `timeDuration`.
pub fn timeDuration(m: &mut Machine, d: Ref, from: i32, to: i32, field: i8) -> R<i32> {
    let mut total: i32 = 0;
    let mut p = from;

    while p != to {
        if p == spine_r(m, d) {
            return Ok(0);
        }

        if p != 0 && (m.mem.i32(p) & SPACER) != 0 {
            p = self::field(m, p, fence_base(m, d).wrapping_add(field as i32)) & LINK_MASK;
        } else {
            total = total.wrapping_add(integerValue(m, p, field)?);
            p = m.mem.i32(p.wrapping_add(4)) & LINK_MASK;
        }
    }

    Ok(total)
}

/// C: `src/eci/bridge/eci_stmgen.c`, `moveRightOverSpaces`.
fn moveRightOverSpaces(m: &mut Machine, d: Ref, node: i32, field: i8, valField: i8, out: Ref, failed: Ref) -> R<i32> {
    let base = fence_base(m, d);
    let mut found = 0;
    let mut p = node;

    loop {
        if p == spine_r(m, d) {
            break;
        }

        let next = self::field(m, p, base.wrapping_add(field as i32)) & LINK_MASK;
        if next != 0 && (m.mem.i32(next) & SPACER) != 0 {
            p = next;
            if self::field(m, p, base.wrapping_add(valField as i32)) & FENCED != 0 {
                found = p;
            }
            continue;
        }

        let v = integerValue(m, next, field)?;
        m.mem.set_i32(out, v);
        if m.mem.i32(out) as u32 == NO_VALUE {
            m.mem.set_i32(failed, 1);
            return Ok(0);
        }
        break;
    }

    Ok(found)
}

/// C: `src/eci/bridge/eci_stmgen.c`, `moveRightOverVal`.
fn moveRightOverVal(m: &mut Machine, d: Ref, node: i32, field: i8, valField: i8, out: Ref, failed: Ref) -> R<i32> {
    let base = fence_base(m, d);
    let mut found = 0;
    let mut p = node;

    m.mem.set_i32(out, NO_VALUE as i32);

    loop {
        if p == spine_r(m, d) {
            found = p;
            break;
        }

        let next = self::field(m, p, base.wrapping_add(field as i32)) & LINK_MASK;

        if next != 0 && (m.mem.i32(next) & SPACER) != 0 {
            if self::field(m, p, base.wrapping_add(valField as i32)) & FENCED != 0 {
                found = p;
            }

            if self::field(m, next, base.wrapping_add(valField as i32)) & FENCED != 0 {
                if found != 0 && timeDuration(m, d, found, next, valField)? != 0 {
                    break;
                }
                found = next;
                p = next;
            } else {
                p = next;
            }
        } else {
            let v = integerValue(m, next, field)?;

            if m.mem.i32(out) as u32 != NO_VALUE && v != m.mem.i32(out) {
                if v as u32 == NO_VALUE {
                    m.mem.set_i32(failed, 1);
                    return Ok(0);
                }
                break;
            }
            m.mem.set_i32(out, v);
            p = m.mem.i32(next.wrapping_add(4)) & LINK_MASK;
            found = p;
        }
    }

    if found == 0 || self::field(m, found, base.wrapping_add(valField as i32)) & FENCED == 0 {
        m.mem.set_i32(failed, 1);
    }
    if m.mem.i32(out) as u32 == NO_VALUE {
        m.mem.set_i32(failed, 1);
    }

    Ok(found)
}

/// C: `src/eci/bridge/eci_stmgen.c`, `valueSetReset`.
fn valueSetReset(m: &mut Machine, d: Ref, vs: Ref, field: i8, start: i32, unused: i32, end: i32) -> R<()> {
    let _ = unused;

    m.mem.set_i8(vs + vset::FIELD, field);
    m.mem.set_i32(vs + vset::START, start);
    m.mem.set_i32(vs + vset::END, end);

    let mut i = 0;
    while i < num_streams(m, d)? {
        let c = m.mem.i32(vs + vset::CURSORS) + cursor::SIZE * i;
        m.mem.set_i32(c + cursor::LEFT, 0);
        i += 1;
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_stmgen.c`, `valueSetNew`.
fn valueSetNew(m: &mut Machine, d: Ref, field: i8, start: i32, unused: i32, end: i32) -> R<Ref> {
    let vs = m.mem.alloc(vset::SIZE as usize);

    if vs == 0 {
        return Ok(0);
    }

    let n = num_streams(m, d)?;
    let cursors = m.mem.calloc(n as u32 as usize, cursor::SIZE as usize);
    m.mem.set_i32(vs + vset::CURSORS, cursors);
    if cursors == 0 {
        m.mem.free(vs);
        return Ok(0);
    }

    valueSetReset(m, d, vs, field, start, unused, end)?;
    Ok(vs)
}

/// C: `src/eci/bridge/eci_stmgen.c`, `valueSetInRange`.
fn valueSetInRange(m: &Machine, vs: Ref, at: i32) -> i32 {
    (at >= 0 && at < m.mem.i32(vs + vset::END)) as i32
}

/// C: `src/eci/bridge/eci_stmgen.c`, `valueSetValue`.
fn valueSetValue(m: &mut Machine, d: Ref, vs: Ref, stream: i8, at: i32, failed: Ref) -> R<i32> {
    use cursor::*;
    let base = fence_base(m, d);
    let c = m.mem.i32(vs + vset::CURSORS) + SIZE * stream as i32;
    let mut restarted = false;
    let mark = m.mem.stack_mark();

    while m.mem.i32(c + LEFT) == 0 || at > m.mem.i32(c + RIGHT_AT) {
        let v = m.mem.stack_alloc(4);
        let vs_field = m.mem.i8(vs + vset::FIELD);
        let vs_start = m.mem.i32(vs + vset::START);

        if m.mem.i32(c + LEFT) == 0 {
            restarted = true;

            if field(m, vs_start, base.wrapping_add(stream as i32)) & FENCED == 0 {
                let l = vgetsc(m, d, 1, 1, vs_start, stream as u8)?;
                m.mem.set_i32(c + LEFT, l);
                while field(m, m.mem.i32(c + LEFT), base.wrapping_add(vs_field as i32)) & FENCED == 0 {
                    let l = VLSYNC(m, m.mem.i32(c + LEFT), stream)?;
                    m.mem.set_i32(c + LEFT, l);
                }
                let left = m.mem.i32(c + LEFT);
                let t = timeDuration(m, d, left, vs_start, vs_field)?;
                m.mem.set_i32(c + LEFT_AT, t.wrapping_neg());
            } else {
                m.mem.set_i32(c + LEFT, vs_start);
                m.mem.set_i32(c + LEFT_AT, 0);
            }

            {
                let left = m.mem.i32(c + LEFT);
                let mv = vmovel(m, d, left, stream as u8)?;
                let held = field(m, mv, OWN_WORDS + stream as i32) & LINK_MASK;

                let at_left = if held != 0 { integerValue(m, held, stream)? } else { 0 };
                m.mem.set_i32(c + AT_LEFT, at_left);
            }
        } else {
            m.mem.set_i32(c + LEFT, m.mem.i32(c + RIGHT));
            m.mem.set_i32(c + LEFT_AT, m.mem.i32(c + RIGHT_AT));
            m.mem.set_i32(c + AT_LEFT, m.mem.i32(c + RIGHT_VALUE));
        }

        let left = m.mem.i32(c + LEFT);
        let got = moveRightOverSpaces(m, d, left, stream, vs_field, v, failed)?;
        if m.mem.i32(failed) != 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        if got != 0 {
            m.mem.set_i32(c + RIGHT, got);
            m.mem.set_i32(c + LEFT_VALUE, m.mem.i32(c + AT_LEFT));
            if m.mem.i32(c + RIGHT) != spine_r(m, d) {
                m.mem.set_i32(c + RIGHT_VALUE, m.mem.i32(v));
                let rise = m.mem.i32(v).wrapping_sub(m.mem.i32(c + AT_LEFT));
                m.mem.set_i32(c + RISE, rise);
            } else {
                m.mem.set_i32(c + RIGHT_VALUE, m.mem.i32(c + AT_LEFT));
                m.mem.set_i32(c + RISE, 0);
            }
        } else {
            let left = m.mem.i32(c + LEFT);
            let r = moveRightOverVal(m, d, left, stream, vs_field, v, failed)?;
            m.mem.set_i32(c + RIGHT, r);
            if m.mem.i32(failed) != 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }
            m.mem.set_i32(c + LEFT_VALUE, m.mem.i32(v));
            m.mem.set_i32(c + RIGHT_VALUE, m.mem.i32(v));
            m.mem.set_i32(c + RISE, 0);
        }

        if restarted {
            let right = m.mem.i32(c + RIGHT);
            let vs_start = m.mem.i32(vs + vset::START);
            let vs_field = m.mem.i8(vs + vset::FIELD);
            let ra = timeDuration(m, d, vs_start, right, vs_field)?;
            m.mem.set_i32(c + RIGHT_AT, ra);
            let span = m.mem.i32(c + RIGHT_AT).wrapping_sub(m.mem.i32(c + LEFT_AT));
            m.mem.set_i32(c + SPAN, span);
        } else {
            let left = m.mem.i32(c + LEFT);
            let right = m.mem.i32(c + RIGHT);
            let vs_field = m.mem.i8(vs + vset::FIELD);
            let span = timeDuration(m, d, left, right, vs_field)?;
            m.mem.set_i32(c + SPAN, span);
            let ra = m.mem.i32(c + RIGHT_AT).wrapping_add(m.mem.i32(c + SPAN));
            m.mem.set_i32(c + RIGHT_AT, ra);
        }
        m.mem.stack_release(mark);
    }

    let rise = m.mem.i32(c + RISE);
    let span = m.mem.i32(c + SPAN);
    if rise == 0 || span == 0 {
        return Ok(m.mem.i32(c + LEFT_VALUE));
    }

    let num = at.wrapping_sub(m.mem.i32(c + LEFT_AT)).wrapping_mul(rise);
    Ok(num.wrapping_div(span).wrapping_add(m.mem.i32(c + LEFT_VALUE)))
}

/// C: `src/eci/bridge/eci_stmgen.c`, `sendStreamParameters`.
pub fn sendStreamParameters(
    m: &mut Machine,
    d: Ref,
    start: i32,
    unused: i32,
    end: i32,
    continuing: i32,
    a: i32,
    b: i32,
    c: i32,
    step: i32,
    map: Ref,
    defaults: Ref,
) -> R<i32> {
    let _ = (b, c);
    let mark = m.mem.stack_mark();
    let frame = m.mem.stack_alloc((4 * FRAME_PARMS) as usize);
    let stopped = m.mem.stack_alloc(4);
    let field = map_field(m, map);

    for i in 0..FRAME_PARMS {
        m.mem.set_i32(frame + 4 * i, m.mem.i32(defaults + 4 * i));
    }
    m.mem.set_i32(frame, step);

    let vs = valueSetNew(m, d, field, start, unused, end)?;
    let g = gen_lang(m, d);
    m.mem.set_i32(g + delta_lang::SET_B, vs);
    if gen_set(m, d) == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    if a != 0 || continuing == 0 {
        let vs = gen_set(m, d);
        valueSetReset(m, d, vs, field, start, unused, end)?;
    } else {
        let vs = gen_set(m, d);
        let e = m.mem.i32(vs + vset::END).wrapping_add(end);
        m.mem.set_i32(vs + vset::END, e);
        valueSetReset(m, d, vs, field, start, unused, end)?;
    }

    let mut at: i32 = 0;
    while m.mem.i32(stopped) == 0 {
        if checkInterrupt(m, d)? != 0 {
            break;
        }
        if valueSetInRange(m, gen_set(m, d), at) == 0 {
            break;
        }

        for i in 0..FRAME_PARMS {
            if map_stream(m, map, i) == NO_STREAM {
                continue;
            }
            let vs = gen_set(m, d);
            let s = map_stream(m, map, i);
            let v = valueSetValue(m, d, vs, s, at, stopped)?;
            m.mem.set_i32(frame + 4 * i, v);
        }

        if at.wrapping_add(step) > end {
            m.mem.set_i32(frame, at.wrapping_add(step).wrapping_sub(end));
        }

        if klattSynthFrame(m, d, frame)? == 0 {
            m.mem.set_i32(stopped, 1);
        }
        at = at.wrapping_add(step);
    }

    let rc = (m.mem.i32(stopped) == 0) as i32;
    m.mem.stack_release(mark);
    Ok(rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_range_starts_at_nought() {
        let mut m = Machine::new();
        let vs = m.mem.alloc(vset::SIZE as usize);
        m.mem.set_i32(vs + vset::END, 3);
        assert_eq!(valueSetInRange(&m, vs, -1), 0);
        assert_eq!(valueSetInRange(&m, vs, 0), 1);
        assert_eq!(valueSetInRange(&m, vs, 2), 1);
        assert_eq!(valueSetInRange(&m, vs, 3), 0);
    }

    #[test]
    fn map_reads_single_bytes() {
        let mut m = Machine::new();
        let map = m.mem.alloc(0x100);
        m.mem.set_i32(map + 4 + 4 * 2, 0x1234_56f6);
        m.mem.set_i8(map + 0xfc, 7);
        assert_eq!(map_stream(&m, map, 2), -10);
        assert_eq!(map_field(&m, map), 7);
    }
}
