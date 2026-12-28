//! Translated from `src/delta/delta.c`.

use crate::bridge::{dynaBufAddChar, dynaBufChar, dynaBufLength, dynaBufNew, dynaBufReset, vf_eof};
use crate::delta::layout::{
    delta_int_fixed, fielddesc, frame, gencell, node, operand, owner, seg, stack, state, stmt, token, tpos, vars, DK_FIXED, DK_LONG, DK_SHORT,
    DK_SHORT2, DK_SYNC, DK_UBYTE, EVV_WALK_MAX,
};
use crate::delta::{forceErrorBacktrack, reset_field, vassign, vcomp_pta, vinitloc_new, vscanadv, vstmtbl, vtsttmark_tv, EVV_WALKED};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `EVV_AT(delta_stack *, d->stack)`
#[inline]
fn st_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `EVV_AT(delta_vars *, d->vars)`
#[inline]
fn va_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::VARS)
}

/// C: `src/delta/delta.c`, `stmt_length`.
pub fn stmt_length(m: &mut Machine, kind: i32) -> R<i32> {
    let p = vstmtbl(m)?.wrapping_add(kind.wrapping_mul(stmt::SIZE));
    Ok(m.mem.i32(p.wrapping_add(stmt::LENGTH)))
}

/// C: `src/delta/delta.c`, `lpta_loadp`.
pub fn lpta_loadp(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    m.mem.set_u8(d + state::LPTA + tpos::FLAGS, 1);
    let v = m.mem.i32(p + token::VALUE);
    m.mem.set_i32(d + state::LPTA + tpos::NODE, v);
    m.mem.set_i32(d + state::LPTA + tpos::OFFSET, 0);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_loadpn`.
pub fn lpta_loadpn(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    m.mem.set_u8(d + state::LPTA + tpos::FLAGS, 1);
    let v = m.mem.i32(p + token::VALUE);
    m.mem.set_i32(d + state::LPTA + tpos::NODE, v);
    m.mem.set_i32(d + state::LPTA + tpos::OFFSET, 0);
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_loadp`.
pub fn rpta_loadp(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    m.mem.set_u8(d + state::RPTA + tpos::FLAGS, 1);
    let v = m.mem.i32(p + token::VALUE);
    m.mem.set_i32(d + state::RPTA + tpos::NODE, v);
    m.mem.set_i32(d + state::LPTA + tpos::OFFSET, 0);
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_loadpn`.
pub fn rpta_loadpn(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    m.mem.set_u8(d + state::RPTA + tpos::FLAGS, 1);
    let v = m.mem.i32(p + token::VALUE);
    m.mem.set_i32(d + state::RPTA + tpos::NODE, v);
    m.mem.set_i32(d + state::LPTA + tpos::OFFSET, 0);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_rpta_loadp`.
pub fn lpta_rpta_loadp(m: &mut Machine, d: Ref, lp: Ref, rp: Ref) -> R<()> {
    m.mem.set_u8(d + state::RPTA + tpos::FLAGS, 1);
    m.mem.set_u8(d + state::LPTA + tpos::FLAGS, 1);
    let lv = m.mem.i32(lp + token::VALUE);
    m.mem.set_i32(d + state::LPTA + tpos::NODE, lv);
    let rv = m.mem.i32(rp + token::VALUE);
    m.mem.set_i32(d + state::RPTA + tpos::NODE, rv);
    m.mem.set_i32(d + state::RPTA + tpos::OFFSET, 0);
    m.mem.set_i32(d + state::LPTA + tpos::OFFSET, 0);
    Ok(())
}

/// C: `src/delta/delta.c`, `bs_room`.
pub fn bs_room(m: &mut Machine, d: Ref, s: Ref, size: i32) -> R<()> {
    if m.mem.i32(s + stack::LIMIT) <= size {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `bs_push`.
pub fn bs_push(m: &mut Machine, d: Ref, size: i32) -> R<Ref> {
    let s = st_of(m, d);
    bs_room(m, d, s, size)?;
    let top = m.mem.i32(s + stack::TOP).wrapping_sub(size);
    m.mem.set_i32(s + stack::TOP, top);
    let slot = top;
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_sub(size);
    m.mem.set_i32(s + stack::LIMIT, limit);
    Ok(slot)
}

/// C: `src/delta/delta.c`, `bspush_ca`.
pub fn bspush_ca(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    let size = m.mem.i32(st_of(m, d) + stack::CA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 0);
    m.mem.set_i32(slot + frame::VALUE, tag as i32);
    Ok(())
}

/// C: `src/delta/delta.c`, `bsclr_pushca`.
pub fn bsclr_pushca(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    clearDeltaStackBack(m, d)?;

    let s = st_of(m, d);
    let size = m.mem.i32(s + stack::CA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 0);
    m.mem.set_i32(slot + frame::VALUE, tag as i32);
    Ok(())
}

/// C: `src/delta/delta.c`, `bspush_vbot`.
pub fn bspush_vbot(m: &mut Machine, d: Ref) -> R<()> {
    let s = st_of(m, d);
    let size = m.mem.i32(s + stack::SIZE_B8);
    let slot = bs_push(m, d, size)?;

    m.mem.set_i8(slot + frame::KIND, 5);
    let old = getDeltaStackVBot(m, d)?;
    m.mem.set_i32(slot + frame::VALUE, old);
    setDeltaStackVBot(m, d, slot)?;
    Ok(())
}

/// C: `src/delta/delta.c`, `bspop_vbot`.
pub fn bspop_vbot(m: &mut Machine, d: Ref) -> R<()> {
    let slot = m.mem.i32(st_of(m, d) + stack::TOP);
    let v = m.mem.i32(slot + frame::VALUE);
    setDeltaStackVBot(m, d, v)?;
    popDeltaStackTop(m, d)?;
    Ok(())
}

/// C: `src/delta/delta.c`, `bspush_boa`.
pub fn bspush_boa(m: &mut Machine, d: Ref) -> R<()> {
    let size = m.mem.i32(st_of(m, d) + stack::BOA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 4);
    Ok(())
}

/// C: `src/delta/delta.c`, `bspush_nboa`.
pub fn bspush_nboa(m: &mut Machine, d: Ref) -> R<()> {
    let size = m.mem.i32(st_of(m, d) + stack::BOA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 6);
    Ok(())
}

/// `EVV_AT(delta_vars *, d->vars)->compared_equal`
#[inline]
fn compared_equal(m: &Machine, d: Ref) -> i8 {
    m.mem.i8(va_of(m, d) + vars::COMPARED_EQUAL)
}

/// C: `src/delta/delta.c`, `testeq`.
pub fn testeq(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compared_equal(m, d) != 0) as i32)
}

/// C: `src/delta/delta.c`, `testneq`.
pub fn testneq(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compared_equal(m, d) == 0) as i32)
}

/// C: `src/delta/delta.c`, `testgt`.
pub fn testgt(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compared_equal(m, d) != 1) as i32)
}

