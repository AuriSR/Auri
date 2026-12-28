//! Translated from `src/delta/delta.c`.

use crate::bridge::actdlookup;
use crate::delta::layout::{fielddesc, loc, operand, stack, state, stmt, token, tpos, vars, DK_LONG, DK_SHORT, DK_SHORT2, DK_UBYTE, EVV_WALK_MAX};
use crate::delta::tables::{delta_ETI2WPM_Table, delta_LnTable, delta_MidlineVals, delta_frequencyInHz, delta_frequencyInST};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `(int32_t)0x80000001u`
const NO_ANSWER: i32 = 0x8000_0001_u32 as i32;

/// `&vstmtbl[f]`
fn stmt_entry(m: &mut Machine, f: i32) -> R<Ref> {
    Ok(vstmtbl(m)? + f * stmt::SIZE)
}

/// `e->fields[0].kind`
fn field0_kind(m: &Machine, e: Ref) -> i16 {
    let fields = m.mem.i32(e + stmt::FIELDS);
    m.mem.i16(fields + fielddesc::KIND)
}

/// `e->fields[0].flag`
fn field0_flag(m: &Machine, e: Ref) -> i8 {
    let fields = m.mem.i32(e + stmt::FIELDS);
    m.mem.i8(fields + fielddesc::FLAG)
}

/// `((const int32_t *)node)[i]`
fn word(m: &Machine, node: i32, i: i32) -> i32 {
    m.mem.i32(node.wrapping_add(4 * i))
}

