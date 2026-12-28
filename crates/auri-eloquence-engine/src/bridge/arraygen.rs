//! Translated from `src/eci/bridge/eci_arraygen.c`.

use crate::bridge::layout::{delta_lang, value_set};
use crate::bridge::*;
use crate::delta::layout::state;
use crate::machine::{Machine, R};
use crate::mem::Ref;

const FRAME_PARMS: i32 = 0x3e;

/// `Cursor`
mod cursor {
    pub const AT_L: i32 = 0x00;
    pub const VAL_L: i32 = 0x04;
    pub const AT_R: i32 = 0x08;
    pub const VAL_R: i32 = 0x0c;
    pub const SPAN: i32 = 0x10;
    pub const RISE: i32 = 0x14;
    pub const SIZE: i32 = 0x18;
}

/// `GEN(d)`
fn gen_lang(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::DLANG)
}

/// `GEN_SET(d)`.
fn gen_set(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(gen_lang(m, d) + delta_lang::SET_A)
}

fn set_gen_set(m: &mut Machine, d: Ref, v: Ref) {
    let g = gen_lang(m, d);
    m.mem.set_i32(g + delta_lang::SET_A, v);
}

/// C: `src/eci/bridge/eci_arraygen.c`, `valueSetReset`.
fn valueSetReset(m: &mut Machine, d: Ref, vs: Ref, from: i32, to: i32) -> R<()> {
    m.mem.set_i32(vs + value_set::FROM, from);
    m.mem.set_i32(vs + value_set::TO, to);

    let mut i = 0;
    while i < streamArrayCount(m, d)? {
        let c = m.mem.i32(vs + value_set::CURSORS) + cursor::SIZE * i;
        m.mem.set_i32(c + cursor::AT_R, -1);
        i += 1;
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_arraygen.c`, `valueSetNew`.
fn valueSetNew(m: &mut Machine, d: Ref, from: i32, to: i32) -> R<Ref> {
    let vs = m.mem.alloc(value_set::SIZE as usize);

    if vs == 0 {
        return Ok(0);
    }

    let n = streamArrayCount(m, d)?;
    let cursors = m.mem.calloc(n as u32 as usize, cursor::SIZE as usize);
    m.mem.set_i32(vs + value_set::CURSORS, cursors);
    if cursors == 0 {
        m.mem.free(vs);
        return Ok(0);
    }

    valueSetReset(m, d, vs, from, to)?;
    Ok(vs)
}

/// C: `src/eci/bridge/eci_arraygen.c`, `valueSetDelete`.
fn valueSetDelete(m: &mut Machine, vs: Ref) -> R<i32> {
    if vs != 0 {
        if m.mem.i32(vs + value_set::CURSORS) != 0 {
            let c = m.mem.i32(vs + value_set::CURSORS);
            m.mem.free(c);
        }
        m.mem.free(vs);
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_arraygen.c`, `valueSetInRange`.
fn valueSetInRange(m: &Machine, vs: Ref, at: i32) -> i32 {
    (at >= m.mem.i32(vs + value_set::FROM) && at < m.mem.i32(vs + value_set::TO)) as i32
}

/// C: `src/eci/bridge/eci_arraygen.c`, `valueSetValue`.
fn valueSetValue(m: &mut Machine, d: Ref, vs: Ref, stream: i32, at: i32) -> R<i32> {
    use cursor::*;
    let c = m.mem.i32(vs + value_set::CURSORS) + SIZE * stream;
    let mark = m.mem.stack_mark();

    while at > m.mem.i32(c + AT_R) {
        let next = m.mem.stack_alloc(4);
        let val = m.mem.stack_alloc(4);

        if m.mem.i32(c + AT_R) == -1 {
            if arrayStreamFirstVal(m, d, stream as i16, val, next)? != 0 {
                m.mem.set_i32(c + AT_L, 0);
                m.mem.set_i32(c + VAL_L, m.mem.i32(next));
                m.mem.set_i32(c + AT_R, m.mem.i32(val));
                m.mem.set_i32(c + VAL_R, m.mem.i32(next));
            } else {
                m.mem.set_i32(c + AT_L, 0);
                m.mem.set_i32(c + VAL_L, 0);
                m.mem.set_i32(c + AT_R, m.mem.i32(vs + value_set::TO));
                m.mem.set_i32(c + VAL_R, 0);
            }
        } else {
            m.mem.set_i32(c + AT_L, m.mem.i32(c + AT_R));
            m.mem.set_i32(c + VAL_L, m.mem.i32(c + VAL_R));
            if arrayStreamNextVal(m, d, stream as i16, val, next)? != 0 {
                m.mem.set_i32(c + AT_R, m.mem.i32(val));
                m.mem.set_i32(c + VAL_R, m.mem.i32(next));
            } else {
                m.mem.set_i32(c + AT_R, m.mem.i32(vs + value_set::TO));
            }
        }
        m.mem.stack_release(mark);
    }

    let span = m.mem.i32(c + AT_R).wrapping_sub(m.mem.i32(c + AT_L));
    m.mem.set_i32(c + SPAN, span);
    let rise = m.mem.i32(c + VAL_R).wrapping_sub(m.mem.i32(c + VAL_L));
    m.mem.set_i32(c + RISE, rise);

    if rise == 0 || span == 0 {
        return Ok(m.mem.i32(c + VAL_L));
    }

    let num = at.wrapping_sub(m.mem.i32(c + AT_L)).wrapping_mul(rise);
    Ok(num.wrapping_div(span).wrapping_add(m.mem.i32(c + VAL_L)))
}

/// C: `src/eci/bridge/eci_arraygen.c`, `definitionBoundary`.
fn definitionBoundary(m: &mut Machine, d: Ref, map: Ref, to: i32) -> R<i32> {
    let mut best = to;

    for i in 0..FRAME_PARMS {
        let stream = m.mem.i32(map + 4 * (i + 1));

        if stream == -1 {
            continue;
        }

        let last = arrayStreamLastOffset(m, d, stream as i16)?;
        if last < best {
            best = last;
        }
    }

    Ok(best)
}

/// C: `src/eci/bridge/eci_arraygen.c`, `dlangCleanup`.
pub fn dlangCleanup(m: &mut Machine, d: Ref) -> R<()> {
    if gen_set(m, d) != 0 {
        let vs = gen_set(m, d);
        valueSetDelete(m, vs)?;
        set_gen_set(m, d, 0);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_arraygen.c`, `sendArrayParameters`.
pub fn sendArrayParameters(
    m: &mut Machine,
    d: Ref,
    from: i32,
    to: i32,
    bounded: i32,
    continuing: i32,
    exact: i32,
    unused: i32,
    step: i32,
    map: Ref,
    defaults: Ref,
) -> R<i32> {
    let _ = unused;
    let mut from = from;
    let mut to = to;
    let mut stopped = 0;

    let mark = m.mem.stack_mark();
    let frame = m.mem.stack_alloc((4 * FRAME_PARMS) as usize);

    if from == 0 {
        let g = gen_lang(m, d);
        m.mem.set_i32(g + delta_lang::MARKED, 0);
    }
    let g = gen_lang(m, d);
    m.mem.set_i32(g + delta_lang::QUEUED, to);

    for i in 0..FRAME_PARMS {
        m.mem.set_i32(frame + 4 * i, m.mem.i32(defaults + 4 * i));
    }
    m.mem.set_i32(frame, step);

    if bounded != 0 {
        if continuing == 0 {
            from = m.mem.i32(gen_lang(m, d) + delta_lang::AT);
        }
        if exact == 0 {
            to = definitionBoundary(m, d, map, to)?;
            if to < from {
                to = from;
            }
            if step == 0 {
                return Err(m.fault("sendArrayParameters: a step of nought"));
            }
            to = to.wrapping_sub(to.wrapping_sub(from).wrapping_rem(step));
        }
        let g = gen_lang(m, d);
        m.mem.set_i32(g + delta_lang::AT, to);
    }
    let g = gen_lang(m, d);
    m.mem.set_i32(g + delta_lang::SPOKEN, to);

    if gen_set(m, d) == 0 {
        let vs = valueSetNew(m, d, from, to)?;
        set_gen_set(m, d, vs);
        if gen_set(m, d) == 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }
    } else if continuing != 0 || bounded == 0 {
        let vs = gen_set(m, d);
        valueSetReset(m, d, vs, from, to)?;
    } else {
        let vs = gen_set(m, d);
        m.mem.set_i32(vs + value_set::TO, to);
    }

    let mut at = from;
    while stopped == 0 {
        if checkInterrupt(m, d)? != 0 {
            break;
        }
        if valueSetInRange(m, gen_set(m, d), at) == 0 {
            break;
        }

        for i in 0..FRAME_PARMS {
            let stream = m.mem.i32(map + 4 * (i + 1));
            if stream == -1 {
                continue;
            }
            let vs = gen_set(m, d);
            let v = valueSetValue(m, d, vs, stream, at)?;
            m.mem.set_i32(frame + 4 * i, v);
        }

        if at.wrapping_add(step) > to {
            m.mem.set_i32(frame, at.wrapping_add(step).wrapping_sub(to));
        }

        if klattSynthFrame(m, d, frame)? == 0 {
            stopped = 1;
        }
        at = at.wrapping_add(step);
    }

    m.mem.stack_release(mark);
    Ok((stopped == 0) as i32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn in_range_is_half_open() {
        let mut m = Machine::new();
        let vs = m.mem.alloc(value_set::SIZE as usize);
        m.mem.set_i32(vs + value_set::FROM, 10);
        m.mem.set_i32(vs + value_set::TO, 20);
        assert_eq!(valueSetInRange(&m, vs, 9), 0);
        assert_eq!(valueSetInRange(&m, vs, 10), 1);
        assert_eq!(valueSetInRange(&m, vs, 19), 1);
        assert_eq!(valueSetInRange(&m, vs, 20), 0);
    }
}