/// C: `src/delta/delta.c`, `testge`.
pub fn testge(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compared_equal(m, d) == -1) as i32)
}

/// C: `src/delta/delta.c`, `testlt`.
pub fn testlt(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compared_equal(m, d) != -1) as i32)
}

/// C: `src/delta/delta.c`, `testle`.
pub fn testle(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compared_equal(m, d) == 1) as i32)
}

/// C: `src/delta/delta.c`, `test_time`.
pub fn test_time(m: &mut Machine, d: Ref, tag: i16) -> R<i32> {
    let v = va_of(m, d);

    let mark = m.mem.stack_mark();
    let p = m.mem.stack_alloc(tpos::SIZE as usize);
    m.mem.copy(p, d + state::LPTA, tpos::SIZE as usize);
    if vtsttmark_tv(m, d, p, 0)? != 0 {
        m.mem.stack_release(mark);
        return Ok(1);
    }

    m.mem.set_u8(d + state::RPTA + tpos::FLAGS, 1);
    let sp = m.mem.i32(v + vars::SCAN_PTR);
    m.mem.set_i32(d + state::RPTA + tpos::NODE, sp);

    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if vcomp_pta(m, d, d + state::LPTA, d + state::RPTA)? != 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
        if m.mem.i8(v + vars::COMPARED_EQUAL) == 0 {
            break;
        }
        if vscanadv(m, d, 0, 1)? == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
        let sp = m.mem.i32(v + vars::SCAN_PTR);
        m.mem.set_i32(d + state::RPTA + tpos::NODE, sp);
    }

    let s = st_of(m, d);

    let size = m.mem.i32(s + stack::CA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 3);
    m.mem.set_i32(slot + frame::VALUE, tag as i32);

    let size = m.mem.i32(s + stack::SIZE_B0);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 1);
    m.mem.copy(slot + 4, v + vars::SCAN_PTR, 8);

    let marks = m.mem.i32(d + state::FENCE_MARKS);
    let index = m.mem.i32(d + state::FENCE_INDEX);
    let field = m.mem.i8(d + state::LPTA + tpos::FIELD) as u8 as i32;
    let at = m.mem.u8(index + field) as i32;
    m.mem.set_u8(marks + at, 1);

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `test_fence`.
pub fn test_fence(m: &mut Machine, d: Ref, tag: i16, n: u8, chars: Ref) -> R<i32> {
    let v = va_of(m, d);
    let mut settled: i32 = 0;
    let mut i: i8;
    let mut w = EVV_WALK_MAX;

    if n == 0 {
        while settled == 0 {
            EVV_WALKED(m, d, &mut w)?;
            settled = 1;
            i = 0;
            while (i as i32) < m.mem.u8(d + state::NSTMTS) as i32 && settled != 0 {
                let skip = i == m.mem.u8(v + vars::SCAN_FIELD) as i8
                    || m.mem.u8(m.mem.i32(d + state::FENCE_INDEX) + i as i32) != m.mem.u8(d + state::NSTMTS)
                    || FENCED(m, d, m.mem.i32(v + vars::SCAN_PTR), i)? != 0;
                if !skip {
                    settled = 0;
                    if vscanadv(m, d, 0, 1)? == 0 {
                        return Ok(1);
                    }
                }
                i = i.wrapping_add(1);
            }
        }
    } else {
        while settled == 0 {
            EVV_WALKED(m, d, &mut w)?;
            settled = 1;

            i = 0;
            while (i as i32) < n as i32 && settled != 0 {
                let c = m.mem.u8(chars + i as i32);
                let skip = m.mem.u8(m.mem.i32(d + state::FENCE_INDEX) + c as i32) != m.mem.u8(d + state::NSTMTS)
                    || FENCED(m, d, m.mem.i32(v + vars::SCAN_PTR), c as i8)? != 0;
                if !skip {
                    settled = 0;
                    if vscanadv(m, d, 0, 1)? == 0 {
                        return Ok(1);
                    }
                }
                i = i.wrapping_add(1);
            }
        }
    }

    let s = st_of(m, d);

    let size = m.mem.i32(s + stack::CA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 3);
    m.mem.set_i32(slot + frame::VALUE, tag as i32);

    let size = m.mem.i32(s + stack::SIZE_B0);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 1);
    m.mem.copy(slot + 4, v + vars::SCAN_PTR, 8);

    if n == 0 {
        m.mem.set_u8(v + vars::SCAN_HELD, 1);
        return Ok(0);
    }

    i = 0;
    while (i as i32) < n as i32 {
        let c = m.mem.u8(chars + i as i32);
        let marks = m.mem.i32(d + state::FENCE_MARKS);
        let at = m.mem.u8(m.mem.i32(d + state::FENCE_INDEX) + c as i32) as i32;
        m.mem.set_u8(marks + at, 1);
        i = i.wrapping_add(1);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `test_eof`.
pub fn test_eof(m: &mut Machine, d: Ref, lf: i32) -> R<i32> {
    Ok((vf_eof(m, d, lf)? == 0) as i32)
}

/// C: `src/delta/delta.c`, `test_hasval`.
pub fn test_hasval(m: &mut Machine, d: Ref) -> R<i32> {
    let o = m.mem.i32(d + state::OWNER);

    m.mem.set_i32(o + owner::UNKNOWN_1A8, 0);
    m.mem.set_i8(o + owner::UNKNOWN_14, 0);
    Ok(1)
}

/// C: `src/delta/delta.c`, `bspush_ca_scan`.
pub fn bspush_ca_scan(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    let size = m.mem.i32(st_of(m, d) + stack::CA_SIZE);
    let ca = bs_push(m, d, size)?;

    m.mem.set_i8(ca + frame::KIND, 0);
    m.mem.set_i32(ca + frame::VALUE, tag as i32);

    let size = m.mem.i32(st_of(m, d) + stack::SIZE_B0);
    let save = bs_push(m, d, size)?;
    m.mem.set_i8(save + frame::KIND, 1);
    let v = va_of(m, d);
    m.mem.copy(save + frame::VALUE, v + vars::SCAN_PTR, 8);
    Ok(())
}

/// C: `src/delta/delta.c`, `fence`.
pub fn fence(m: &mut Machine, d: Ref, n: i8, chars: Ref) -> R<()> {
    let v = va_of(m, d);
    m.mem.set_i8(v + vars::FENCE_COUNT, n);
    let nst = m.mem.u8(d + state::NSTMTS);
    let index = m.mem.i32(d + state::FENCE_INDEX);
    m.mem.fill(index, nst, nst as usize);

    let mut i: u8 = 0;
    while (i as i32) < (n as u8 as i32) {
        let c = m.mem.u8(chars + i as i32);
        let fc = m.mem.i32(d + state::FENCE_CHARS);
        m.mem.set_u8(fc + i as i32, c);
        let fi = m.mem.i32(d + state::FENCE_INDEX);
        m.mem.set_u8(fi + c as i32, i);
        i = i.wrapping_add(1);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `TFLDS`.
pub fn TFLDS(m: &mut Machine, p: Ref) -> R<Ref> {
    let _ = m;
    Ok(p.wrapping_add(8))
}

/// C: `src/delta/delta.c`, `getDeltaStackVBot`.
pub fn getDeltaStackVBot(m: &mut Machine, d: Ref) -> R<Ref> {
    Ok(m.mem.i32(st_of(m, d) + stack::VBOT))
}

/// C: `src/delta/delta.c`, `setDeltaStackVBot`.
pub fn setDeltaStackVBot(m: &mut Machine, d: Ref, v: Ref) -> R<()> {
    let s = st_of(m, d);
    m.mem.set_i32(s + stack::VBOT, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `popDeltaStackTop`.
pub fn popDeltaStackTop(m: &mut Machine, d: Ref) -> R<Ref> {
    let s = st_of(m, d);
    let slot = m.mem.i32(s + stack::TOP);
    let kind = m.mem.i8(slot + frame::KIND) as i32;

    let size = match kind {
        0 => m.mem.i32(s + stack::CA_SIZE),
        1 => m.mem.i32(s + stack::SIZE_B0),
        2 => {
            let len = m.mem.i32(slot + frame::LENGTH);
            ((len.wrapping_sub(1) & !1) | 1).wrapping_add(m.mem.i32(s + stack::SIZE_AC)).wrapping_add(1)
        }
        3 => m.mem.i32(s + stack::CA_SIZE),
        4 => m.mem.i32(s + stack::BOA_SIZE),
        5 => m.mem.i32(s + stack::SIZE_B8),
        6 => m.mem.i32(s + stack::BOA_SIZE),
        7 => m.mem.i32(s + stack::SIZE_A8),
        _ => return Ok(slot),
    };

    let top = m.mem.i32(s + stack::TOP).wrapping_add(size);
    m.mem.set_i32(s + stack::TOP, top);
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_add(size);
    m.mem.set_i32(s + stack::LIMIT, limit);
    Ok(slot)
}

#[inline]
fn bs_unpop(m: &mut Machine, d: Ref, size: i32) {
    let s = st_of(m, d);
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_add(size);
    m.mem.set_i32(s + stack::LIMIT, limit);
    let s = st_of(m, d);
    let top = m.mem.i32(s + stack::TOP).wrapping_add(size);
    m.mem.set_i32(s + stack::TOP, top);
}

/// C: `src/delta/delta.c`, `vback`.
pub fn vback(m: &mut Machine, d: Ref, depth: i32) -> R<i32> {
    let mut depth = depth;

    if m.mem.i32(va_of(m, d) + vars::ERROR_THROWN) != 0 {
        return Ok(-1);
    }

    let flag = m.mem.i32(d + state::UNKNOWN_3C);
    if flag != 0 {
        m.mem.set_i32(d + state::UNKNOWN_3C, 0);
        return Ok(flag);
    }

    let mut w = EVV_WALK_MAX;

    loop {
        let slot = m.mem.i32(st_of(m, d) + stack::TOP);

        EVV_WALKED(m, d, &mut w)?;

        match m.mem.i8(slot + frame::KIND) as i32 {
            0 => {
                let size = m.mem.i32(st_of(m, d) + stack::CA_SIZE);
                bs_unpop(m, d, size);
                if depth == 0 {
                    return Ok(m.mem.i32(slot + frame::VALUE));
                }
            }

            1 => {
                let size = m.mem.i32(st_of(m, d) + stack::SIZE_B0);
                bs_unpop(m, d, size);
                let v = va_of(m, d);
                m.mem.copy(v + vars::SCAN_PTR, slot + frame::VALUE, 8);
            }

            2 => {
                let s = st_of(m, d);
                let len = m.mem.i32(slot + frame::LENGTH);
                let size = ((len.wrapping_sub(1) & !1) | 1).wrapping_add(m.mem.i32(s + stack::SIZE_AC)).wrapping_add(1);
                bs_unpop(m, d, size);
                let dst = m.mem.i32(slot + frame::VALUE);
                let ac = m.mem.i32(st_of(m, d) + stack::SIZE_AC);
                let n = m.mem.i32(slot + frame::LENGTH);
                m.mem.copy(dst, slot.wrapping_add(ac), n as u32 as usize);
            }

            3 => {
                let size = m.mem.i32(st_of(m, d) + stack::CA_SIZE);
                bs_unpop(m, d, size);
                if depth == 0 && vscanadv(m, d, 0, 1)? != 0 {
                    return Ok(m.mem.i32(slot + frame::VALUE));
                }
            }

            4 => {
                let size = m.mem.i32(st_of(m, d) + stack::BOA_SIZE);
                bs_unpop(m, d, size);
                if depth > 0 {
                    depth -= 1;
                }
            }

            5 => {
                let size = m.mem.i32(st_of(m, d) + stack::SIZE_B8);
                bs_unpop(m, d, size);
                let v = m.mem.i32(slot + frame::VALUE);
                setDeltaStackVBot(m, d, v)?;
            }

            6 => {
                let size = m.mem.i32(st_of(m, d) + stack::BOA_SIZE);
                bs_unpop(m, d, size);
                depth = depth.wrapping_add(1);
            }

            _ => return Ok(-1),
        }
    }
}

/// C: `src/delta/delta.c`, `FENCED`.
pub fn FENCED(m: &mut Machine, d: Ref, table: Ref, idx: i8) -> R<i32> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let at = table.wrapping_add(base.wrapping_add(idx as i32).wrapping_mul(4));
    Ok(((m.mem.i32(at) & 2) != 0) as i32)
}

/// C: `src/delta/delta.c`, `absoluteSyncNumPtr`.
pub fn absoluteSyncNumPtr(m: &mut Machine, p: i32) -> R<i32> {
    let _ = m;
    if p == 0 {
        return Ok(-1);
    }
    Ok(p & !3)
}

/// C: `src/delta/delta.c`, `freeDeltaStackTo`.
pub fn freeDeltaStackTo(m: &mut Machine, d: Ref, to: Ref) -> R<()> {
    let s = st_of(m, d);

    if m.mem.i32(s + stack::SEG) == 0 {
        return Ok(());
    }

    m.mem.set_i32(s + stack::TOP, to);
    let end = m.mem.i32(m.mem.i32(s + stack::SEG) + seg::END);
    let used = end.wrapping_sub(m.mem.i32(s + stack::TOP));
    let limit = m.mem.i32(s + stack::BASE).wrapping_sub(used);
    m.mem.set_i32(s + stack::LIMIT, limit);
    Ok(())
}

/// C: `src/delta/delta.c`, `clearDeltaStackBack`.
pub fn clearDeltaStackBack(m: &mut Machine, d: Ref) -> R<()> {
    let vbot = m.mem.i32(st_of(m, d) + stack::VBOT);
    if m.mem.u8(vbot) == 8 {
        let back = m.mem.i32(va_of(m, d) + vars::BACK);
        freeDeltaStackTo(m, d, back)?;
    } else {
        let vbot = m.mem.i32(st_of(m, d) + stack::VBOT);
        freeDeltaStackTo(m, d, vbot)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `starttest`.
pub fn starttest(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    let v = va_of(m, d);
    m.mem.set_i32(v + vars::TEST_TAG, tag as i32);
    clearDeltaStackBack(m, d)?;

    let size = m.mem.i32(st_of(m, d) + stack::CA_SIZE);
    let slot = bs_push(m, d, size)?;
    m.mem.set_i8(slot + frame::KIND, 0);
    let v = va_of(m, d);
    let t = m.mem.i32(v + vars::TEST_TAG);
    m.mem.set_i32(slot + frame::VALUE, t);

    let v = va_of(m, d);
    m.mem.set_i8(v + vars::TESTING, 1);
    Ok(())
}

/// C: `src/delta/delta.c`, `set3`.
pub fn set3(m: &mut Machine, d: Ref, x: i32, y: i32) -> R<()> {
    let r: i8 = if x < y {
        -1
    } else if x == y {
        0
    } else {
        1
    };
    let v = va_of(m, d);
    m.mem.set_i8(v + vars::COMPARED_EQUAL, r);
    Ok(())
}

/// C: `src/delta/delta.c`, `byte_difference`.
pub fn byte_difference(m: &mut Machine, a: Ref, b: Ref, n: u32) -> R<i32> {
    let mut x = a;
    let mut y = b;
    let mut n = n;
    while n != 0 {
        let cx = m.mem.u8(x);
        let cy = m.mem.u8(y);
        if cx != cy {
            return Ok(cx as i32 - cy as i32);
        }
        n -= 1;
        x = x.wrapping_add(1);
        y = y.wrapping_add(1);
    }
    Ok(0)
}

/// C: `src/delta/delta.c`, `vcompare`.
pub fn vcompare(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    let ak = m.mem.i16(a + operand::KIND);
    let bk = m.mem.i16(b + operand::KIND);
    let ap = m.mem.i32(a + operand::PTR);
    let bp = m.mem.i32(b + operand::PTR);

    match ak {
        DK_UBYTE => {
            set3(m, d, m.mem.u8(ap) as i32, m.mem.u8(bp) as i32)?;
        }

        DK_SHORT => {
            set3(m, d, m.mem.i16(ap) as i32, m.mem.i16(bp) as i32)?;
        }

        DK_LONG => {
            if bk == DK_LONG {
                set3(m, d, m.mem.i32(ap), m.mem.i32(bp))?;
            } else if bk == DK_SHORT2 {
                set3(m, d, m.mem.i32(ap), m.mem.i16(bp) as i32)?;
            }
        }

        DK_SHORT2 => {
            if bk == DK_LONG {
                set3(m, d, m.mem.i16(ap) as i32, m.mem.i32(bp))?;
            } else if bk == DK_SHORT2 {
                set3(m, d, m.mem.i16(ap) as i32, m.mem.i16(bp) as i32)?;
            }
        }

        DK_FIXED => {
            if bk == DK_FIXED {
                set3(m, d, m.mem.i32(ap), m.mem.i32(bp))?;
            } else if bk == DK_LONG {
                set3(m, d, m.mem.i32(ap), delta_int_fixed(m.mem.i32(bp)))?;
            }
        }

        DK_SYNC => {
            let x = absoluteSyncNumPtr(m, m.mem.i32(ap))?;
            let y = absoluteSyncNumPtr(m, m.mem.i32(bp))?;
            let v = va_of(m, d);
            m.mem.set_i8(v + vars::COMPARED_EQUAL, if x == y { 0 } else { 1 });
        }

        _ => {
            if bk != ak {
                let v = va_of(m, d);
                m.mem.set_i8(v + vars::COMPARED_EQUAL, 1);
            } else {
                let len = stmt_length(m, ak as i32)?;
                let r = byte_difference(m, ap, bp, len as u32)? as i8;
                let v = va_of(m, d);
                m.mem.set_i8(v + vars::COMPARED_EQUAL, r);
            }
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `STMTYP`.
pub fn STMTYP(m: &mut Machine, kind: i8) -> R<i16> {
    let e = vstmtbl(m)?.wrapping_add((kind as i32).wrapping_mul(stmt::SIZE));
    let fields = m.mem.i32(e + stmt::FIELDS);
    Ok(m.mem.i16(fields + fielddesc::KIND))
}

/// C: `src/delta/delta.c`, `ONESTM`.
pub fn ONESTM(m: &mut Machine, t: Ref) -> R<i32> {
    Ok(((m.mem.i32(t + node::LINK) & 1) != 0) as i32)
}

/// C: `src/delta/delta.c`, `ALLNSQ`.
pub fn ALLNSQ(m: &mut Machine, t: Ref) -> R<i32> {
    Ok(((m.mem.i32(t + node::LINK) & 2) != 0) as i32)
}

/// C: `src/delta/delta.c`, `NONSEQ`.
pub fn NONSEQ(m: &mut Machine, t: Ref) -> R<i32> {
    Ok(((m.mem.i32(t + node::FLAGS8) & 2) != 0) as i32)
}

/// C: `src/delta/delta.c`, `SETONESTM`.
pub fn SETONESTM(m: &mut Machine, t: Ref) -> R<()> {
    let v = m.mem.i32(t + node::LINK) | 1;
    m.mem.set_i32(t + node::LINK, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `SETALLNSQ`.
pub fn SETALLNSQ(m: &mut Machine, t: Ref) -> R<()> {
    let v = m.mem.i32(t + node::LINK) | 2;
    m.mem.set_i32(t + node::LINK, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `SETNONSEQ`.
pub fn SETNONSEQ(m: &mut Machine, t: Ref) -> R<()> {
    let v = m.mem.i32(t + node::FLAGS8) | 2;
    m.mem.set_i32(t + node::FLAGS8, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `CLRONESTM`.
pub fn CLRONESTM(m: &mut Machine, t: Ref) -> R<()> {
    let v = m.mem.i32(t + node::LINK) & !1;
    m.mem.set_i32(t + node::LINK, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `CLRNONSEQ`.
pub fn CLRNONSEQ(m: &mut Machine, t: Ref) -> R<()> {
    let v = m.mem.i32(t + node::FLAGS8) & !2;
    m.mem.set_i32(t + node::FLAGS8, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `visnonseq`.
pub fn visnonseq(m: &mut Machine, d: Ref, f: u8, l: i32, r: i32) -> R<i32> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let mut i: i8 = 0;

    while (i as i32) < m.mem.u8(d + state::NSTMTS) as i32 {
        let k = base.wrapping_add(i as i32).wrapping_mul(4);
        let next = i == f as i8 || (m.mem.i32(l.wrapping_add(k)) & 1) == 0 || (m.mem.i32(r.wrapping_add(k)) & 1) == 0 || VRSYNC(m, d, l, i)? == r;
        if !next {
            return Ok(1);
        }
        i = i.wrapping_add(1);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `vmergable`.
pub fn vmergable(m: &mut Machine, d: Ref, l: i32, r: i32) -> R<i32> {
    let s = st_of(m, d);

    if m.mem.i32(va_of(m, d) + vars::CTX_BOTH) == 0 || l == r {
        return Ok(1);
    }

    let sl = m.mem.i32(s + stack::SPINE_L);
    let sr = m.mem.i32(s + stack::SPINE_R);
    if l == sl && r == sr {
        return Ok(0);
    }
    if l == sr && r == sl {
        return Ok(0);
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `TVFLDS`.
pub fn TVFLDS(m: &mut Machine, p: Ref) -> R<Ref> {
    let _ = m;
    Ok(p)
}

/// C: `src/delta/delta.c`, `streamName`.
pub fn streamName(m: &mut Machine, st: i8) -> R<Ref> {
    let e = vstmtbl(m)?.wrapping_add((st as i32).wrapping_mul(stmt::SIZE));
    Ok(m.mem.i32(e + stmt::NAME))
}

/// C: `src/delta/delta.c`, `CLRALLNSQ`.
pub fn CLRALLNSQ(m: &mut Machine, t: Ref) -> R<()> {
    let v = m.mem.i32(t + node::LINK) & !2;
    m.mem.set_i32(t + node::LINK, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `bsclear`.
pub fn bsclear(m: &mut Machine, d: Ref) -> R<()> {
    clearDeltaStackBack(m, d)
}

/// C: `src/delta/delta.c`, `bspop_boa`.
pub fn bspop_boa(m: &mut Machine, d: Ref) -> R<Ref> {
    let slot = m.mem.i32(st_of(m, d) + stack::TOP);

    popDeltaStackTop(m, d)?;
    Ok(slot)
}

/// C: `src/delta/delta.c`, `starttest_e`.
pub fn starttest_e(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    starttest(m, d, tag)
}

/// C: `src/delta/delta.c`, `starttest_l`.
pub fn starttest_l(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    starttest(m, d, tag)
}

/// C: `src/delta/delta.c`, `SETFENCE`.
pub fn SETFENCE(m: &mut Machine, d: Ref, table: Ref, idx: i8) -> R<()> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let at = table.wrapping_add(base.wrapping_add(idx as i32).wrapping_mul(4));
    let v = m.mem.i32(at) | 2;
    m.mem.set_i32(at, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `UNSETFENCE`.
pub fn UNSETFENCE(m: &mut Machine, d: Ref, table: Ref, idx: i8) -> R<()> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let at = table.wrapping_add(base.wrapping_add(idx as i32).wrapping_mul(4));
    let v = m.mem.i32(at) & !2;
    m.mem.set_i32(at, v);
    Ok(())
}

/// C: `src/delta/delta.c`, `addfence`.
pub fn addfence(m: &mut Machine, d: Ref, idx: i8) -> R<()> {
    let t = m.mem.i32(d + state::LPTA + tpos::NODE);
    SETFENCE(m, d, t, idx)
}

/// C: `src/delta/delta.c`, `remfence`.
pub fn remfence(m: &mut Machine, d: Ref, idx: i8) -> R<()> {
    let t = m.mem.i32(d + state::LPTA + tpos::NODE);
    UNSETFENCE(m, d, t, idx)
}

/// C: `src/delta/delta.c`, `deltaErrorThrown`.
pub fn deltaErrorThrown(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(m.mem.i32(va_of(m, d) + vars::ERROR_THROWN))
}

/// C: `src/delta/delta.c`, `emptyDeltaStack`.
pub fn emptyDeltaStack(m: &mut Machine, d: Ref) -> R<i32> {
    let back = m.mem.i32(va_of(m, d) + vars::BACK);
    let a8 = m.mem.i32(st_of(m, d) + stack::SIZE_A8);
    Ok((m.mem.u8(back.wrapping_add(a8)) == 8) as i32)
}

/// C: `src/delta/delta.c`, `popDeltaStackFrame`.
pub fn popDeltaStackFrame(m: &mut Machine, d: Ref, to: Ref) -> R<Ref> {
    freeDeltaStackTo(m, d, to)?;
    Ok(to)
}

/// C: `src/delta/delta.c`, `vnspush`.
pub fn vnspush(m: &mut Machine, d: Ref, v: Ref) -> R<()> {
    let s = st_of(m, d);

    let depth = m.mem.i8(s + stack::NAMES_DEPTH).wrapping_add(1);
    m.mem.set_i8(s + stack::NAMES_DEPTH, depth);
    let slot = m.mem.i32(s + stack::NAMES).wrapping_add((m.mem.i8(s + stack::NAMES_DEPTH) as i32).wrapping_mul(8));

    let kind = m.mem.i16(v + operand::KIND);
    m.mem.set_i16(slot + 4, kind);

    let p = m.mem.i32(v + operand::PTR);
    match kind {
        DK_UBYTE => {
            let x = m.mem.i8(p);
            m.mem.set_i8(slot, x);
        }
        DK_LONG | DK_FIXED => {
            let x = m.mem.i32(p);
            m.mem.set_i32(slot, x);
        }
        DK_SHORT | DK_SHORT2 => {
            let x = m.mem.i16(p);
            m.mem.set_i16(slot, x);
        }
        _ => {}
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vadd`.
pub fn vadd(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    let _ = d;
    let ak = m.mem.i16(a + operand::KIND);
    let bk = m.mem.i16(b + operand::KIND);
    let ap = m.mem.i32(a + operand::PTR);
    let bp = m.mem.i32(b + operand::PTR);

    if ak == DK_LONG {
        if bk == DK_LONG {
            let x = m.mem.i32(ap).wrapping_add(m.mem.i32(bp));
            m.mem.set_i32(ap, x);
        } else if bk == DK_SHORT2 {
            let x = (m.mem.i16(bp) as i32).wrapping_add(m.mem.i32(ap));
            m.mem.set_i32(ap, x);
        }
    } else if ak == DK_SHORT2 {
        if bk == DK_LONG {
            let x = (m.mem.i16(ap) as i32).wrapping_add(m.mem.i32(bp)) as i16;
            m.mem.set_i16(ap, x);
        } else if bk == DK_SHORT2 {
            let x = (m.mem.i16(ap) as i32).wrapping_add(m.mem.i16(bp) as i32) as i16;
            m.mem.set_i16(ap, x);
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `gen_cell`.
pub fn gen_cell(m: &mut Machine, d: Ref, marker: u8) -> R<Ref> {
    let v = va_of(m, d);

    if m.mem.u8(m.mem.i32(v + vars::GEN_STMT)) == marker {
        return Ok(v + vars::GEN_NOW);
    }
    Ok(v + vars::GEN_DONE)
}

/// C: `src/delta/delta.c`, `vgen_frame`.
pub fn vgen_frame(m: &mut Machine, d: Ref) -> R<i32> {
    let v = va_of(m, d);
    let cell = gen_cell(m, d, 0xc3)?;
    let mark = m.mem.stack_mark();
    let dst = m.mem.stack_alloc(operand::SIZE as usize);
    let src = m.mem.stack_alloc(operand::SIZE as usize);

    m.mem.set_i32(v + vars::GEN_DST + operand::PTR, cell + gencell::VALUE);
    m.mem.set_i16(v + vars::GEN_DST + operand::KIND, DK_SHORT2);
    m.mem.set_i8(v + vars::GEN_DST + operand::FLAG, 0);

    let x = m.mem.i32(v + vars::GEN_DST + operand::PTR);
    m.mem.set_i32(dst + operand::PTR, x);
    let x = m.mem.i16(v + vars::GEN_DST + operand::KIND);
    m.mem.set_i16(dst + operand::KIND, x);
    let x = m.mem.i8(v + vars::GEN_DST + operand::FLAG);
    m.mem.set_i8(dst + operand::FLAG, x);

    let x = m.mem.i32(v + vars::GEN_SRC + operand::PTR);
    m.mem.set_i32(src + operand::PTR, x);
    let x = m.mem.i16(v + vars::GEN_SRC + operand::KIND);
    m.mem.set_i16(src + operand::KIND, x);
    let x = m.mem.i8(v + vars::GEN_SRC + operand::FLAG);
    m.mem.set_i8(src + operand::FLAG, x);

    vassign(m, d, dst, src)?;

    let f = m.mem.u8(cell + gencell::FLAGS) | 1;
    m.mem.set_u8(cell + gencell::FLAGS, f);
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `vgen_time`.
pub fn vgen_time(m: &mut Machine, d: Ref) -> R<i32> {
    let v = va_of(m, d);
    let cell = gen_cell(m, d, 0xc4)?;

    let t = m.mem.u8(v + vars::GEN_LEN);
    m.mem.set_u8(cell + gencell::TIME, t);
    let f = m.mem.u8(cell + gencell::FLAGS) | 2;
    m.mem.set_u8(cell + gencell::FLAGS, f);
    Ok(0)
}

/// C: `src/delta/delta.c`, `vgen_params`.
pub fn vgen_params(m: &mut Machine, d: Ref) -> R<i32> {
    let v = va_of(m, d);
    let cell = gen_cell(m, d, 0xc5)?;

    let n = m.mem.u8(v + vars::GEN_LEN);
    m.mem.set_u8(cell + gencell::NPARAMS, n);

    if (m.mem.u8(cell + gencell::FLAGS) & 4) == 0 {
        let np = m.mem.u8(v + vars::GEN_NPARAMS);
        let b = dynaBufNew(m, np as u32)?;
        m.mem.set_i32(cell + gencell::PARAMS, b);
    }

    dynaBufReset(m, m.mem.i32(cell + gencell::PARAMS))?;

    let mut i: i32 = 1;
    while i <= m.mem.u8(v + vars::GEN_NPARAMS) as i32 {
        let at = m.mem.i32(v + vars::GEN_AT);
        let c = m.mem.i8(at);

        m.mem.set_i32(v + vars::GEN_AT, at.wrapping_add(1));
        dynaBufAddChar(m, m.mem.i32(cell + gencell::PARAMS), c, 0)?;
        i += 1;
    }

    let f = m.mem.u8(cell + gencell::FLAGS) | 4;
    m.mem.set_u8(cell + gencell::FLAGS, f);
    Ok(0)
}

/// C: `src/delta/delta.c`, `vgen_copy`.
pub fn vgen_copy(m: &mut Machine, d: Ref) -> R<i32> {
    let v = va_of(m, d);
    let now = v + vars::GEN_NOW;
    let done = v + vars::GEN_DONE;

    if (m.mem.u8(now + gencell::FLAGS) & 1) == 0 {
        return Ok(0xf5);
    }
    if (m.mem.u8(now + gencell::FLAGS) & 2) == 0 {
        return Ok(0xf5);
    }
    if (m.mem.u8(now + gencell::FLAGS) & 4) == 0 {
        return Ok(0xf5);
    }

    let x = m.mem.i32(now + gencell::VALUE);
    m.mem.set_i32(done + gencell::VALUE, x);
    let x = m.mem.u8(now + gencell::TIME);
    m.mem.set_u8(done + gencell::TIME, x);
    let x = m.mem.u8(now + gencell::NPARAMS);
    m.mem.set_u8(done + gencell::NPARAMS, x);

    let len = dynaBufLength(m, m.mem.i32(now + gencell::PARAMS))? as u8;
    m.mem.set_u8(v + vars::GEN_LEN, len);

    dynaBufReset(m, m.mem.i32(done + gencell::PARAMS))?;

    let mut i: i32 = 0;
    while i < m.mem.u8(v + vars::GEN_LEN) as i32 {
        let c = dynaBufChar(m, m.mem.i32(now + gencell::PARAMS), i)?;
        dynaBufAddChar(m, m.mem.i32(done + gencell::PARAMS), c, 0)?;
        i += 1;
    }

    let f = m.mem.u8(done + gencell::FLAGS) | 1;
    m.mem.set_u8(done + gencell::FLAGS, f);
    let f = m.mem.u8(done + gencell::FLAGS) | 2;
    m.mem.set_u8(done + gencell::FLAGS, f);
    let f = m.mem.u8(done + gencell::FLAGS) | 4;
    m.mem.set_u8(done + gencell::FLAGS, f);

    Ok(0)
}

/// C: `src/delta/delta.c`, `gen_framedur`.
pub fn gen_framedur(m: &mut Machine, d: Ref, cell: Ref, loc: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let dst = m.mem.stack_alloc(operand::SIZE as usize);
    let src = m.mem.stack_alloc(operand::SIZE as usize);

    m.mem.set_i32(dst + operand::PTR, cell + gencell::VALUE);
    m.mem.set_i16(dst + operand::KIND, DK_LONG);
    m.mem.set_i8(dst + operand::FLAG, 0);

    vinitloc_new(m, d, src, loc)?;
    vassign(m, d, dst, src)?;

    let f = m.mem.u8(cell + gencell::FLAGS) | 1;
    m.mem.set_u8(cell + gencell::FLAGS, f);
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `gen_timestm`.
pub fn gen_timestm(m: &mut Machine, cell: Ref, when: u8) -> R<()> {
    m.mem.set_u8(cell + gencell::TIME, when);
    let f = m.mem.u8(cell + gencell::FLAGS) | 2;
    m.mem.set_u8(cell + gencell::FLAGS, f);
    Ok(())
}

/// C: `src/delta/delta.c`, `gen_params`.
pub fn gen_params(m: &mut Machine, cell: Ref, count: u8, n: u8, str: Ref) -> R<()> {
    let mut str = str;

    m.mem.set_u8(cell + gencell::NPARAMS, count);

    if (m.mem.u8(cell + gencell::FLAGS) & 4) == 0 {
        let b = dynaBufNew(m, n as u32)?;
        m.mem.set_i32(cell + gencell::PARAMS, b);
    }

    dynaBufReset(m, m.mem.i32(cell + gencell::PARAMS))?;

    let mut i: i32 = 1;
    while i <= n as i32 {
        let c = m.mem.u8(str) as i8;
        dynaBufAddChar(m, m.mem.i32(cell + gencell::PARAMS), c, 0)?;
        str = str.wrapping_add(1);
        i += 1;
    }

    let f = m.mem.u8(cell + gencell::FLAGS) | 4;
    m.mem.set_u8(cell + gencell::FLAGS, f);
    Ok(())
}

/// C: `src/delta/delta.c`, `gendef_framedur`.
pub fn gendef_framedur(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let cell = va_of(m, d) + vars::GEN_NOW;
    gen_framedur(m, d, cell, loc)
}

/// C: `src/delta/delta.c`, `gendef_timestm`.
pub fn gendef_timestm(m: &mut Machine, d: Ref, when: u8) -> R<()> {
    let cell = va_of(m, d) + vars::GEN_NOW;
    gen_timestm(m, cell, when)
}

/// C: `src/delta/delta.c`, `gendef_params`.
pub fn gendef_params(m: &mut Machine, d: Ref, count: u8, n: u8, str: Ref) -> R<()> {
    let cell = va_of(m, d) + vars::GEN_NOW;
    gen_params(m, cell, count, n, str)
}

/// C: `src/delta/delta.c`, `gencur_framedur`.
pub fn gencur_framedur(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let cell = va_of(m, d) + vars::GEN_DONE;
    gen_framedur(m, d, cell, loc)
}

/// C: `src/delta/delta.c`, `gencur_timestm`.
pub fn gencur_timestm(m: &mut Machine, d: Ref, when: u8) -> R<()> {
    let cell = va_of(m, d) + vars::GEN_DONE;
    gen_timestm(m, cell, when)
}

/// C: `src/delta/delta.c`, `gencur_params`.
pub fn gencur_params(m: &mut Machine, d: Ref, count: u8, n: u8, str: Ref) -> R<()> {
    let cell = va_of(m, d) + vars::GEN_DONE;
    gen_params(m, cell, count, n, str)
}

/// C: `src/delta/delta.c`, `gen_copy`.
pub fn gen_copy(m: &mut Machine, d: Ref) -> R<i32> {
    vgen_copy(m, d)
}

/// C: `src/delta/delta.c`, `vsub`.
pub fn vsub(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    let _ = d;
    let ak = m.mem.i16(a + operand::KIND);
    let bk = m.mem.i16(b + operand::KIND);
    let ap = m.mem.i32(a + operand::PTR);
    let bp = m.mem.i32(b + operand::PTR);

    if ak == DK_LONG {
        if bk == DK_LONG {
            let x = m.mem.i32(ap).wrapping_sub(m.mem.i32(bp));
            m.mem.set_i32(ap, x);
        } else if bk == DK_SHORT2 {
            let x = m.mem.i32(ap).wrapping_sub(m.mem.i16(bp) as i32);
            m.mem.set_i32(ap, x);
        }
    } else if ak == DK_SHORT2 {
        if bk == DK_LONG {
            let x = (m.mem.i16(ap) as i32).wrapping_sub(m.mem.i32(bp)) as i16;
            m.mem.set_i16(ap, x);
        } else if bk == DK_SHORT2 {
            let x = (m.mem.i16(ap) as i32).wrapping_sub(m.mem.i16(bp) as i32) as i16;
            m.mem.set_i16(ap, x);
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vmult`.
pub fn vmult(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    let _ = d;
    let ak = m.mem.i16(a + operand::KIND);
    let bk = m.mem.i16(b + operand::KIND);
    let ap = m.mem.i32(a + operand::PTR);
    let bp = m.mem.i32(b + operand::PTR);

    if ak == DK_LONG {
        if bk == DK_LONG {
            let x = m.mem.i32(ap).wrapping_mul(m.mem.i32(bp));
            m.mem.set_i32(ap, x);
        } else if bk == DK_SHORT2 {
            let x = (m.mem.i16(bp) as i32).wrapping_mul(m.mem.i32(ap));
            m.mem.set_i32(ap, x);
        }
    } else if ak == DK_SHORT2 {
        if bk == DK_LONG {
            let x = (m.mem.i16(ap) as i32).wrapping_mul(m.mem.i32(bp)) as i16;
            m.mem.set_i16(ap, x);
        } else if bk == DK_SHORT2 {
            let x = (m.mem.i16(ap) as i32).wrapping_mul(m.mem.i16(bp) as i32) as i16;
            m.mem.set_i16(ap, x);
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `divzero`.
pub fn divzero(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

fn div_or_fault(m: &mut Machine, x: i32, y: i32) -> R<i32> {
    match x.checked_div(y) {
        Some(q) => Ok(q),
        None => Err(m.fault("vdiv: division by nought")),
    }
}

/// C: `src/delta/delta.c`, `vdiv`.
pub fn vdiv(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    let ak = m.mem.i16(a + operand::KIND);
    let bk = m.mem.i16(b + operand::KIND);
    let ap = m.mem.i32(a + operand::PTR);
    let bp = m.mem.i32(b + operand::PTR);

    if ak == DK_LONG {
        if bk == DK_LONG {
            if m.mem.i32(bp) == 0 {
                divzero(m, d)?;
            }
            let x = div_or_fault(m, m.mem.i32(ap), m.mem.i32(bp))?;
            m.mem.set_i32(ap, x);
        } else if bk == DK_SHORT2 {
            if m.mem.i16(bp) == 0 {
                divzero(m, d)?;
            }
            let x = div_or_fault(m, m.mem.i32(ap), m.mem.i16(bp) as i32)?;
            m.mem.set_i32(ap, x);
        }
    } else if ak == DK_SHORT2 {
        if bk == DK_LONG {
            if m.mem.i32(bp) == 0 {
                divzero(m, d)?;
            }
            let x = div_or_fault(m, m.mem.i16(ap) as i32, m.mem.i32(bp))? as i16;
            m.mem.set_i16(ap, x);
        } else if bk == DK_SHORT2 {
            if m.mem.i16(bp) == 0 {
                divzero(m, d)?;
            }
            let x = div_or_fault(m, m.mem.i16(ap) as i32, m.mem.i16(bp) as i32)? as i16;
            m.mem.set_i16(ap, x);
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vnegate`.
pub fn vnegate(m: &mut Machine, d: Ref, a: Ref) -> R<()> {
    let _ = d;
    let ak = m.mem.i16(a + operand::KIND);
    let ap = m.mem.i32(a + operand::PTR);

    if ak == DK_LONG {
        let x = m.mem.i32(ap).wrapping_mul(-1);
        m.mem.set_i32(ap, x);
    } else if ak == DK_SHORT2 {
        let x = (m.mem.i16(ap) as i32).wrapping_mul(-1) as i16;
        m.mem.set_i16(ap, x);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vcompareTypeCheck`.
pub fn vcompareTypeCheck(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    let ak = m.mem.i16(a + operand::KIND);
    let bk = m.mem.i16(b + operand::KIND);

    let r = match ak {
        DK_UBYTE => bk == DK_UBYTE,
        DK_SHORT => bk == DK_SHORT,
        DK_LONG | DK_SHORT2 => (DK_SHORT2..=DK_LONG).contains(&bk),
        DK_SYNC => bk == DK_SYNC,
        _ => ak >= 0 && (ak as i32) < m.mem.u8(d + state::NSTMTS) as i32,
    };
    Ok(r as i32)
}

/// C: `src/delta/delta.c`, `VLSYNC`.
pub fn VLSYNC(m: &mut Machine, t: Ref, i: i8) -> R<i32> {
    let p = m.mem.i32(t.wrapping_add(node::SYNCS).wrapping_add(4 * i as i32)) & !3;

    if p == 0 {
        return Ok(p);
    }
    if (m.mem.i32(p) & 2) != 0 {
        return Ok(p);
    }
    Ok(m.mem.i32(p) & !3)
}

/// C: `src/delta/delta.c`, `VRSYNC`.
pub fn VRSYNC(m: &mut Machine, d: Ref, t: Ref, i: i8) -> R<i32> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let p = m.mem.i32(t.wrapping_add(base.wrapping_add(i as i32).wrapping_mul(4))) & !3;

    if p == 0 {
        return Ok(p);
    }
    if (m.mem.i32(p) & 2) != 0 {
        return Ok(p);
    }
    Ok(m.mem.i32(p.wrapping_add(4)) & !3)
}

/// C: `src/delta/delta.c`, `gcql`.
pub fn gcql(m: &mut Machine, d: Ref, at: i32, f: i8, i: i8) -> R<i32> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let mut at = at;

    while (m.mem.i32(at.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4))) & 1) == 0 {
        at = VLSYNC(m, at, i)?;
    }

    Ok(at)
}

/// C: `src/delta/delta.c`, `gcqr`.
pub fn gcqr(m: &mut Machine, d: Ref, at: i32, f: i8, i: i8) -> R<i32> {
    let base = m.mem.i32(va_of(m, d) + vars::FENCE_BASE);
    let mut at = at;

    while (m.mem.i32(at.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4))) & 1) == 0 {
        at = VRSYNC(m, d, at, i)?;
    }

    Ok(at)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> (Machine, Ref) {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let v = m.mem.alloc(vars::SIZE as usize);
        let s = m.mem.alloc(stack::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_i32(d + state::STACK, s);
        (m, d)
    }

    fn operand_of(m: &mut Machine, kind: i16, ptr: Ref) -> Ref {
        let o = m.mem.alloc(operand::SIZE as usize);
        m.mem.set_i32(o + operand::PTR, ptr);
        m.mem.set_i16(o + operand::KIND, kind);
        o
    }

    #[test]
    fn set3_and_the_tests_read_the_same_byte() {
        let (mut m, d) = machine();
        set3(&mut m, d, 1, 2).unwrap();
        assert_eq!(testeq(&mut m, d).unwrap(), 1);
        assert_eq!(testneq(&mut m, d).unwrap(), 0);
        assert_eq!(testge(&mut m, d).unwrap(), 1);
        assert_eq!(testlt(&mut m, d).unwrap(), 0);
        set3(&mut m, d, 5, 5).unwrap();
        assert_eq!(testeq(&mut m, d).unwrap(), 0);
        set3(&mut m, d, 9, 5).unwrap();
        assert_eq!(testle(&mut m, d).unwrap(), 1);
        assert_eq!(testgt(&mut m, d).unwrap(), 0);
    }

    #[test]
    fn byte_difference_answers_the_first_difference() {
        let (mut m, _) = machine();
        let a = m.mem.strdup(b"abcz");
        let b = m.mem.strdup(b"abca");
        assert_eq!(byte_difference(&mut m, a, b, 4).unwrap(), b'z' as i32 - b'a' as i32);
        assert_eq!(byte_difference(&mut m, b, a, 4).unwrap(), b'a' as i32 - b'z' as i32);
        assert_eq!(byte_difference(&mut m, a, b, 3).unwrap(), 0);
    }

    #[test]
    fn vcompare_widens_like_c() {
        let (mut m, d) = machine();
        let x = m.mem.alloc(4);
        let y = m.mem.alloc(4);
        m.mem.set_i32(x, -5);
        m.mem.set_i16(y, -4);
        let a = operand_of(&mut m, DK_LONG, x);
        let b = operand_of(&mut m, DK_SHORT2, y);
        vcompare(&mut m, d, a, b).unwrap();
        assert_eq!(compared_equal(&m, d), -1);
        m.mem.set_u8(x, 0xff);
        m.mem.set_u8(y, 1);
        let a = operand_of(&mut m, DK_UBYTE, x);
        let b = operand_of(&mut m, DK_UBYTE, y);
        vcompare(&mut m, d, a, b).unwrap();
        assert_eq!(compared_equal(&m, d), 1);
    }

    #[test]
    fn arithmetic_keeps_the_left_width() {
        let (mut m, d) = machine();
        let x = m.mem.alloc(4);
        let y = m.mem.alloc(4);
        m.mem.set_i16(x, 32767);
        m.mem.set_i32(y, 1);
        let a = operand_of(&mut m, DK_SHORT2, x);
        let b = operand_of(&mut m, DK_LONG, y);
        vadd(&mut m, d, a, b).unwrap();
        assert_eq!(m.mem.i16(x), -32768);
        vnegate(&mut m, d, a).unwrap();
        assert_eq!(m.mem.i16(x), -32768);
        m.mem.set_i16(x, -7);
        m.mem.set_i32(y, 2);
        vdiv(&mut m, d, a, b).unwrap();
        assert_eq!(m.mem.i16(x), -3);
        m.mem.set_i32(y, 0);
        assert!(vdiv(&mut m, d, a, b).is_err());
    }

    #[test]
    fn the_stack_pushes_and_unwinds() {
        let (mut m, d) = machine();
        let s = st_of(&m, d);
        let block = m.mem.alloc(256);
        m.mem.set_i32(s + stack::TOP, block + 256);
        m.mem.set_i32(s + stack::LIMIT, 256);
        m.mem.set_i32(s + stack::CA_SIZE, 10);
        m.mem.set_i32(s + stack::BOA_SIZE, 2);
        bspush_ca(&mut m, d, 7).unwrap();
        bspush_boa(&mut m, d).unwrap();
        bspush_ca(&mut m, d, 9).unwrap();
        assert_eq!(m.mem.i32(s + stack::LIMIT), 256 - 22);
        assert_eq!(vback(&mut m, d, 1).unwrap(), 7);
        assert_eq!(m.mem.i32(s + stack::TOP), block + 256);
        assert_eq!(m.mem.i32(s + stack::LIMIT), 256);
    }

    #[test]
    fn sync_numbers_drop_their_low_bits() {
        let (mut m, _) = machine();
        assert_eq!(absoluteSyncNumPtr(&mut m, 0).unwrap(), -1);
        assert_eq!(absoluteSyncNumPtr(&mut m, 0x1007).unwrap(), 0x1004);
    }
}