/// C: `src/delta/delta.c`, `ctxt_clstr`.
pub fn ctxt_clstr(m: &mut Machine, d: Ref, t: i32, f: i8) -> R<i32> {
    let e = stmt_entry(m, f as i32)?;
    let mut a = vgetsc(m, d, 1, 1, t, f as u8)?;
    let b = vgetsc(m, d, 0, 1, t, f as u8)?;

    let mut w = EVV_WALK_MAX;

    while a != b {
        EVV_WALKED(m, d, &mut w)?;

        if a != 0 && (m.mem.i32(a) & 2) != 0 {
            let va = m.mem.i32(d + state::VARS);
            let fb = m.mem.i32(va + vars::FENCE_BASE);
            a = word(m, a, fb + f as i32) & -4;
            continue;
        }

        let kind = field0_kind(m, e);
        if kind == DK_LONG {
            let flds = TFLDS(m, a)?;
            let at = stmt_get(m, e, 0, flds)?;
            if m.mem.i32(at) != 0 {
                return Ok(0);
            }
        } else if kind == DK_SHORT2 {
            let flds = TFLDS(m, a)?;
            let at = stmt_get(m, e, 0, flds)?;
            if m.mem.i16(at) != 0 {
                return Ok(0);
            }
        }

        a = word(m, a, 1) & -4;
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `chstream`.
pub fn chstream(m: &mut Machine, d: Ref, v: i16, f: u8) -> R<i32> {
    let va = m.mem.i32(d + state::VARS);
    let s = m.mem.i32(d + state::STACK);

    loop {
        let sp = m.mem.i32(va + vars::SCAN_PTR);
        let fb = m.mem.i32(va + vars::FENCE_BASE);
        if (word(m, sp, fb + f as i32) & 1) != 0 {
            break;
        }
        if vscanadv(m, d, 0, 1)? == 0 {
            return Ok(1);
        }
    }

    let room = m.mem.i32(s + stack::CA_SIZE) + m.mem.i32(s + stack::SIZE_B0);
    bs_room(m, d, s, room)?;

    let ca = m.mem.i32(s + stack::CA_SIZE);
    let top = m.mem.i32(s + stack::TOP) - ca;
    m.mem.set_i32(s + stack::TOP, top);
    let ctx = top;
    let limit = m.mem.i32(s + stack::LIMIT) - ca;
    m.mem.set_i32(s + stack::LIMIT, limit);
    m.mem.set_u8(ctx, 3);
    m.mem.set_i32(ctx + 4, v as i32);

    let b0 = m.mem.i32(s + stack::SIZE_B0);
    let top = m.mem.i32(s + stack::TOP) - b0;
    m.mem.set_i32(s + stack::TOP, top);
    let pos = top;
    let limit = m.mem.i32(s + stack::LIMIT) - b0;
    m.mem.set_i32(s + stack::LIMIT, limit);
    m.mem.set_u8(pos, 1);
    m.mem.copy(pos + 4, va + vars::SCAN_PTR, 8);

    let fence_marks = m.mem.i32(d + state::FENCE_MARKS);
    let fence_index = m.mem.i32(d + state::FENCE_INDEX);
    let ix = m.mem.u8(fence_index + f as i32) as i32;
    m.mem.set_u8(fence_marks + ix, 1);
    m.mem.set_u8(va + vars::SCAN_FIELD, f);
    Ok(0)
}

/// C: `src/delta/delta.c`, `calcWPM2ETI`.
pub fn calcWPM2ETI(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let tab = &delta_ETI2WPM_Table;
    let mut hi: i16 = 0xfb;
    let mut lo: i16 = 0;
    let v = m.mem.i16(in_ + loc::FIELD);

    if v < tab[0] {
        m.mem.set_i16(out + loc::FIELD, tab[0]);
        return Ok(0);
    }
    if v >= tab[250] {
        m.mem.set_i16(out + loc::FIELD, tab[250]);
        return Ok(0);
    }

    while hi > lo {
        let mid = (lo as i32 + (hi as i32 - lo as i32) / 2) as i16;

        if v != tab[mid as usize] && (hi as i32 - lo as i32) >= 2 {
            if v < tab[mid as usize] {
                hi = mid;
            } else {
                lo = mid;
            }
            continue;
        }

        if v == tab[mid as usize] || hi == lo {
            m.mem.set_i16(out + loc::FIELD, mid);
            return Ok(0);
        }

        let mut a = v as i32 - tab[hi as usize] as i32;
        let mut b = v as i32 - tab[lo as usize] as i32;
        if a < 0 {
            a = -a;
        }
        if b < 0 {
            b = -b;
        }
        m.mem.set_i16(out + loc::FIELD, if a < b { hi } else { lo });
        return Ok(0);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `calcST2HZ`.
pub fn calcST2HZ(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let shift: i16;
    let mut v = m.mem.i32(in_ + loc::VALUE) as i16;
    let mut idx: i16;
    let mut hz: i16;

    v = (v as i32).wrapping_mul(100) as i16;
    let vi = v as i32;

    if vi > 0x1770 {
        shift = ((vi - 0x1770) / 0x4b0 + 1) as i16;
        idx = (vi - shift as i32 * 0x4b0) as i16;
        idx = ((idx as i32 - 0x12c0) / 10) as i16;
        hz = delta_frequencyInHz[idx as usize] as i16;
        hz = (hz as i32).wrapping_shl(shift as u32) as i16;
    } else if vi < 0x12c0 {
        shift = ((0x12c0 - vi) / 0x4b0 + 1) as i16;
        idx = (vi + shift as i32 * 0x4b0) as i16;
        idx = ((idx as i32 - 0x12c0) / 10) as i16;
        hz = delta_frequencyInHz[idx as usize] as i16;
        hz = (hz as i32).wrapping_shr(shift as u32) as i16;
    } else {
        idx = ((vi - 0x12c0) / 10) as i16;
        hz = delta_frequencyInHz[idx as usize] as i16;
    }

    m.mem.set_i16(out + loc::FIELD, hz);
    Ok(0)
}

fn hz2st_scan(v: i16, st: i16) -> i16 {
    let mut i: i16 = 0;
    while i < 0x7a {
        if delta_frequencyInHz[i as usize] >= v as i32 {
            return delta_frequencyInST[i as usize] as i16;
        }
        i += 1;
    }
    st
}

/// C: `src/delta/delta.c`, `calcHZ2ST`.
pub fn calcHZ2ST(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let mut v = m.mem.i16(in_ + loc::FIELD);
    let mut oct: i16 = 0;
    let mut st: i16 = 0;

    v = (v as i32).wrapping_mul(100) as i16;

    if v as i32 > 0x65f4 {
        while v as i32 > 0x6633 {
            v >>= 1;
            oct = oct.wrapping_add(1);
        }
        st = hz2st_scan(v, st);
        st = (st as i32 + oct as i32 * 0x4b0) as i16;
    } else if (v as i32) < 0x32c8 {
        while (v as i32) < 0x3319 {
            v = ((v as i32 as u32) << 1) as i16;
            oct = oct.wrapping_add(1);
        }
        st = hz2st_scan(v, st);
        st = (st as i32 - oct as i32 * 0x4b0) as i16;
    } else {
        st = hz2st_scan(v, st);
    }

    m.mem.set_i16(out + loc::FIELD, st);
    Ok(0)
}

/// C: `src/delta/delta.c`, `project_rl`.
pub fn project_rl(m: &mut Machine, d: Ref, t: Ref, unused_10: i32, unused_14: i32, l: Ref, r: Ref, f: u8) -> R<()> {
    let _ = (unused_10, unused_14);
    let v = m.mem.i32(d + state::VARS);
    let fb = m.mem.i32(v + vars::FENCE_BASE) + f as i32;
    let f = f as i32;

    let x = word(m, t, fb) | 1;
    m.mem.set_i32(t + 4 * fb, x);
    CLRONESTM(m, t)?;

    if ALLNSQ(m, t)? != 0 {
        let nsq = m.mem.i32(v + vars::NSQ_MARKS);
        if m.mem.i8(nsq + f) == 0 {
            CLRALLNSQ(m, t)?;
        }
    }

    if l == r {
        return Ok(());
    }

    let x = (word(m, t, 3 + f) & 3) | l;
    m.mem.set_i32(t + 4 * (3 + f), x);
    let x = (word(m, t, fb) & 3) | r;
    m.mem.set_i32(t + 4 * fb, x);

    if l != 0 && (m.mem.i32(l) & 2) != 0 {
        let x = (word(m, l, fb) & 3) | t;
        m.mem.set_i32(l + 4 * fb, x);
    } else {
        m.mem.set_i32(l.wrapping_add(4), t);
    }

    if r != 0 && (m.mem.i32(r) & 2) != 0 {
        let x = (word(m, r, 3 + f) & 3) | t;
        m.mem.set_i32(r + 4 * (3 + f), x);
    } else {
        m.mem.set_i32(r, t);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `actd_lookup`.
#[allow(clippy::explicit_counter_loop)]
pub fn actd_lookup(m: &mut Machine, d: Ref, n: i16, outl: Ref, outr: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if vprt_range(m, d, d + state::LPTA, d + state::RPTA)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let entry = m.mem.i32(d + state::ACT_TABLE) + n as i32 * 0x28;
    let lnode = m.mem.i32(d + state::LPTA + tpos::NODE);
    let rnode = m.mem.i32(d + state::RPTA + tpos::NODE);
    let mut p = actdlookup(m, d, lnode, rnode, entry)?;
    if p == 0 {
        return Ok(1);
    }

    m.mem.copy(v + vars::UNKNOWN_11EC, p + 2, 2);

    for which in 0..=1 {
        let count = m.mem.u8(p);
        let mut node = m.mem.i32(d + state::LPTA + tpos::NODE);
        let mut steps: i32 = 0;

        p += 1;
        if count == 0xff {
            continue;
        }

        while steps < count as i32 {
            if node != 0 && (m.mem.i32(node) & 2) != 0 {
                let fb = m.mem.i32(v + vars::FENCE_BASE);
                let e8 = m.mem.u8(entry + 8) as i32;
                node = word(m, node, fb + e8) & -4;
                continue;
            }
            node = word(m, node, 1) & -4;
            steps += 1;
        }

        if which == 0 {
            if outl != 0 {
                m.mem.set_i32(outl + token::VALUE, node);
            }
        } else if outr != 0 {
            m.mem.set_i32(outr + token::VALUE, node);
        }
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `vproj_r`.
pub fn vproj_r(m: &mut Machine, d: Ref, t: Ref, at: Ref, f: u8) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let fb = m.mem.i32(v + vars::FENCE_BASE) + f as i32;

    if (word(m, t, fb) & 1) != 0 {
        return Ok(1);
    }

    if m.mem.i32(v + vars::CTX_BOTH) != 0 {
        vgetsc(m, d, 1, 1, t, f)?;
        vgetsc(m, d, 0, 1, t, f)?;
    }

    let next = word(m, at, fb) & -4;

    let after = if next != 0 && (m.mem.i32(next) & 2) != 0 { next } else { word(m, next, 1) & -4 };

    project_rl(m, d, t, at, after, at, next, f)?;

    if NONSEQ(m, t)? != 0 && m.mem.i32(v + vars::RELINK) != 0 {
        DELSPINE(m, d, t)?;
        INSSPINEL(m, d, t, after)?;
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `conj_merge`.
pub fn conj_merge(m: &mut Machine, d: Ref, tok: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let start = m.mem.i32(tok + token::VALUE);
    let mut node = start;
    let mut w = EVV_WALK_MAX;

    let sp = m.mem.i32(v + vars::SCAN_PTR);
    if visleft(m, d, sp, start)? != 0 {
        while node != m.mem.i32(v + vars::SCAN_PTR) {
            EVV_WALKED(m, d, &mut w)?;

            if node == 0 || (m.mem.i32(node) & 2) == 0 {
                return Ok(1);
            }
            let sf = m.mem.u8(v + vars::SCAN_FIELD) as i32;
            node = word(m, node, 3 + sf) & -4;
        }
        if m.mem.u8(v + vars::SCAN_REV) == 0 {
            let sp = m.mem.i32(v + vars::SCAN_PTR);
            m.mem.set_i32(tok + token::VALUE, sp);
        }
        return Ok(0);
    }

    let sp = m.mem.i32(v + vars::SCAN_PTR);
    if visright(m, d, sp, start)? != 0 {
        while node != m.mem.i32(v + vars::SCAN_PTR) {
            EVV_WALKED(m, d, &mut w)?;

            if node == 0 || (m.mem.i32(node) & 2) == 0 {
                return Ok(1);
            }
            let fb = m.mem.i32(v + vars::FENCE_BASE);
            let sf = m.mem.u8(v + vars::SCAN_FIELD) as i32;
            node = word(m, node, fb + sf) & -4;
        }
        if m.mem.u8(v + vars::SCAN_REV) == 1 {
            let sp = m.mem.i32(v + vars::SCAN_PTR);
            m.mem.set_i32(tok + token::VALUE, sp);
        }
        return Ok(0);
    }

    if m.mem.i32(v + vars::SCAN_PTR) != start {
        return Ok(1);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `vproj_l`.
pub fn vproj_l(m: &mut Machine, d: Ref, t: Ref, at: Ref, f: u8) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let fb = m.mem.i32(v + vars::FENCE_BASE) + f as i32;

    if (word(m, t, fb) & 1) != 0 {
        return Ok(1);
    }

    if m.mem.i32(v + vars::CTX_BOTH) != 0 {
        vgetsc(m, d, 1, 1, t, f)?;
        vgetsc(m, d, 0, 1, t, f)?;
    }

    let prev = word(m, at, 3 + f as i32) & -4;

    let before = if prev != 0 && (m.mem.i32(prev) & 2) != 0 { prev } else { m.mem.i32(prev) & -4 };

    project_rl(m, d, t, before, at, prev, at, f)?;

    if NONSEQ(m, t)? != 0 && m.mem.i32(v + vars::RELINK) != 0 {
        DELSPINE(m, d, t)?;
        INSSPINER(m, d, t, before)?;
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `proj_r`.
pub fn proj_r(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let refused = vsync_tv(m, d, d + state::LPTA)? == 0 || {
        let r = m.mem.i32(d + state::RPTA + tpos::NODE);
        let l = m.mem.i32(d + state::LPTA + tpos::NODE);
        vproj_r(m, d, r, l, f)? == 0
    };
    if refused {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `proj_l`.
pub fn proj_l(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let refused = vsync_tv(m, d, d + state::RPTA)? == 0 || {
        let r = m.mem.i32(d + state::RPTA + tpos::NODE);
        let l = m.mem.i32(d + state::LPTA + tpos::NODE);
        vproj_l(m, d, r, l, f)? == 0
    };
    if refused {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `scan_back`.
pub fn scan_back(m: &mut Machine, d: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let sp = m.mem.i32(v + vars::SCAN_PTR);
    let sf = m.mem.u8(v + vars::SCAN_FIELD) as i32;
    Ok(m.mem.i32(sp.wrapping_add((3 + sf) * 4)) & !3)
}

fn for_adv_finish(m: &mut Machine, d: Ref, bound: i16, tok: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    clearDeltaStackBack(m, d)?;
    let s = m.mem.i32(d + state::STACK);
    m.mem.set_i32(s + stack::UNKNOWN_9C, 0);
    m.mem.set_i8(v + vars::TESTING, 1);
    m.mem.set_i32(d + state::UNKNOWN_3C, bound as i32);
    let sp = m.mem.i32(v + vars::SCAN_PTR);
    m.mem.set_i32(tok + token::VALUE, sp);
    Ok(2)
}

/// `nx == 0 || (*nx & 2) != 0`
fn ends_here(m: &Machine, nx: i32) -> bool {
    nx == 0 || (m.mem.i32(nx) & 2) != 0
}

/// C: `src/delta/delta.c`, `forto_adv_upto_l`.
pub fn forto_adv_upto_l(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 0);

    let ev = m.mem.i32(end + token::VALUE);
    vscanadvUptoTokenOrMarker(m, d, ev, 0)?;
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    let nx = scan_back(m, d)?;
    if ends_here(m, nx) {
        return Ok(0);
    }

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    let ev = m.mem.i32(end + token::VALUE);
    vscanadvUptoTokenOrMarker(m, d, ev, 0)?;
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    let nx = scan_back(m, d)?;
    if ends_here(m, nx) {
        return Ok(0);
    }

    for_adv_finish(m, d, bound, tok)
}

/// C: `src/delta/delta.c`, `calcHZ2ETI`.
pub fn calcHZ2ETI(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let tab = &delta_MidlineVals;
    let mut hi: i16 = 0x65;
    let mut lo: i16 = 0;
    let v = m.mem.i16(in_ + loc::FIELD).clamp(0x190, 0x107d);

    if v < tab[0] {
        m.mem.set_i16(out + loc::FIELD, tab[0]);
        return Ok(0);
    }
    if v >= tab[100] {
        m.mem.set_i16(out + loc::FIELD, tab[100]);
        return Ok(0);
    }

    while hi > lo {
        let mid = (lo as i32 + (hi as i32 - lo as i32) / 2) as i16;

        if v != tab[mid as usize] && (hi as i32 - lo as i32) >= 2 {
            if v < tab[mid as usize] {
                hi = mid;
            } else {
                lo = mid;
            }
            continue;
        }

        if v == tab[mid as usize] || hi == lo {
            m.mem.set_i16(out + loc::FIELD, mid);
            return Ok(0);
        }

        let mut a = v as i32 - tab[hi as usize] as i32;
        let mut b = v as i32 - tab[lo as usize] as i32;
        if a < 0 {
            a = -a;
        }
        if b < 0 {
            b = -b;
        }
        m.mem.set_i16(out + loc::FIELD, if a < b { hi } else { lo });
        return Ok(0);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `vscanadvUptoToken`.
pub fn vscanadvUptoToken(m: &mut Machine, d: Ref, usefence: i32) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let mut cur = m.mem.i32(v + vars::SCAN_PTR);
    let field = m.mem.u8(v + vars::SCAN_FIELD) as i32;
    let mut w = EVV_WALK_MAX;

    let mark = m.mem.stack_mark();
    let i_at = m.mem.stack_alloc(4);

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if cur == 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        if scan_fenced(m, d, cur, field, usefence, i_at)? != 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        let next = scan_step(m, d, cur, field)?;
        if next == 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }
        if (m.mem.i32(next) & 2) == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }

        cur = next;
        m.mem.set_i32(v + vars::SCAN_PTR, next);
        m.mem.set_u8(v + vars::SCAN_HELD, 0);
        let mut i = m.mem.i32(i_at);
        while i < m.mem.i8(v + vars::FENCE_COUNT) as i32 {
            let fm = m.mem.i32(d + state::FENCE_MARKS);
            m.mem.set_u8(fm + i, 0);
            i += 1;
        }
        m.mem.set_i32(i_at, i);
    }
}

/// C: `src/delta/delta.c`, `forall_adv_over_r`.
pub fn forall_adv_over_r(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 1);

    vscanadvUptoToken(m, d, 0)?;

    let nx = scan_here(m, d)?;
    if ends_here(m, nx) {
        return Ok(0);
    }

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }

    for_adv_finish(m, d, bound, tok)
}

/// C: `src/delta/delta.c`, `forall_adv_upto_r`.
pub fn forall_adv_upto_r(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 1);

    vscanadvUptoToken(m, d, 0)?;

    let nx = scan_here(m, d)?;
    if ends_here(m, nx) {
        return Ok(0);
    }

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }

    vscanadvUptoToken(m, d, 0)?;

    let nx = scan_here(m, d)?;
    if ends_here(m, nx) {
        return Ok(0);
    }

    for_adv_finish(m, d, bound, tok)
}

/// C: `src/delta/delta.c`, `forall_adv_leftwards`.
pub fn forall_adv_leftwards(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, twice: i32) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 0);

    vscanadvUptoToken(m, d, 0)?;

    let nx = scan_back(m, d)?;
    if ends_here(m, nx) {
        return Ok(0);
    }

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }

    if twice != 0 {
        vscanadvUptoToken(m, d, 0)?;

        let nx = scan_back(m, d)?;
        if ends_here(m, nx) {
            return Ok(0);
        }
    }

    for_adv_finish(m, d, bound, tok)
}

/// C: `src/delta/delta.c`, `forall_adv_over_l`.
pub fn forall_adv_over_l(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref) -> R<i32> {
    forall_adv_leftwards(m, d, tag, loop_, bound, f, tok, 0)
}

/// C: `src/delta/delta.c`, `forall_adv_upto_l`.
pub fn forall_adv_upto_l(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref) -> R<i32> {
    forall_adv_leftwards(m, d, tag, loop_, bound, f, tok, 1)
}

/// C: `src/delta/delta.c`, `forto_adv_over`.
pub fn forto_adv_over(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref, rev: i32) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, rev as u8);

    let ev = m.mem.i32(end + token::VALUE);
    vscanadvUptoTokenOrMarker(m, d, ev, 0)?;
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    let nx = if rev != 0 { scan_here(m, d)? } else { scan_back(m, d)? };
    if ends_here(m, nx) {
        return Ok(0);
    }

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    for_adv_finish(m, d, bound, tok)
}

/// C: `src/delta/delta.c`, `forto_adv_over_l`.
pub fn forto_adv_over_l(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref) -> R<i32> {
    forto_adv_over(m, d, tag, loop_, bound, f, tok, end, 0)
}

/// C: `src/delta/delta.c`, `forto_adv_over_r`.
pub fn forto_adv_over_r(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref) -> R<i32> {
    forto_adv_over(m, d, tag, loop_, bound, f, tok, end, 1)
}

/// C: `src/delta/delta.c`, `insert_lv`.
pub fn insert_lv(m: &mut Machine, d: Ref, st: u8, loc: Ref, mode: u8) -> R<()> {
    let v = m.mem.i32(d + state::VARS);
    let mark = m.mem.stack_mark();
    let src = m.mem.stack_alloc(operand::SIZE as usize);
    let var = m.mem.stack_alloc(operand::SIZE as usize);

    if vrange_l(m, d, d + state::RPTA, d + state::LPTA, st as i8, mode)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let kind = m.mem.i16(loc + loc::KIND);
    if kind >= 0 || kind == STMTYP(m, st as i8)? {
        vinitloc_new(m, d, var, loc)?;
        let l = m.mem.i32(d + state::LPTA + tpos::NODE);
        let r = m.mem.i32(d + state::RPTA + tpos::NODE);
        if vins_tok(m, d, st, l, r, var)? == 0 {
            forceErrorBacktrack(m, d)?;
        }
        reset_field(m, loc)?;
        m.mem.stack_release(mark);
        return Ok(());
    }

    let sk = STMTYP(m, st as i8)?;
    m.mem.set_i16(src + operand::KIND, sk);

    match sk {
        DK_UBYTE => m.mem.set_i32(src + operand::PTR, v + vars::SCRATCH_B),
        DK_LONG => m.mem.set_i32(src + operand::PTR, v + vars::SCRATCH_L),
        DK_SHORT | DK_SHORT2 => m.mem.set_i32(src + operand::PTR, v + vars::SCRATCH_S),
        _ => {}
    }

    let e = stmt_entry(m, st as i32)?;
    let flag = field0_flag(m, e);
    m.mem.set_i8(src + operand::FLAG, flag);

    vinitloc_new(m, d, var, loc)?;
    vassign(m, d, src, var)?;

    let l = m.mem.i32(d + state::LPTA + tpos::NODE);
    let r = m.mem.i32(d + state::RPTA + tpos::NODE);
    if vins_tok(m, d, st, l, r, src)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

fn first_value(m: &mut Machine, field: i32, node: i32) -> R<i32> {
    let e = stmt_entry(m, field)?;
    let mut val = 0;
    let kind = field0_kind(m, e);
    if kind == DK_LONG {
        let flds = TFLDS(m, node)?;
        let at = stmt_get(m, e, 0, flds)?;
        val = m.mem.i32(at);
    } else if kind == DK_SHORT2 {
        let flds = TFLDS(m, node)?;
        let at = stmt_get(m, e, 0, flds)?;
        val = m.mem.i16(at) as i32;
        if val == -0x7fff {
            val = NO_ANSWER;
        }
    }
    Ok(val)
}

/// C: `src/delta/delta.c`, `vtstctx_tv`.
pub fn vtstctx_tv(m: &mut Machine, d: Ref, p: Ref, back: i32) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(0);
    }

    match vnormalize(m, d, p)? {
        3 | 4 => {
            m.mem.set_u8(p + tpos::FLAGS, 1);
            return Ok(0);
        }
        2 => {}
        _ => return Ok(1),
    }

    if m.mem.i32(p + tpos::OFFSET) > 0 && back == 1 {
        stmt_entry(m, m.mem.i8(p + tpos::FIELD) as i32)?;

        let va = m.mem.i32(d + state::VARS);
        let fb = m.mem.i32(va + vars::FENCE_BASE);
        let field = m.mem.i8(p + tpos::FIELD) as i32;
        let node = m.mem.i32(p + tpos::NODE);
        let node = word(m, node, fb + field) & -4;
        m.mem.set_i32(p + tpos::NODE, node);

        let field = m.mem.i8(p + tpos::FIELD) as i32;
        let val = first_value(m, field, node)?;

        if val != NO_ANSWER {
            let off = m.mem.i32(p + tpos::OFFSET).wrapping_sub(val);
            m.mem.set_i32(p + tpos::OFFSET, off);
        }

        let node = m.mem.i32(p + tpos::NODE);
        let node = word(m, node, 1) & -4;
        m.mem.set_i32(p + tpos::NODE, node);
        return Ok(0);
    }

    if m.mem.i32(p + tpos::OFFSET) < 0 && back == 0 {
        stmt_entry(m, m.mem.i8(p + tpos::FIELD) as i32)?;

        let field = m.mem.i8(p + tpos::FIELD) as i32;
        let node = m.mem.i32(p + tpos::NODE);
        let node = word(m, node, 3 + field) & -4;
        m.mem.set_i32(p + tpos::NODE, node);

        let field = m.mem.i8(p + tpos::FIELD) as i32;
        let val = first_value(m, field, node)?;

        if val != NO_ANSWER {
            let off = m.mem.i32(p + tpos::OFFSET).wrapping_add(val);
            m.mem.set_i32(p + tpos::OFFSET, off);
        }

        let node = m.mem.i32(p + tpos::NODE);
        let node = m.mem.i32(node) & -4;
        m.mem.set_i32(p + tpos::NODE, node);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `pta_tstctxt`.
pub fn pta_tstctxt(m: &mut Machine, d: Ref, p: Ref, f: u8, back: i32) -> R<i32> {
    if vtstctx_tv(m, d, p, back)? != 0 || m.mem.i32(p + tpos::NODE) == 0 {
        return Ok(1);
    }

    let node = m.mem.i32(p + tpos::NODE);
    let va = m.mem.i32(d + state::VARS);
    let fb = m.mem.i32(va + vars::FENCE_BASE);
    if (word(m, node, fb + f as i32) & 1) != 0 {
        return Ok(0);
    }

    let pn = m.mem.i32(p + tpos::NODE);
    let at = vgetsc(m, d, if back != 0 { 0 } else { 1 }, 1, pn, f)?;
    m.mem.set_i32(p + tpos::NODE, at);
    Ok(0)
}

/// C: `src/delta/delta.c`, `lpta_tstctxtl`.
pub fn lpta_tstctxtl(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    pta_tstctxt(m, d, d + state::LPTA, f, 0)
}

/// C: `src/delta/delta.c`, `lpta_tstctxtr`.
pub fn lpta_tstctxtr(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    pta_tstctxt(m, d, d + state::LPTA, f, 1)
}

/// C: `src/delta/delta.c`, `rpta_tstctxtl`.
pub fn rpta_tstctxtl(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    pta_tstctxt(m, d, d + state::RPTA, f, 0)
}

/// C: `src/delta/delta.c`, `rpta_tstctxtr`.
pub fn rpta_tstctxtr(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    pta_tstctxt(m, d, d + state::RPTA, f, 1)
}

/// C: `src/delta/delta.c`, `ln_at`.
pub fn ln_at(m: &mut Machine, v: i16) -> R<i16> {
    let _ = m;
    let idx = (v >> 4) as i32;
    let frac = v as i32 % 16;

    if frac == 0 {
        return Ok(delta_LnTable[idx as usize]);
    }

    let lo = delta_LnTable[idx as usize] as i32;
    let hi = delta_LnTable[(idx + 1) as usize] as i32;
    Ok((lo + ((((hi - lo) * frac) >> 4) as i16) as i32) as i16)
}

/// C: `src/delta/delta.c`, `f0_stepi`.
pub fn f0_stepi(m: &mut Machine, d: Ref, n: Ref, f0: Ref, step: Ref, count: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let div = m.mem.i16(n + loc::FIELD) as i32;
    let base = m.mem.i16(f0 + loc::FIELD) as i32;
    let st = m.mem.i16(step + loc::FIELD) as i32;
    let cnt = m.mem.i16(count + loc::FIELD) as i32;

    let delta: i16 = if base + st * cnt > 0 { (st * cnt) as i16 } else { (0x14 - base) as i16 };

    if delta == 0 {
        m.mem.set_i16(out + loc::FIELD, 0);
        return Ok(0);
    }

    let mut v = if base >= 0x1070 { 0x1070 } else { base };
    if v < 0 {
        v = 0;
    }
    let a = ln_at(m, v as i16)? as i32;

    let bd = base + delta as i32;
    let mut v = if bd >= 0x1070 { 0x1070 } else { bd };
    if v < 0 {
        v = 0;
    }
    let b = ln_at(m, v as i16)? as i32;

    let Some(q) = (a - b).checked_div(div) else {
        return Err(m.fault("f0_stepi: division by nought"));
    };
    m.mem.set_i16(out + loc::FIELD, q as i16);
    Ok(0)
}

/// C: `src/delta/delta.c`, `dur2`.
pub fn dur2(m: &mut Machine, d: Ref, a: Ref, b: Ref, f: i8, back: i32) -> R<i32> {
    let va = m.mem.i32(d + state::VARS);
    let fb = m.mem.i32(va + vars::FENCE_BASE) + f as i32;
    let mut from;
    let to;
    let mut total: i32 = 0;
    let mut counted = false;

    let an = m.mem.i32(a + tpos::NODE);
    let bn = m.mem.i32(b + tpos::NODE);
    if an == bn {
        return Ok(m.mem.i32(b + tpos::OFFSET).wrapping_sub(m.mem.i32(a + tpos::OFFSET)));
    }

    if back != 0 || visleft(m, d, an, bn)? != 0 {
        from = m.mem.i32(a + tpos::NODE);
        to = m.mem.i32(b + tpos::NODE);
    } else {
        from = m.mem.i32(b + tpos::NODE);
        to = m.mem.i32(a + tpos::NODE);
    }

    let an = m.mem.i32(a + tpos::NODE);
    if (word(m, an, fb) & 1) == 0 && ctxt_clstr(m, d, an, f)? == 0 {
        return Ok(NO_ANSWER);
    }

    let bn = m.mem.i32(b + tpos::NODE);
    if (word(m, bn, fb) & 1) == 0 && ctxt_clstr(m, d, bn, f)? == 0 {
        return Ok(NO_ANSWER);
    }

    let mut w = EVV_WALK_MAX;

    while from != to && from != 0 {
        EVV_WALKED(m, d, &mut w)?;

        if (m.mem.i32(from) & 2) != 0 {
            from = word(m, from, fb) & -4;
            continue;
        }

        counted = true;

        let e = stmt_entry(m, f as i32)?;
        let kind = field0_kind(m, e);
        if kind == DK_LONG {
            let flds = TFLDS(m, from)?;
            let at = stmt_get(m, e, 0, flds)?;
            total = total.wrapping_add(m.mem.i32(at));
        } else if kind == DK_SHORT2 {
            let flds = TFLDS(m, from)?;
            let at = stmt_get(m, e, 0, flds)?;
            total = total.wrapping_add(m.mem.i16(at) as i32);
        }

        from = word(m, from, 1) & -4;
    }

    let a_off = m.mem.i32(a + tpos::OFFSET);
    let b_off = m.mem.i32(b + tpos::OFFSET);
    let a_fl = m.mem.u8(a + tpos::FLAGS);
    let b_fl = m.mem.u8(b + tpos::FLAGS);
    if to == m.mem.i32(a + tpos::NODE) {
        if (a_fl & 2) != 0 {
            total = total.wrapping_add(a_off);
        }
        if (b_fl & 2) != 0 {
            total = total.wrapping_sub(b_off);
        }
        total = total.wrapping_neg();
    } else {
        if (a_fl & 2) != 0 {
            total = total.wrapping_sub(a_off);
        }
        if (b_fl & 2) != 0 {
            total = total.wrapping_add(b_off);
        }
    }

    if !counted && total == 0 {
        return Ok(NO_ANSWER);
    }

    Ok(total)
}

/// C: `src/delta/delta.c`, `vdur`.
pub fn vdur(m: &mut Machine, d: Ref, a: Ref, b: Ref, f: i8) -> R<i32> {
    dur2(m, d, a, b, f, 0)
}

/// C: `src/delta/delta.c`, `vdur_ass`.
pub fn vdur_ass(m: &mut Machine, d: Ref, a: Ref, b: Ref, f: i8, total: i32) -> R<i32> {
    let e = stmt_entry(m, f as i32)?;

    if vrange_2pt(m, d, a, b, f, 0)? != 0 {
        return Ok(1);
    }

    let span = vdur(m, d, a, b, f)?;
    let factor = if span != 0 {
        let Some(q) = ((total as u32).wrapping_mul(1000) as i32).checked_div(span) else {
            return Err(m.fault("vdur_ass: the division overflowed"));
        };
        q
    } else {
        0
    };

    let kind = field0_kind(m, e);
    let bias: i32 = if kind == DK_SHORT2 || kind == DK_LONG {
        if factor < 0 {
            -500
        } else {
            500
        }
    } else {
        0
    };

    let mark = m.mem.stack_mark();
    let total_at = m.mem.stack_alloc(4);
    m.mem.set_i32(total_at, total);
    let share_at = m.mem.stack_alloc(4);

    let mut p = m.mem.i32(a + tpos::NODE);
    let mut w = EVV_WALK_MAX;

    while p != m.mem.i32(b + tpos::NODE) {
        EVV_WALKED(m, d, &mut w)?;

        if p != 0 && (m.mem.i32(p) & 2) != 0 {
            let va = m.mem.i32(d + state::VARS);
            let fb = m.mem.i32(va + vars::FENCE_BASE);
            p = word(m, p, fb + f as i32) & -4;
            continue;
        }

        if field0_kind(m, e) == DK_LONG {
            let flds = TFLDS(m, p)?;
            let at = stmt_get(m, e, 0, flds)?;
            let was = m.mem.i32(at);

            let t = ((was as u32).wrapping_mul(factor as u32).wrapping_add(bias as u32) as i32) / 1000;
            m.mem.set_i32(total_at, t);
            let flds = TFLDS(m, p)?;
            vinitflds(m, d, f as u8, flds, total_at)?;
        } else {
            let flds = TFLDS(m, p)?;
            let at = stmt_get(m, e, 0, flds)?;
            let was = m.mem.i16(at) as i32;

            let t = ((was as u32).wrapping_mul(factor as u32).wrapping_add(bias as u32) as i32) / 1000;
            m.mem.set_i32(total_at, t);
            m.mem.set_i16(share_at, t as i16);
            let flds = TFLDS(m, p)?;
            vinitflds(m, d, f as u8, flds, share_at)?;
        }

        p = word(m, p, 1) & -4;
    }

    m.mem.stack_release(mark);
    Ok(0)
}

fn dur_ass_with(m: &mut Machine, d: Ref, f: i8, field: Ref, mode: u8, spread: fn(&mut Machine, Ref, Ref, Ref, i8, i32) -> R<i32>) -> R<i32> {
    let mark = m.mem.stack_mark();
    let want = m.mem.stack_alloc(operand::SIZE as usize);
    let loc_op = m.mem.stack_alloc(operand::SIZE as usize);
    let total_at = m.mem.stack_alloc(4);

    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f, mode)? != 0 {
        reset_field(m, field)?;
        m.mem.stack_release(mark);
        return Ok(1);
    }

    m.mem.set_i16(want + operand::KIND, DK_LONG);
    m.mem.set_i32(want + operand::PTR, total_at);
    m.mem.set_i8(want + operand::FLAG, 0);

    vinitloc_new(m, d, loc_op, field)?;
    vassign(m, d, want, loc_op)?;

    let total = m.mem.i32(total_at);
    if spread(m, d, d + state::LPTA, d + state::RPTA, f, total)? != 0 {
        reset_field(m, field)?;
        m.mem.stack_release(mark);
        return Ok(1);
    }

    reset_field(m, field)?;
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `dur_ass`.
pub fn dur_ass(m: &mut Machine, d: Ref, f: i8, field: Ref, mode: u8) -> R<i32> {
    dur_ass_with(m, d, f, field, mode, vdur_ass)
}

/// C: `src/delta/delta.c`, `bit_length`.
pub fn bit_length(m: &mut Machine, v: u64) -> R<i32> {
    let _ = m;
    Ok(bit_length_of(v))
}

fn bit_length_of(mut v: u64) -> i32 {
    let mut n = 0;
    while v != 0 {
        n += 1;
        v >>= 1;
    }
    n
}

/// C: `src/delta/delta.c`, `half_rounds_down`.
pub fn half_rounds_down(m: &mut Machine, was: i64, total: i64, span: i64) -> R<i32> {
    let _ = m;
    Ok(half_rounds_down_of(was, total, span))
}

fn half_rounds_down_of(was: i64, total: i64, span: i64) -> i32 {
    let utotal = total as u64;
    let uspan = span as u64;

    let mut log2r = bit_length_of(utotal) - bit_length_of(uspan);
    let below = if log2r >= 0 { utotal < uspan.wrapping_shl(log2r as u32) } else { utotal.wrapping_shl((-log2r) as u32) < uspan };
    if below {
        log2r -= 1;
    }
    let digits = 52 - log2r;
    let mut rem = (total % span) as u64;
    let mut last = ((total / span) & 1) != 0;
    for _ in 0..digits {
        rem = rem.wrapping_shl(1);
        last = rem >= uspan;
        if last {
            rem = rem.wrapping_sub(uspan);
        }
    }
    if rem == 0 || rem.wrapping_mul(2) > uspan || (rem.wrapping_mul(2) == uspan && last) {
        return 0;
    }

    let k = (2i64.wrapping_mul(was).wrapping_mul(total).wrapping_sub(span) / 2i64.wrapping_mul(span)) as u64;
    let ex = bit_length_of(k.wrapping_mul(2).wrapping_add(1)) - 2;
    let mut e2 = ex - log2r - 1;
    let mut lhs = (was as u64).wrapping_mul(rem);
    let mut rhs = uspan;
    if k == 0 {
        rhs = rhs.wrapping_mul(3);
        e2 -= 1;
    }
    if e2 >= 0 {
        if e2 > 30 {
            return 0;
        }
        rhs = rhs.wrapping_shl(e2 as u32);
    } else {
        if -e2 > 30 {
            return 1;
        }
        lhs = lhs.wrapping_shl((-e2) as u32);
    }
    if lhs != rhs {
        return (lhs > rhs) as i32;
    }
    (k == 0 || ex == 51) as i32
}

/// C: `src/delta/delta.c`, `vdur_ass61`.
pub fn vdur_ass61(m: &mut Machine, d: Ref, a: Ref, b: Ref, f: i8, total: i32) -> R<i32> {
    let e = stmt_entry(m, f as i32)?;

    if vrange_2pt(m, d, a, b, f, 0)? != 0 {
        return Ok(1);
    }

    let span = vdur(m, d, a, b, f)? as i64;
    let kind = field0_kind(m, e);
    let half: i64 = if kind == DK_SHORT2 || kind == DK_LONG {
        if (total as i64).wrapping_mul(span) >= 0 {
            span
        } else {
            span.wrapping_neg()
        }
    } else {
        0
    };

    let mark = m.mem.stack_mark();
    let share_at = m.mem.stack_alloc(4);
    let s16_at = m.mem.stack_alloc(4);

    let mut p = m.mem.i32(a + tpos::NODE);
    let mut w = EVV_WALK_MAX;

    while p != m.mem.i32(b + tpos::NODE) {
        EVV_WALKED(m, d, &mut w)?;

        if p != 0 && (m.mem.i32(p) & 2) != 0 {
            let va = m.mem.i32(d + state::VARS);
            let fb = m.mem.i32(va + vars::FENCE_BASE);
            p = word(m, p, fb + f as i32) & -4;
            continue;
        }

        let flds = TFLDS(m, p)?;
        let at = stmt_get(m, e, 0, flds)?;
        let was: i64 = if field0_kind(m, e) == DK_LONG { m.mem.i32(at) as i64 } else { m.mem.i16(at) as i64 };

        let total64 = total as i64;
        let twice = 2i64.wrapping_mul(was).wrapping_mul(total64);
        let mut share: i32 = if span == 0 { 0 } else { (twice.wrapping_add(half) / 2i64.wrapping_mul(span)) as i32 };
        if half > 0 && was > 0 && total > 0 && twice % 2i64.wrapping_mul(span) == span && half_rounds_down(m, was, total64, span)? != 0 {
            share = share.wrapping_sub(1);
        }

        if field0_kind(m, e) == DK_LONG {
            m.mem.set_i32(share_at, share);
            let flds = TFLDS(m, p)?;
            vinitflds(m, d, f as u8, flds, share_at)?;
        } else {
            m.mem.set_i16(s16_at, share as i16);
            let flds = TFLDS(m, p)?;
            vinitflds(m, d, f as u8, flds, s16_at)?;
        }

        p = word(m, p, 1) & -4;
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `dur_ass61`.
pub fn dur_ass61(m: &mut Machine, d: Ref, f: i8, field: Ref, mode: u8) -> R<i32> {
    dur_ass_with(m, d, f, field, mode, vdur_ass61)
}

/// C: `src/delta/delta.c`, `dur_expr`.
pub fn dur_expr(m: &mut Machine, d: Ref, f: u8, field: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let dst = m.mem.stack_alloc(operand::SIZE as usize);
    let src = m.mem.stack_alloc(operand::SIZE as usize);
    let total_at = m.mem.stack_alloc(4);

    if vtimept_tv(m, d, d + state::LPTA, 0)? == 0 || vtimept_tv(m, d, d + state::RPTA, 1)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    vinitloc_new(m, d, dst, field)?;

    let mut total = vdur(m, d, d + state::LPTA, d + state::RPTA, f as i8)?;
    if total == NO_ANSWER {
        total = 0;
    }
    m.mem.set_i32(total_at, total);

    let e = stmt_entry(m, f as i32)?;
    let flag = field0_flag(m, e);
    m.mem.set_i8(src + operand::FLAG, flag);
    m.mem.set_i16(src + operand::KIND, DK_LONG);
    m.mem.set_i32(src + operand::PTR, total_at);
    vassign(m, d, dst, src)?;

    reset_field(m, field)?;
    m.mem.stack_release(mark);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loc_with(m: &mut Machine, field: i16, value: i32) -> Ref {
        let at = m.mem.alloc(loc::SIZE as usize);
        m.mem.set_i16(at + loc::KIND, 0);
        m.mem.set_i16(at + loc::FIELD, field);
        m.mem.set_i32(at + loc::VALUE, value);
        at
    }

    fn fnv(h: u32, v: u16) -> u32 {
        let mut h = h;
        for b in v.to_le_bytes() {
            h ^= b as u32;
            h = h.wrapping_mul(16_777_619);
        }
        h
    }

    type Calc = fn(&mut Machine, Ref, Ref, Ref) -> R<i32>;

    fn sweep(calc: Calc, use_value: bool, skip_nonpositive_x100: bool) -> u32 {
        let mut m = Machine::new();
        let inp = loc_with(&mut m, 0, 0);
        let out = loc_with(&mut m, 0, 0);
        let mut h: u32 = 2_166_136_261;
        for x in i16::MIN..=i16::MAX {
            if skip_nonpositive_x100 && ((x as i32).wrapping_mul(100) as i16) <= 0 {
                continue;
            }
            m.mem.set_i16(inp + loc::FIELD, x);
            m.mem.set_i32(inp + loc::VALUE, if use_value { x as i32 } else { 0 });
            m.mem.set_i16(out + loc::FIELD, 0);
            calc(&mut m, 0, inp, out).unwrap();
            h = fnv(h, m.mem.u16(out + loc::FIELD));
        }
        h
    }

    #[test]
    fn calc_wpm2eti_matches_c_over_all_inputs() {
        assert_eq!(sweep(calcWPM2ETI, false, false), 0x62d3_3f24);
    }

    #[test]
    fn calc_st2hz_matches_c_over_all_inputs() {
        assert_eq!(sweep(calcST2HZ, true, false), 0xfb72_8d05);
    }

    #[test]
    fn calc_hz2st_matches_c_over_all_inputs() {
        assert_eq!(sweep(calcHZ2ST, false, true), 0x9694_3855);
    }

    #[test]
    fn calc_hz2eti_matches_c_over_all_inputs() {
        assert_eq!(sweep(calcHZ2ETI, false, false), 0x030f_4a48);
    }

    #[test]
    fn f0_stepi_matches_c_over_a_grid() {
        let mut m = Machine::new();
        let n = loc_with(&mut m, 0, 0);
        let f0 = loc_with(&mut m, 0, 0);
        let step = loc_with(&mut m, 0, 0);
        let count = loc_with(&mut m, 0, 0);
        let out = loc_with(&mut m, 0, 0);
        let mut h: u32 = 2_166_136_261;
        let mut seed: u32 = 12_345;
        let mut next = || {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            (seed >> 16) as i16
        };
        for _ in 0..200_000 {
            let dv = next() % 64;
            let bv = next() % 6000;
            let sv = next() % 400;
            let cv = next() % 40;
            if dv == 0 {
                continue;
            }
            m.mem.set_i16(n + loc::FIELD, dv);
            m.mem.set_i16(f0 + loc::FIELD, bv);
            m.mem.set_i16(step + loc::FIELD, sv);
            m.mem.set_i16(count + loc::FIELD, cv);
            f0_stepi(&mut m, 0, n, f0, step, count, out).unwrap();
            h = fnv(h, m.mem.u16(out + loc::FIELD));
        }
        assert_eq!(h, 0x1056_ab63);
    }

    #[test]
    fn half_rounds_down_matches_c_over_a_grid() {
        let mut h: u32 = 2_166_136_261;
        for span in 1..=120i64 {
            for total in 1..=120i64 {
                for was in 1..=60i64 {
                    if (2 * was * total) % (2 * span) == span {
                        h = fnv(h, half_rounds_down_of(was, total, span) as u16);
                    }
                }
            }
        }
        assert_eq!(h, 0xb342_7c85);
    }

    #[test]
    fn bit_length_counts_bits() {
        assert_eq!(bit_length_of(0), 0);
        assert_eq!(bit_length_of(1), 1);
        assert_eq!(bit_length_of(255), 8);
        assert_eq!(bit_length_of(u64::MAX), 64);
    }
}
