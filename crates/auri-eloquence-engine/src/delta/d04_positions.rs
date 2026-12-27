//! Translated from `src/delta/delta.c`.

use crate::bridge::setdlookup;
use crate::delta::layout::{fielddesc, node, owner, stack, state, stmt, token, tpos, vars, DK_LONG, DK_SHORT2, EVV_WALK_MAX};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `int32_t 0x80000001`
const NO_VALUE: i32 = 0x8000_0001_u32 as i32;

/// `d->vars`
fn dvars(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::VARS)
}

/// `d->stack`
fn dstack(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `*at = (*at & 3) | to;`
fn relink_keep(m: &mut Machine, at: Ref, to: i32) {
    let old = m.mem.i32(at);
    m.mem.set_i32(at, (old & 3) | to);
}

/// C: `src/delta/delta.c`, `tfield`.
pub fn tfield(m: &mut Machine, e: Ref, get: Ref, node: i32, previous: i32) -> R<i32> {
    let _ = get;
    let fields = m.mem.i32(e + stmt::FIELDS);
    let kind = m.mem.i16(fields + fielddesc::KIND);
    let mut value = previous;

    if kind == DK_LONG {
        let rec = TFLDS(m, node)?;
        let at = stmt_get(m, e, 0, rec)?;
        value = m.mem.i32(at);
    } else if kind == DK_SHORT2 {
        let rec = TFLDS(m, node)?;
        let at = stmt_get(m, e, 0, rec)?;
        value = m.mem.i16(at) as i32;
        if value == 0xffff_8001_u32 as i32 {
            value = NO_VALUE;
        }
    }

    Ok(value)
}

/// C: `src/delta/delta.c`, `vnormalize`.
pub fn vnormalize(m: &mut Machine, d: Ref, p: Ref) -> R<i32> {
    let mut node = m.mem.i32(p + tpos::NODE);
    let f = m.mem.i8(p + tpos::FIELD) as i32;
    let mut off = m.mem.i32(p + tpos::OFFSET);
    let base = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    let mut next: i32;
    let mut value: i32 = 0;
    let mut went_right: u8;
    #[allow(clippy::needless_late_init)]
    let adjusted: u8;
    let mut w = EVV_WALK_MAX;

    let e = vstmtbl(m)?.wrapping_add(f.wrapping_mul(stmt::SIZE));
    let get: Ref = 0;

    if off < 0 {
        went_right = 0;
        next = m.mem.i32(node.wrapping_add(0xc).wrapping_add(f.wrapping_mul(4))) & !3;

        while node != m.mem.i32(dstack(m, d) + stack::SPINE_L) {
            EVV_WALKED(m, d, &mut w)?;

            if next != 0 && (m.mem.i32(next) & 2) != 0 {
                node = next;
                next = m.mem.i32(node.wrapping_add(0xc).wrapping_add(f.wrapping_mul(4))) & !3;
                continue;
            }

            value = tfield(m, e, get, next, value)?;
            if value == NO_VALUE {
                break;
            }
            if off.wrapping_add(value) > 0 {
                break;
            }

            off = off.wrapping_add(value);
            next = m.mem.i32(next) & !3;
        }
    } else {
        went_right = 1;
        next = m.mem.i32(node.wrapping_add(base.wrapping_add(f).wrapping_mul(4))) & !3;

        while node != m.mem.i32(dstack(m, d) + stack::SPINE_R) {
            EVV_WALKED(m, d, &mut w)?;

            if next != 0 && (m.mem.i32(next) & 2) != 0 {
                node = next;
                next = m.mem.i32(node.wrapping_add(base.wrapping_add(f).wrapping_mul(4))) & !3;
                continue;
            }

            value = tfield(m, e, get, next, value)?;
            if value == NO_VALUE {
                break;
            }
            if off.wrapping_sub(value) < 0 {
                break;
            }

            off = off.wrapping_sub(value);
            next = m.mem.i32(next.wrapping_add(4)) & !3;
        }
    }

    let flags = m.mem.u8(p + tpos::FLAGS);
    if (flags & 4) != 0 {
        if off < 0 {
            next = m.mem.i32(node.wrapping_add(0xc).wrapping_add(f.wrapping_mul(4))) & !3;
            if next == 0 || (m.mem.i32(next) & 2) == 0 {
                node = m.mem.i32(next) & !3;
            }
        } else if off == 0 {
            node = lmost(m, d, f as i8, node)?;
        }
        off = 0;
        went_right = 0;
        let flags = m.mem.u8(p + tpos::FLAGS);
        m.mem.set_u8(p + tpos::FLAGS, flags ^ 4);
        adjusted = 1;
    } else if (flags & 8) != 0 {
        if off > 0 {
            next = m.mem.i32(node.wrapping_add(base.wrapping_add(f).wrapping_mul(4))) & !3;
            if next == 0 || (m.mem.i32(next) & 2) == 0 {
                node = m.mem.i32(next.wrapping_add(4)) & !3;
            }
        } else if off == 0 {
            node = rmost(m, d, f as i8, node)?;
        }
        off = 0;
        went_right = 1;
        let flags = m.mem.u8(p + tpos::FLAGS);
        m.mem.set_u8(p + tpos::FLAGS, flags ^ 8);
        adjusted = 1;
    } else {
        adjusted = 0;
    }

    m.mem.set_i32(p + tpos::NODE, node);
    m.mem.set_i32(p + tpos::OFFSET, off);

    let s = dstack(m, d);
    if (node == m.mem.i32(s + stack::SPINE_L) && off < 0) || (node == m.mem.i32(s + stack::SPINE_R) && off > 0) {
        return Ok(1);
    }
    if off != 0 {
        return Ok(2);
    }
    if adjusted != 0 {
        return Ok(4);
    }

    if went_right != 0 {
        next = m.mem.i32(node.wrapping_add(0xc).wrapping_add(f.wrapping_mul(4))) & !3;
    } else {
        next = m.mem.i32(node.wrapping_add(base.wrapping_add(f).wrapping_mul(4))) & !3;
    }

    let fields = m.mem.i32(e + stmt::FIELDS);
    let kind = m.mem.i16(fields + fielddesc::KIND);
    if kind == DK_LONG {
        if next != 0 && (m.mem.i32(next) & 2) != 0 {
            return Ok(3);
        }
        if next == 0 {
            return Ok(4);
        }
        let rec = TFLDS(m, next)?;
        let at = stmt_get(m, e, 0, rec)?;
        if m.mem.i32(at) == 0 {
            return Ok(3);
        }
    } else if kind == DK_SHORT2 {
        if next != 0 && (m.mem.i32(next) & 2) != 0 {
            return Ok(3);
        }
        if next == 0 {
            return Ok(4);
        }
        let rec = TFLDS(m, next)?;
        let at = stmt_get(m, e, 0, rec)?;
        if m.mem.i16(at) == 0 {
            return Ok(3);
        }
    }

    Ok(4)
}

fn vproject_claim(m: &mut Machine, d: Ref, t: i32, f: u8, base: i32) -> R<()> {
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);
    let at = t.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4));
    let old = m.mem.i32(at);
    m.mem.set_i32(at, old | 1);

    CLRONESTM(m, t)?;
    if ALLNSQ(m, t)? != 0 {
        let marks = m.mem.i32(dvars(m, d) + vars::NSQ_MARKS);
        if m.mem.i8(marks.wrapping_add(f as i32)) == 0 {
            CLRALLNSQ(m, t)?;
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vproject`.
pub fn vproject(m: &mut Machine, d: Ref, t: i32, left: i32, right: i32, f: u8) -> R<i32> {
    let base = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    let l = left;
    let r = right;
    let fi = f as i32;
    let fwd = |x: i32| x.wrapping_add(base.wrapping_add(fi).wrapping_mul(4));
    let bwd = |x: i32| x.wrapping_add(0xc).wrapping_add(fi.wrapping_mul(4));

    if (m.mem.i32(fwd(t)) & 1) != 0 {
        return Ok(1);
    }

    if left != 0 && (m.mem.i32(left) & 2) != 0 && right != 0 && (m.mem.i32(right) & 2) != 0 {
        vproject_claim(m, d, t, f, base)?;

        relink_keep(m, fwd(l), t);
        relink_keep(m, bwd(r), t);
        relink_keep(m, fwd(t), r);
        relink_keep(m, bwd(t), l);
    } else if right != 0 && (m.mem.i32(right) & 2) != 0 {
        vproject_claim(m, d, t, f, base)?;

        m.mem.set_i32(left + node::LINK, t);
        relink_keep(m, fwd(t), right);
        relink_keep(m, bwd(r), t);
        relink_keep(m, bwd(t), left);
    } else if left != 0 && (m.mem.i32(left) & 2) != 0 {
        vproject_claim(m, d, t, f, base)?;

        relink_keep(m, fwd(l), t);
        relink_keep(m, fwd(t), right);
        m.mem.set_i32(right, t);
        relink_keep(m, bwd(t), left);
    } else {
        return Ok(0);
    }

    if NONSEQ(m, t)? != 0 && m.mem.i32(dvars(m, d) + vars::RELINK) != 0 {
        DELSPINE(m, d, t)?;
        INSSPINEL(m, d, t, r)?;
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `vmove_tv`.
pub fn vmove_tv(m: &mut Machine, d: Ref, p: Ref) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(1);
    }

    vnormalize(m, d, p)?;
    m.mem.set_u8(p + tpos::FLAGS, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `vtstsnc_tv`.
pub fn vtstsnc_tv(m: &mut Machine, d: Ref, p: Ref) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(0);
    }

    let r = vnormalize(m, d, p)?;
    if r >= 0 && (r <= 1 || r == 2) {
        return Ok(1);
    }

    m.mem.set_u8(p + tpos::FLAGS, 1);
    Ok(0)
}

/// C: `src/delta/delta.c`, `vtsttmark_tv`.
pub fn vtsttmark_tv(m: &mut Machine, d: Ref, p: Ref, back: u8) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(0);
    }

    let r = vnormalize(m, d, p)?;

    if r >= 0 {
        if r <= 1 || r == 2 {
            return Ok(1);
        }
        if r == 3 {
            let field = m.mem.i8(p + tpos::FIELD);
            let at = m.mem.i32(p + tpos::NODE);
            let n = if back == 0 { rmost(m, d, field, at)? } else { lmost(m, d, field, at)? };
            m.mem.set_i32(p + tpos::NODE, n);
        }
    }

    m.mem.set_u8(p + tpos::FLAGS, 1);
    Ok(0)
}

/// C: `src/delta/delta.c`, `test_ptr`.
pub fn test_ptr(m: &mut Machine, d: Ref) -> R<i32> {
    let lpta = d + state::LPTA;
    if m.mem.i32(lpta + tpos::NODE) == 0 {
        return Ok(1);
    }

    if (m.mem.u8(lpta + tpos::FLAGS) & 2) != 0 {
        vnormalize(m, d, lpta)?;
    }

    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if m.mem.i32(dvars(m, d) + vars::SCAN_PTR) == m.mem.i32(lpta + tpos::NODE) {
            return Ok(0);
        }
        if vscanadv(m, d, 0, 1)? == 0 {
            return Ok(1);
        }
    }
}

/// C: `src/delta/delta.c`, `lpta_movel`.
pub fn lpta_movel(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let p = d + state::LPTA;
    if vmove_tv(m, d, p)? == 0 || m.mem.i32(p + tpos::NODE) == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let at = m.mem.i32(p + tpos::NODE);
    let n = vmovel(m, d, at, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_mover`.
pub fn lpta_mover(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let p = d + state::LPTA;
    if vmove_tv(m, d, p)? == 0 || m.mem.i32(p + tpos::NODE) == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let at = m.mem.i32(p + tpos::NODE);
    let n = vmover(m, d, at, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_mover`.
pub fn rpta_mover(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let p = d + state::RPTA;
    if vmove_tv(m, d, p)? == 0 || m.mem.i32(p + tpos::NODE) == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let at = m.mem.i32(p + tpos::NODE);
    let n = vmover(m, d, at, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_tstmover`.
pub fn lpta_tstmover(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    let p = d + state::LPTA;
    if vtsttmark_tv(m, d, p, 0)? != 0 || m.mem.i32(p + tpos::NODE) == 0 {
        return Ok(1);
    }

    let at = m.mem.i32(p + tpos::NODE);
    let n = vmover(m, d, at, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(0)
}

/// C: `src/delta/delta.c`, `rpta_tstmover`.
pub fn rpta_tstmover(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    let p = d + state::RPTA;
    if vtsttmark_tv(m, d, p, 1)? != 0 || m.mem.i32(p + tpos::NODE) == 0 {
        return Ok(1);
    }

    let at = m.mem.i32(p + tpos::NODE);
    let n = vmover(m, d, at, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(0)
}

/// C: `src/delta/delta.c`, `rpta_tstmovel`.
pub fn rpta_tstmovel(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    let p = d + state::RPTA;
    if vtsttmark_tv(m, d, p, 1)? != 0 || m.mem.i32(p + tpos::NODE) == 0 {
        return Ok(1);
    }

    let at = m.mem.i32(p + tpos::NODE);
    let n = vmovel(m, d, at, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(0)
}

/// C: `src/delta/delta.c`, `setscan`.
pub fn setscan(m: &mut Machine, d: Ref, f: u8, rev: u8, held: u8) -> R<i32> {
    let v = dvars(m, d);
    let lpta = d + state::LPTA;

    if vtstsnc_tv(m, d, lpta)? != 0 {
        return Ok(1);
    }

    let node = m.mem.i32(lpta + tpos::NODE);
    if node == 0 {
        return Ok(1);
    }
    let base = m.mem.i32(v + vars::FENCE_BASE);
    if (m.mem.i32(node.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4))) & 1) == 0 {
        return Ok(1);
    }

    m.mem.set_i32(v + vars::SCAN_PTR, m.mem.i32(lpta + tpos::NODE));
    m.mem.set_u8(v + vars::SCAN_FIELD, f);
    m.mem.set_u8(v + vars::SCAN_REV, rev);
    m.mem.set_u8(v + vars::SCAN_HELD, held);
    Ok(0)
}

/// C: `src/delta/delta.c`, `setscan_l`.
pub fn setscan_l(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    setscan(m, d, f, 0, 1)
}

/// C: `src/delta/delta.c`, `setscan_r`.
pub fn setscan_r(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    setscan(m, d, f, 1, 1)
}

/// C: `src/delta/delta.c`, `setscan_nof_l`.
pub fn setscan_nof_l(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    setscan(m, d, f, 0, 0)
}

/// C: `src/delta/delta.c`, `setscan_nof_r`.
pub fn setscan_nof_r(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    setscan(m, d, f, 1, 0)
}

/// C: `src/delta/delta.c`, `vgetsc`.
pub fn vgetsc(m: &mut Machine, d: Ref, back: i32, ctx: i32, t: i32, f: u8) -> R<i32> {
    if ctx != 0 {
        if m.mem.i32(dvars(m, d) + vars::RELINK) != 0 && NONSEQ(m, t)? == 0 {
            let marks = m.mem.i32(dvars(m, d) + vars::NSQ_MARKS);
            if m.mem.i8(marks.wrapping_add(f as i32)) == 0 {
                return ctxspine(m, d, t, f, back);
            }
        }

        return ctxlook(m, d, t, f, back);
    }

    if back != 0 {
        return Ok(m.mem.i32(t.wrapping_add(0xc).wrapping_add((f as i32).wrapping_mul(4))) & !3);
    }

    let base = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    Ok(m.mem.i32(t.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4))) & !3)
}

/// C: `src/delta/delta.c`, `vtimept_tv`.
pub fn vtimept_tv(m: &mut Machine, d: Ref, p: Ref, back: u8) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(1);
    }

    let r = vnormalize(m, d, p)?;

    if r == 2 {
        return Ok(1);
    }

    if r == 3 {
        let field = m.mem.i8(p + tpos::FIELD);
        let at = m.mem.i32(p + tpos::NODE);
        let n = if back == 0 { rmost(m, d, field, at)? } else { lmost(m, d, field, at)? };
        m.mem.set_i32(p + tpos::NODE, n);
        m.mem.set_u8(p + tpos::FLAGS, 1);
        return Ok(1);
    }

    if r == 4 {
        m.mem.set_u8(p + tpos::FLAGS, 1);
        return Ok(1);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `for_loop_preamble`.
pub fn for_loop_preamble(m: &mut Machine, d: Ref, tag: i32, loop_: i32, f: i32, tok: Ref) -> R<i32> {
    let v = dvars(m, d);
    let lpta = d + state::LPTA;

    m.mem.set_i32(v + vars::LOOP_TAG, loop_);
    m.mem.set_i32(v + vars::TEST_TAG, tag);
    m.mem.set_i8(v + vars::TESTING, 0);

    m.mem.set_u8(lpta + tpos::FLAGS, 1);
    m.mem.set_i32(lpta + tpos::NODE, m.mem.i32(tok + token::VALUE));

    if vtstsnc_tv(m, d, lpta)? != 0 {
        return Ok(0);
    }

    let node = m.mem.i32(lpta + tpos::NODE);
    if node == 0 {
        return Ok(0);
    }
    let base = m.mem.i32(v + vars::FENCE_BASE);
    if (m.mem.i32(node.wrapping_add(base.wrapping_add(f).wrapping_mul(4))) & 1) == 0 {
        return Ok(0);
    }

    m.mem.set_i32(v + vars::SCAN_PTR, m.mem.i32(lpta + tpos::NODE));
    m.mem.set_u8(v + vars::SCAN_FIELD, f as u8);
    m.mem.set_u8(v + vars::SCAN_HELD, 1);
    let index = m.mem.i32(d + state::FENCE_INDEX);
    let slot = m.mem.u8(index.wrapping_add(f)) as i32;
    let marks = m.mem.i32(d + state::FENCE_MARKS);
    m.mem.set_u8(marks.wrapping_add(slot), 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `dupsync`.
pub fn dupsync(m: &mut Machine, d: Ref, t: i32, src: i32, back: u8) -> R<i32> {
    let bs = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    let mut i: u8 = 0;

    while i < m.mem.u8(d + state::NSTMTS) {
        let here = m.mem.i32(src.wrapping_add(bs.wrapping_add(i as i32).wrapping_mul(4)));

        if (here & 1) != 0 {
            if back != 0 {
                let l = m.mem.i32(src.wrapping_add(0xc).wrapping_add((i as i32).wrapping_mul(4))) & !3;

                if vproject(m, d, t, l, src, i)? == 0 {
                    return Ok(0);
                }
            } else if vproject(m, d, t, src, here & !3, i)? == 0 {
                return Ok(0);
            }
        }

        i = i.wrapping_add(1);
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `vdef_proj`.
pub fn vdef_proj(m: &mut Machine, d: Ref, t: i32, f: u8) -> R<i32> {
    if t == 0 {
        return Ok(0);
    }

    let base = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    if (m.mem.i32(t.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4))) & 1) != 0 {
        return Ok(1);
    }

    let l = vgetsc(m, d, 1, 1, t, f)?;

    if l == 0 {
        return Ok(0);
    }

    let r = if m.mem.i32(dvars(m, d) + vars::CTX_BOTH) != 0 { vgetsc(m, d, 0, 1, t, f)? } else { VRSYNC(m, d, l, f as i8)? };

    vproject(m, d, t, l, r, f)
}

/// C: `src/delta/delta.c`, `vprt_range`.
pub fn vprt_range(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    if vtimept_tv(m, d, a, 0)? == 0 {
        return Ok(0);
    }
    if vtimept_tv(m, d, b, 1)? == 0 {
        return Ok(0);
    }

    if (m.mem.u8(a + tpos::FLAGS) & 2) != 0 && m.mem.i32(a + tpos::OFFSET) > 0 {
        let at = m.mem.i32(a + tpos::NODE);
        let field = m.mem.i8(a + tpos::FIELD);
        let n = VRSYNC(m, d, at, field)?;
        m.mem.set_i32(a + tpos::NODE, n);
    }

    if (m.mem.u8(b + tpos::FLAGS) & 2) != 0 && m.mem.i32(b + tpos::OFFSET) < 0 {
        let at = m.mem.i32(b + tpos::NODE);
        let field = m.mem.i8(b + tpos::FIELD);
        let n = VLSYNC(m, at, field)?;
        m.mem.set_i32(b + tpos::NODE, n);
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `forto_adv_r`.
#[allow(clippy::too_many_arguments)]
pub fn forto_adv_r(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref) -> R<i32> {
    let v = dvars(m, d);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 1);

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    clearDeltaStackBack(m, d)?;
    m.mem.set_i32(dstack(m, d) + stack::UNKNOWN_9C, 0);
    m.mem.set_i8(v + vars::TESTING, 1);
    m.mem.set_i32(d + state::UNKNOWN_3C, bound as i32);
    m.mem.set_i32(tok + token::VALUE, m.mem.i32(v + vars::SCAN_PTR));
    Ok(2)
}

/// C: `src/delta/delta.c`, `scan_here`.
pub fn scan_here(m: &mut Machine, d: Ref) -> R<i32> {
    let v = dvars(m, d);
    let ptr = m.mem.i32(v + vars::SCAN_PTR);
    let base = m.mem.i32(v + vars::FENCE_BASE);
    let field = m.mem.u8(v + vars::SCAN_FIELD) as i32;

    Ok(m.mem.i32(ptr.wrapping_add(base.wrapping_add(field).wrapping_mul(4))) & !3)
}

/// C: `src/delta/delta.c`, `forto_adv_upto_r`.
#[allow(clippy::too_many_arguments)]
pub fn forto_adv_upto_r(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref) -> R<i32> {
    let v = dvars(m, d);
    let mut nx: i32;

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 1);

    let target = m.mem.i32(end + token::VALUE);
    vscanadvUptoTokenOrMarker(m, d, target, 0)?;
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    nx = scan_here(m, d)?;
    if nx == 0 {
        return Ok(0);
    }
    if (m.mem.i32(nx) & 2) != 0 {
        return Ok(0);
    }

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    let target = m.mem.i32(end + token::VALUE);
    vscanadvUptoTokenOrMarker(m, d, target, 0)?;
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    nx = scan_here(m, d)?;
    if nx == 0 {
        return Ok(0);
    }
    if (m.mem.i32(nx) & 2) != 0 {
        return Ok(0);
    }

    clearDeltaStackBack(m, d)?;
    m.mem.set_i32(dstack(m, d) + stack::UNKNOWN_9C, 0);
    m.mem.set_i8(v + vars::TESTING, 1);
    m.mem.set_i32(d + state::UNKNOWN_3C, bound as i32);
    m.mem.set_i32(tok + token::VALUE, m.mem.i32(v + vars::SCAN_PTR));
    Ok(2)
}

/// C: `src/delta/delta.c`, `setd_lookup`.
pub fn setd_lookup(m: &mut Machine, d: Ref, arg: i32, set: i16) -> R<i32> {
    let lpta = d + state::LPTA;
    let rpta = d + state::RPTA;

    if m.mem.i32(lpta + tpos::NODE) == 0 || m.mem.i32(rpta + tpos::NODE) == 0 {
        return Ok(1);
    }

    if vprt_range(m, d, lpta, rpta)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let desc = m.mem.i32(d + state::SETS).wrapping_add((set as i32).wrapping_mul(0x24));

    let from = m.mem.i32(lpta + tpos::NODE);
    let to = m.mem.i32(rpta + tpos::NODE);
    if setdlookup(m, d, from, to, desc, arg)? == 0 {
        return Ok(1);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `vmark`.
pub fn vmark(m: &mut Machine, d: Ref, st: u8, fld: u8, t: i32, stop: i32, value: Ref) -> R<i32> {
    let mut t = t;
    let s = dstack(m, d);
    let base = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    let e = vstmtbl(m)?.wrapping_add((st as i32).wrapping_mul(stmt::SIZE));
    let mark = m.mem.stack_mark();
    let kept = m.mem.stack_alloc(1);

    m.mem.set_u8(kept, fld);

    m.mem.set_i16(s + stack::MARK_KIND, -1);
    m.mem.set_i32(s + stack::MARK_FLD, kept);
    m.mem.set_u8(s + stack::MARK_FLAG, 0);

    let mut w = EVV_WALK_MAX;

    while t != m.mem.i32(s + stack::SPINE_R) && t != stop {
        let next = m.mem.i32(t.wrapping_add(base.wrapping_add(st as i32).wrapping_mul(4))) & !3;

        EVV_WALKED(m, d, &mut w)?;

        if next != 0 && (m.mem.i32(next) & 2) != 0 {
            t = next;
            continue;
        }

        let rec = TFLDS(m, next)?;
        stmt_put(m, e, fld as i32, rec, value)?;
        t = m.mem.i32(next.wrapping_add(4)) & !3;
    }

    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/delta/delta.c`, `visleft`.
pub fn visleft(m: &mut Machine, d: Ref, a: i32, b: i32) -> R<i32> {
    let s = dstack(m, d);
    let base = m.mem.i32(dvars(m, d) + vars::FENCE_BASE);
    let mut slot: i32 = -1;
    let mut p: i32;
    let mut fld: i8 = -10;
    let mut alt: i8 = 0;

    if a == b {
        return Ok(0);
    }

    if m.mem.i32(dvars(m, d) + vars::RELINK) != 0 && NONSEQ(m, a)? == 0 && NONSEQ(m, b)? == 0 {
        if m.mem.i32(s + stack::LEFT_STAMP) == m.g.spine_changed {
            for i in 0..50 {
                if m.mem.i32(s + stack::LEFT_A + 4 * i) != a || m.mem.i32(s + stack::LEFT_B + 4 * i) != b {
                    continue;
                }
                let hits = m.mem.i32(s + stack::LEFT_HITS + 4 * i);
                m.mem.set_i32(s + stack::LEFT_HITS + 4 * i, hits.wrapping_add(1));
                return Ok(m.mem.i32(s + stack::LEFT_ANS + 4 * i));
            }

            let next = m.mem.i32(s + stack::LEFT_NEXT).wrapping_add(1);
            m.mem.set_i32(s + stack::LEFT_NEXT, next);
            if m.mem.i32(s + stack::LEFT_NEXT) >= 50 {
                m.mem.set_i32(s + stack::LEFT_NEXT, 0);
            }

            slot = m.mem.i32(s + stack::LEFT_NEXT);
            while m.mem.i32(s + stack::LEFT_HITS + 4 * slot) > 12 {
                slot += 1;
                if slot >= 50 {
                    slot = 0;
                }
                if slot == m.mem.i32(s + stack::LEFT_NEXT) {
                    break;
                }
            }

            m.mem.set_i32(s + stack::LEFT_NEXT, slot);
            m.mem.set_i32(s + stack::LEFT_A + 4 * slot, a);
            m.mem.set_i32(s + stack::LEFT_B + 4 * slot, b);
            m.mem.set_i32(s + stack::LEFT_HITS + 4 * slot, 1);
        } else {
            for i in 0..50 {
                m.mem.set_i32(s + stack::LEFT_A + 4 * i, 0);
                m.mem.set_i32(s + stack::LEFT_B + 4 * i, 0);
                m.mem.set_i32(s + stack::LEFT_HITS + 4 * i, 0);
            }

            slot = 0;
            m.mem.set_i32(s + stack::LEFT_A, a);
            m.mem.set_i32(s + stack::LEFT_B, b);
            m.mem.set_i32(s + stack::LEFT_HITS, 1);
            m.mem.set_i32(s + stack::LEFT_NEXT, 0);
            let stamp = m.g.spine_changed;
            m.mem.set_i32(s + stack::LEFT_STAMP, stamp);
        }

        p = m.mem.i32(b + node::LINK) & !3;
        let mut w1 = EVV_WALK_MAX;

        loop {
            EVV_WALKED(m, d, &mut w1)?;

            if p == 0 {
                m.mem.set_i32(s + stack::LEFT_ANS + 4 * slot, 0);
                return Ok(0);
            }
            if p == a {
                m.mem.set_i32(s + stack::LEFT_ANS + 4 * slot, 1);
                return Ok(1);
            }
            p = m.mem.i32(p + node::LINK) & !3;
        }
    }

    let mut j: i8 = (m.mem.u8(d + state::NSTMTS) as i32 - 1) as i8;
    while j >= 0 {
        let ji = j as i32;
        if (m.mem.i32(a.wrapping_add(base.wrapping_add(ji).wrapping_mul(4))) & 1) != 0 {
            if (m.mem.i32(b.wrapping_add(base.wrapping_add(ji).wrapping_mul(4))) & 1) != 0 {
                fld = j;
                break;
            }

            alt = j;
        }
        j -= 1;
    }

    if fld != -10 {
        p = VLSYNC(m, b, fld)?;
        if p == 0 {
            if slot >= 0 {
                m.mem.set_i32(s + stack::LEFT_ANS + 4 * slot, 0);
            }
            return Ok(0);
        }
    } else {
        fld = alt;
        p = vgetsc(m, d, 1, 1, b, fld as u8)?;
    }

    let mut w2 = EVV_WALK_MAX;

    while p != a {
        EVV_WALKED(m, d, &mut w2)?;
        p = m.mem.i32(p.wrapping_add(0xc).wrapping_add((fld as i32).wrapping_mul(4))) & !3;
        if p == 0 {
            if slot >= 0 {
                m.mem.set_i32(s + stack::LEFT_ANS + 4 * slot, 0);
            }
            return Ok(0);
        }

        if (m.mem.i32(p) & 2) == 0 {
            p = m.mem.i32(p) & !3;
        }
    }

    if slot >= 0 {
        m.mem.set_i32(s + stack::LEFT_ANS + 4 * slot, 1);
    }
    Ok(1)
}

/// C: `src/delta/delta.c`, `visright`.
pub fn visright(m: &mut Machine, d: Ref, a: i32, b: i32) -> R<i32> {
    visleft(m, d, b, a)
}

/// C: `src/delta/delta.c`, `vcomp_pta`.
pub fn vcomp_pta(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    let v = dvars(m, d);
    let loose: Ref;
    let other: i32;

    if (m.mem.u8(a + tpos::FLAGS) & 1) != 0 && (m.mem.u8(b + tpos::FLAGS) & 1) != 0 {
        let ne = (m.mem.i32(a + tpos::NODE) != m.mem.i32(b + tpos::NODE)) as i8;
        m.mem.set_i8(v + vars::COMPARED_EQUAL, ne);
        return Ok(0);
    }

    if (m.mem.u8(a + tpos::FLAGS) & 2) != 0 && (m.mem.u8(b + tpos::FLAGS) & 2) != 0 {
        vnormalize(m, d, a)?;
        vnormalize(m, d, b)?;

        if m.mem.i8(a + tpos::FIELD) == m.mem.i8(b + tpos::FIELD)
            && m.mem.i32(a + tpos::NODE) == m.mem.i32(b + tpos::NODE)
            && m.mem.i32(a + tpos::OFFSET) == m.mem.i32(b + tpos::OFFSET)
        {
            m.mem.set_i8(v + vars::COMPARED_EQUAL, 0);
        } else {
            m.mem.set_i8(v + vars::COMPARED_EQUAL, 1);
        }

        return Ok(0);
    }

    if (m.mem.u8(a + tpos::FLAGS) & 2) != 0 {
        loose = a;
        other = m.mem.i32(b + tpos::NODE);
    } else {
        loose = b;
        other = m.mem.i32(a + tpos::NODE);
    }

    let r = vnormalize(m, d, loose)?;

    if r == 0 {
        return Ok(1);
    }

    if r == 1 || r == 2 {
        m.mem.set_i8(v + vars::COMPARED_EQUAL, 1);
        return Ok(0);
    }

    if r == 3 {
        let field = m.mem.i8(loose + tpos::FIELD);
        let at = m.mem.i32(loose + tpos::NODE);
        let lm = lmost(m, d, field, at)?;
        let field = m.mem.i8(loose + tpos::FIELD);
        let at = m.mem.i32(loose + tpos::NODE);
        let rm = rmost(m, d, field, at)?;
        let lo: i32;
        let hi: i32;

        let base = m.mem.i32(v + vars::FENCE_BASE);
        let fi = m.mem.i8(loose + tpos::FIELD) as i32;
        if (m.mem.i32(other.wrapping_add(base.wrapping_add(fi).wrapping_mul(4))) & 1) != 0 {
            hi = other;
            lo = hi;
        } else {
            lo = m.mem.i32(other.wrapping_add(0xc).wrapping_add(fi.wrapping_mul(4))) & !3;
            hi = m.mem.i32(other.wrapping_add(base.wrapping_add(fi).wrapping_mul(4))) & !3;
        }

        if (lo == lm || visleft(m, d, lm, lo)? != 0) && (hi == rm || visright(m, d, rm, hi)? != 0) {
            m.mem.set_i8(v + vars::COMPARED_EQUAL, 0);
        } else {
            m.mem.set_i8(v + vars::COMPARED_EQUAL, 1);
        }

        return Ok(0);
    }

    if r == 4 {
        let ne = (m.mem.i32(loose + tpos::NODE) != other) as i8;
        m.mem.set_i8(v + vars::COMPARED_EQUAL, ne);
        return Ok(0);
    }

    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vgetsc_without_context_reads_the_neighbour() {
        let mut m = Machine::new();
        let d = m.mem.calloc(1, state::SIZE as usize);
        let v = m.mem.calloc(1, vars::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_i32(v + vars::FENCE_BASE, 11);
        let t = m.mem.calloc(1, 0x80);
        m.mem.set_i32(t + 0xc + 8, 0x1003);
        m.mem.set_i32(t + 13 * 4, 0x2001);

        assert_eq!(vgetsc(&mut m, d, 1, 0, t, 2).unwrap(), 0x1000);
        assert_eq!(vgetsc(&mut m, d, 0, 0, t, 2).unwrap(), 0x2000);
    }

    #[test]
    fn dupsync_skips_fields_already_projected() {
        let mut m = Machine::new();
        let d = m.mem.calloc(1, state::SIZE as usize);
        let v = m.mem.calloc(1, vars::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_i32(v + vars::FENCE_BASE, 11);
        m.mem.set_u8(d + state::NSTMTS, 3);
        let src = m.mem.calloc(1, 0x80);
        let t = m.mem.calloc(1, 0x80);
        for i in 0..3 {
            m.mem.set_i32(src + (11 + i) * 4, 1);
            m.mem.set_i32(t + (11 + i) * 4, 1);
        }

        assert_eq!(dupsync(&mut m, d, t, src, 0).unwrap(), 1);
        assert_eq!(dupsync(&mut m, d, t, src, 1).unwrap(), 1);
    }
}
