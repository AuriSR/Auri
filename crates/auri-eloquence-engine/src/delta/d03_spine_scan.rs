//! Translated from `src/delta/delta.c`.

use crate::delta::layout::{
    delta_fixed_int, delta_int_fixed, fielddesc, loc, node, operand, seqctl, stack, state, stmt, vars, DELTA_FIXED_UNSET, DK_FIXED, DK_LONG,
    DK_SHORT, DK_SHORT2, DK_SYNC, DK_UBYTE, EVV_WALK_MAX,
};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `d->vars`
fn vars_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::VARS)
}

/// `d->stack`
fn stack_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `v->fence_base`
fn fence_base(m: &Machine, d: Ref) -> i32 {
    m.mem.i32(vars_of(m, d) + vars::FENCE_BASE)
}

/// `&vstmtbl[k]`
fn stmt_at(m: &mut Machine, k: i32) -> R<Ref> {
    Ok(vstmtbl(m)?.wrapping_add(k.wrapping_mul(stmt::SIZE)))
}

/// `&e->fields[f]`
fn field_at(m: &Machine, e: Ref, f: i32) -> Ref {
    m.mem.i32(e + stmt::FIELDS).wrapping_add(f.wrapping_mul(fielddesc::SIZE))
}

/// `*(int32_t *)a`
fn rd(m: &Machine, a: Ref) -> i32 {
    m.mem.i32(a)
}

/// C: `src/delta/delta.c`, `DELSPINE`.
pub fn DELSPINE(m: &mut Machine, d: Ref, t: Ref) -> R<()> {
    let base = fence_base(m, d);
    let next = m.mem.i32(t + node::LINK) & !3;
    let prev = rd(m, t.wrapping_add(base.wrapping_mul(4)).wrapping_sub(8)) & !3;
    let back = next.wrapping_add(base.wrapping_mul(4)).wrapping_sub(8);
    let fwd = prev.wrapping_add(4);

    let b = rd(m, back);
    m.mem.set_i32(back, (b & 3) | prev);
    let f = rd(m, fwd);
    m.mem.set_i32(fwd, (f & 3) | next);
    m.g.spine_changed = m.g.spine_changed.wrapping_add(1);
    Ok(())
}

/// C: `src/delta/delta.c`, `scan_fenced`.
pub fn scan_fenced(m: &mut Machine, d: Ref, cur: i32, field: i32, usefence: i32, at: Ref) -> R<i32> {
    let v = vars_of(m, d);
    let mut i: i32 = 0;

    if m.mem.i8(v + vars::FENCE_COUNT) != 0 && usefence != 0 && m.mem.u8(v + vars::SCAN_HELD) == 0 {
        while i < m.mem.i8(v + vars::FENCE_COUNT) as i32 {
            let chars = m.mem.i32(d + state::FENCE_CHARS);
            let ch = m.mem.u8(chars.wrapping_add(i)) as i32;

            let fb = m.mem.i32(v + vars::FENCE_BASE);
            if (rd(m, cur.wrapping_add(fb.wrapping_add(ch).wrapping_mul(4))) & 1) != 0 {
                m.mem.set_i32(at, i);
                return Ok(1);
            }

            let chars = m.mem.i32(d + state::FENCE_CHARS);
            let c = m.mem.u8(chars.wrapping_add(i)) as i8;
            if FENCED(m, d, cur, c)? != 0 {
                let chars = m.mem.i32(d + state::FENCE_CHARS);
                if field != m.mem.u8(chars.wrapping_add(i)) as i32 {
                    let marks = m.mem.i32(d + state::FENCE_MARKS);
                    if m.mem.u8(marks.wrapping_add(i)) == 0 {
                        m.mem.set_i32(at, i);
                        return Ok(1);
                    }
                }
            }

            let marks = m.mem.i32(d + state::FENCE_MARKS);
            m.mem.set_u8(marks.wrapping_add(i), 0);
            i += 1;
        }
    }

    m.mem.set_i32(at, i);
    Ok(0)
}

/// C: `src/delta/delta.c`, `scan_step`.
pub fn scan_step(m: &mut Machine, d: Ref, cur: i32, field: i32) -> R<i32> {
    let v = vars_of(m, d);

    if m.mem.u8(v + vars::SCAN_REV) != 0 {
        let fb = m.mem.i32(v + vars::FENCE_BASE);
        return Ok(rd(m, cur.wrapping_add(fb.wrapping_add(field).wrapping_mul(4))) & !3);
    }
    Ok(rd(m, cur.wrapping_add(0xc).wrapping_add(field.wrapping_mul(4))) & !3)
}

/// `for (; i < v->fence_count; i++) fence_marks[i] = 0;`
fn clear_marks_from(m: &mut Machine, d: Ref, mut i: i32) {
    let v = vars_of(m, d);
    while i < m.mem.i8(v + vars::FENCE_COUNT) as i32 {
        let marks = m.mem.i32(d + state::FENCE_MARKS);
        m.mem.set_u8(marks.wrapping_add(i), 0);
        i += 1;
    }
}

/// C: `src/delta/delta.c`, `vscanadv`.
pub fn vscanadv(m: &mut Machine, d: Ref, step: i32, usefence: i32) -> R<i32> {
    let v = vars_of(m, d);
    let cur = m.mem.i32(v + vars::SCAN_PTR);
    let field = m.mem.u8(v + vars::SCAN_FIELD) as i32;

    let mark = m.mem.stack_mark();
    let ip = m.mem.stack_alloc(4);

    if scan_fenced(m, d, cur, field, usefence, ip)? != 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }
    let i = m.mem.i32(ip);
    m.mem.stack_release(mark);

    if cur == 0 {
        return Ok(0);
    }

    let mut next = scan_step(m, d, cur, field)?;
    if next == 0 {
        return Ok(0);
    }

    if (rd(m, next) & 2) == 0 {
        if step == 0 {
            return Ok(0);
        }
        if m.mem.u8(v + vars::SCAN_REV) != 0 {
            next = rd(m, next.wrapping_add(4)) & !3;
        } else {
            next = rd(m, next) & !3;
        }
    }

    m.mem.set_i32(v + vars::SCAN_PTR, next);
    m.mem.set_u8(v + vars::SCAN_HELD, 0);

    clear_marks_from(m, d, i);

    Ok(1)
}

/// C: `src/delta/delta.c`, `clink`.
pub fn clink(m: &mut Machine, d: Ref, p: i32) -> R<Ref> {
    Ok(p.wrapping_add(fence_base(m, d).wrapping_mul(4)).wrapping_sub(4))
}

/// C: `src/delta/delta.c`, `rlink`.
pub fn rlink(m: &mut Machine, d: Ref, p: i32) -> R<Ref> {
    Ok(p.wrapping_add(fence_base(m, d).wrapping_mul(4)).wrapping_sub(8))
}

/// C: `src/delta/delta.c`, `flushDeletedDeltaObjects`.
pub fn flushDeletedDeltaObjects(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/delta/delta.c`, `SETSPINEL`.
pub fn SETSPINEL(m: &mut Machine, t: Ref, v: i32) -> R<()> {
    let l = m.mem.i32(t + node::LINK);
    m.mem.set_i32(t + node::LINK, (l & 3) | v);
    Ok(())
}

/// C: `src/delta/delta.c`, `SETSPINER`.
pub fn SETSPINER(m: &mut Machine, d: Ref, t: Ref, v: i32) -> R<()> {
    let r = rlink(m, d, t)?;
    let x = rd(m, r);
    m.mem.set_i32(r, (x & 3) | v);
    Ok(())
}

/// C: `src/delta/delta.c`, `bspush_ca_boa`.
pub fn bspush_ca_boa(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    bspush_boa(m, d)?;
    bspush_ca(m, d, tag)
}

/// C: `src/delta/delta.c`, `bspush_ca_scan_boa`.
pub fn bspush_ca_scan_boa(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    bspush_boa(m, d)?;
    bspush_ca_scan(m, d, tag)
}

/// C: `src/delta/delta.c`, `forceErrorBacktrack`.
pub fn forceErrorBacktrack(m: &mut Machine, d: Ref) -> R<()> {
    m.delta_run_give_up();
    throwDeltaErrorNow(m, d)?;
    let buf = m.mem.i32(vars_of(m, d) + vars::ERR_JMP);
    Err(m.land_jump(buf, 1))
}

/// C: `src/delta/delta.c`, `push_ptr_init`.
pub fn push_ptr_init(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    m.mem.set_i32(p + loc::VALUE, 0);
    m.mem.set_i16(p + loc::KIND, DK_SYNC);
    push_ptr(m, d, p)?;
    Ok(())
}

/// C: `src/delta/delta.c`, `set_saved_ptrs`.
pub fn set_saved_ptrs(m: &mut Machine, d: Ref, was: i32, now: i32) -> R<()> {
    let v = vars_of(m, d);

    let mut i = 0;
    while i < m.mem.i32(d + state::NWORD) {
        let words = m.mem.i32(d + state::WORD);
        let cell = m.mem.i32(words.wrapping_add(4 * i));

        if rd(m, cell) == was {
            m.mem.set_i32(cell, now);
        }
        i += 1;
    }

    let mut at = m.mem.i32(v + vars::ACTIVE_RECORD);
    let mut end = m.mem.i32(v + vars::PTR_COUNT);

    while end > 0 {
        i = at;
        while i < end {
            let p = m.mem.i32(v + vars::PTR_STACK + 4 * i);

            if m.mem.i32(p + loc::VALUE) == was {
                m.mem.set_i32(p + loc::VALUE, now);
            }
            i += 1;
        }

        end = at - 2;
        at = m.mem.i32(v + vars::PTR_STACK + 4 * (at - 1));
    }
    Ok(())
}

/// `npush_i`, `npush_f`
fn npush_kind(m: &mut Machine, d: Ref, x: i32, kind: i16) -> R<()> {
    let mark = m.mem.stack_mark();
    let xp = m.mem.stack_alloc(4);
    m.mem.set_i32(xp, x);
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    m.mem.set_i32(v + operand::PTR, xp);
    m.mem.set_i16(v + operand::KIND, kind);
    m.mem.set_i8(v + operand::FLAG, 0);
    vnspush(m, d, v)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `npush_i`.
pub fn npush_i(m: &mut Machine, d: Ref, x: i32) -> R<()> {
    npush_kind(m, d, x, DK_SHORT2)
}

/// C: `src/delta/delta.c`, `npush_f`.
pub fn npush_f(m: &mut Machine, d: Ref, x: i32) -> R<()> {
    npush_kind(m, d, x, DK_FIXED)
}

/// C: `src/delta/delta.c`, `npush_s`.
pub fn npush_s(m: &mut Machine, d: Ref, x: i32) -> R<()> {
    npush_kind(m, d, x, DK_UBYTE)
}

/// C: `src/delta/delta.c`, `vscaninit`.
pub fn vscaninit(m: &mut Machine, d: Ref) -> R<()> {
    let v = vars_of(m, d);

    m.mem.set_i32(v + vars::SCAN_PTR, 0);
    m.mem.set_u8(v + vars::SCAN_FIELD, 0);
    m.mem.set_u8(v + vars::SCAN_REV, 1);
    m.mem.set_u8(v + vars::SCAN_HELD, 1);
    Ok(())
}

/// C: `src/delta/delta.c`, `vmovel`.
pub fn vmovel(m: &mut Machine, d: Ref, t: Ref, f: u8) -> R<Ref> {
    let mut t = t;
    let mut w = EVV_WALK_MAX;

    loop {
        let next = m.mem.i32(t + node::SYNCS + 4 * f as i32) & !3;

        EVV_WALKED(m, d, &mut w)?;

        if next == 0 {
            return Ok(t);
        }
        if (rd(m, next) & 2) == 0 {
            return Ok(t);
        }
        t = next;
    }
}

/// C: `src/delta/delta.c`, `vmover`.
pub fn vmover(m: &mut Machine, d: Ref, t: Ref, f: u8) -> R<Ref> {
    let mut t = t;
    let mut w = EVV_WALK_MAX;

    loop {
        let fb = fence_base(m, d);
        let next = rd(m, t.wrapping_add(fb.wrapping_add(f as i32).wrapping_mul(4))) & !3;

        EVV_WALKED(m, d, &mut w)?;

        if next == 0 {
            return Ok(t);
        }
        if (rd(m, next) & 2) == 0 {
            return Ok(t);
        }
        t = next;
    }
}

/// C: `src/delta/delta.c`, `INSSPINEL`.
pub fn INSSPINEL(m: &mut Machine, d: Ref, n: Ref, t: Ref) -> R<()> {
    let old = m.mem.i32(t + node::LINK) & !3;

    let nl = m.mem.i32(n + node::LINK);
    m.mem.set_i32(n + node::LINK, (nl & 3) | old);

    let r = rlink(m, d, old)?;
    let x = rd(m, r);
    m.mem.set_i32(r, (x & 3) | n);

    let tl = m.mem.i32(t + node::LINK);
    m.mem.set_i32(t + node::LINK, (tl & 3) | n);

    let r = rlink(m, d, n)?;
    let x = rd(m, r);
    m.mem.set_i32(r, (x & 3) | t);

    m.g.spine_changed = m.g.spine_changed.wrapping_add(1);
    Ok(())
}

/// C: `src/delta/delta.c`, `INSSPINER`.
pub fn INSSPINER(m: &mut Machine, d: Ref, n: Ref, t: Ref) -> R<()> {
    let rt = rlink(m, d, t)?;
    let old = rd(m, rt) & !3;

    let r = rlink(m, d, n)?;
    let x = rd(m, r);
    m.mem.set_i32(r, (x & 3) | old);

    let ol = m.mem.i32(old + node::LINK);
    m.mem.set_i32(old + node::LINK, (ol & 3) | n);

    let r = rlink(m, d, t)?;
    let x = rd(m, r);
    m.mem.set_i32(r, (x & 3) | n);

    let nl = m.mem.i32(n + node::LINK);
    m.mem.set_i32(n + node::LINK, (nl & 3) | t);

    m.g.spine_changed = m.g.spine_changed.wrapping_add(1);
    Ok(())
}

fn first_field_zero(m: &mut Machine, e: Ref, kind: i16, walkable: u8, next: i32, keep: i32) -> R<i32> {
    if kind == DK_SHORT2 {
        if next != 0 && walkable != 0 {
            let rec = TFLDS(m, next)?;
            let at = stmt_get(m, e, 0, rec)?;
            return Ok((m.mem.i16(at) == 0) as i32);
        }
        return Ok(0);
    } else if kind == DK_LONG {
        if next != 0 && walkable != 0 {
            let rec = TFLDS(m, next)?;
            let at = stmt_get(m, e, 0, rec)?;
            return Ok((m.mem.i32(at) == 0) as i32);
        }
        return Ok(0);
    }
    Ok(keep)
}

/// C: `src/delta/delta.c`, `lmost`.
pub fn lmost(m: &mut Machine, d: Ref, f: i8, t: Ref) -> R<Ref> {
    let fi = f as i32;
    let e = stmt_at(m, fi)?;
    let walkable = m.mem.u8(e + stmt::WALKABLE);
    let f0 = field_at(m, e, 0);
    let kind = m.mem.i16(f0 + fielddesc::KIND);
    let mut t = t;
    let mut next = rd(m, t.wrapping_add(0xc).wrapping_add(fi.wrapping_mul(4))) & !3;
    let mut keep: i32 = 0;

    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if next != 0 && (rd(m, next) & 2) != 0 {
            t = next;
            next = rd(m, t.wrapping_add(0xc).wrapping_add(fi.wrapping_mul(4))) & !3;
            continue;
        }

        keep = first_field_zero(m, e, kind, walkable, next, keep)?;

        if keep == 0 {
            return Ok(t);
        }

        next = rd(m, next) & !3;
    }
}

/// C: `src/delta/delta.c`, `rmost`.
pub fn rmost(m: &mut Machine, d: Ref, f: i8, t: Ref) -> R<Ref> {
    let fi = f as i32;
    let e = stmt_at(m, fi)?;
    let walkable = m.mem.u8(e + stmt::WALKABLE);
    let f0 = field_at(m, e, 0);
    let kind = m.mem.i16(f0 + fielddesc::KIND);
    let mut t = t;
    let fb = fence_base(m, d);
    let mut next = rd(m, t.wrapping_add(fb.wrapping_add(fi).wrapping_mul(4))) & !3;
    let mut keep: i32 = 0;
    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if next != 0 && (rd(m, next) & 2) != 0 {
            t = next;
            let fb = fence_base(m, d);
            next = rd(m, t.wrapping_add(fb.wrapping_add(fi).wrapping_mul(4))) & !3;
            continue;
        }

        keep = first_field_zero(m, e, kind, walkable, next, keep)?;

        if keep == 0 {
            return Ok(t);
        }

        next = rd(m, next.wrapping_add(4)) & !3;
    }
}

/// C: `src/delta/delta.c`, `vassign`.
pub fn vassign(m: &mut Machine, d: Ref, dst: Ref, src: Ref) -> R<()> {
    let _ = d;
    let dk = m.mem.i16(dst + operand::KIND);
    let sk = m.mem.i16(src + operand::KIND);
    let dp = m.mem.i32(dst + operand::PTR);
    let sp = m.mem.i32(src + operand::PTR);

    match dk {
        DK_UBYTE => {
            let x = m.mem.i8(sp);
            m.mem.set_i8(dp, x);
        }
        DK_SHORT => {
            let x = m.mem.i16(sp);
            m.mem.set_i16(dp, x);
        }
        DK_LONG => {
            if sk == DK_LONG {
                let x = m.mem.i32(sp);
                m.mem.set_i32(dp, x);
            } else if sk == DK_SHORT2 {
                let x = m.mem.i16(sp) as i32;
                m.mem.set_i32(dp, x);
            } else if sk == DK_FIXED {
                let x = m.mem.i32(sp);
                let y = if x == DELTA_FIXED_UNSET { 0x8000_0001u32 as i32 } else { delta_fixed_int(x) };
                m.mem.set_i32(dp, y);
            }
        }
        DK_SHORT2 => {
            if sk == DK_LONG || sk == DK_SHORT2 {
                let x = m.mem.i16(sp);
                m.mem.set_i16(dp, x);
            } else if sk == DK_FIXED {
                let x = m.mem.i32(sp);
                let y = if x == DELTA_FIXED_UNSET { 0x8001u16 as i16 } else { delta_fixed_int(x) as i16 };
                m.mem.set_i16(dp, y);
            }
        }
        DK_FIXED => {
            if sk == DK_FIXED {
                let x = m.mem.i32(sp);
                m.mem.set_i32(dp, x);
            } else if sk == DK_SHORT2 {
                let y = if m.mem.u16(sp) == 0x8001 { DELTA_FIXED_UNSET } else { delta_int_fixed(m.mem.i16(sp) as i32) };
                m.mem.set_i32(dp, y);
            } else if sk == DK_LONG {
                let x = m.mem.i32(sp);
                let y = if x == 0x8000_0001u32 as i32 { DELTA_FIXED_UNSET } else { delta_int_fixed(x) };
                m.mem.set_i32(dp, y);
            }
        }
        DK_SYNC => {
            m.mem.copy(dp, sp, 4);
        }
        _ => {
            let len = stmt_length(m, dk as i32)?;
            m.mem.copy(dp, sp, len as u32 as usize);
        }
    }
    Ok(())
}

fn scan_link(m: &Machine, d: Ref, p: i32) -> i32 {
    let v = vars_of(m, d);
    let sf = m.mem.u8(v + vars::SCAN_FIELD) as i32;
    if m.mem.u8(v + vars::SCAN_REV) == 0 {
        rd(m, p.wrapping_add(0xc).wrapping_add(sf.wrapping_mul(4))) & !3
    } else {
        let fb = m.mem.i32(v + vars::FENCE_BASE);
        rd(m, p.wrapping_add(fb.wrapping_add(sf).wrapping_mul(4))) & !3
    }
}

/// C: `src/delta/delta.c`, `npush_fld`.
pub fn npush_fld(m: &mut Machine, d: Ref, st: u8, fld: u8) -> R<i32> {
    let v = vars_of(m, d);
    let e = stmt_at(m, st as i32)?;
    let mark = m.mem.stack_mark();
    let out = m.mem.stack_alloc(operand::SIZE as usize);

    let fd = field_at(m, e, fld as i32);
    let k = m.mem.i16(fd + fielddesc::KIND);
    m.mem.set_i16(out + operand::KIND, k);
    let fl = m.mem.i8(fd + fielddesc::FLAG);
    m.mem.set_i8(out + operand::FLAG, fl);

    let sp = m.mem.i32(v + vars::SCAN_PTR);
    let mut p = scan_link(m, d, sp);

    if p == 0 {
        m.mem.stack_release(mark);
        return Ok(1);
    }

    let mut w = EVV_WALK_MAX;

    while (rd(m, p) & 2) != 0 {
        EVV_WALKED(m, d, &mut w)?;

        p = scan_link(m, d, p);
        if p == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    let rec = TFLDS(m, p)?;
    let ptr = stmt_get(m, e, fld as i32, rec)?;
    m.mem.set_i32(out + operand::PTR, ptr);
    vnspush(m, d, out)?;
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `ctxspine`.
pub fn ctxspine(m: &mut Machine, d: Ref, t: Ref, f: u8, back: i32) -> R<Ref> {
    let mut t = t;
    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        let fb = fence_base(m, d);
        if (rd(m, t.wrapping_add(fb.wrapping_add(f as i32).wrapping_mul(4))) & 1) != 0 && NONSEQ(m, t)? == 0 {
            return Ok(t);
        }

        if back != 0 {
            t = rd(m, t.wrapping_add(4)) & !3;
        } else {
            let fb = fence_base(m, d);
            t = rd(m, t.wrapping_add(fb.wrapping_mul(4)).wrapping_sub(8)) & !3;
        }
    }
}

/// C: `src/delta/delta.c`, `vnsqflags`.
pub fn vnsqflags(m: &mut Machine, d: Ref, t: Ref) -> R<()> {
    let mut i: i32 = 0;
    let mut count: i32 = 0;
    let mut all: i32 = 0;

    loop {
        let nsq = m.mem.i32(stack_of(m, d) + stack::NSQ_FIELDS);
        let fi = m.mem.i8(nsq.wrapping_add(i)) as i32;
        if fi <= -1 {
            break;
        }
        let fb = fence_base(m, d);
        if (rd(m, t.wrapping_add(fb.wrapping_add(fi).wrapping_mul(4))) & 1) != 0 {
            count += 1;
            all = 1;
        }
        i += 1;
    }

    i = m.mem.u8(d + state::NSTMTS) as i32 - 1;
    while i >= 0 {
        let fb = fence_base(m, d);
        if (rd(m, t.wrapping_add(fb.wrapping_add(i).wrapping_mul(4))) & 1) == 0 {
            i -= 1;
            continue;
        }

        let marks = m.mem.i32(vars_of(m, d) + vars::NSQ_MARKS);
        if m.mem.i8(marks.wrapping_add(i)) == 0 {
            all = 0;
            count += 1;
        }
        if count > 1 && all == 0 {
            break;
        }
        i -= 1;
    }

    if count == 1 {
        SETONESTM(m, t)?;
    } else {
        CLRONESTM(m, t)?;
    }

    if all != 0 {
        SETALLNSQ(m, t)?;
    } else {
        CLRALLNSQ(m, t)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vinitloc_new`.
pub fn vinitloc_new(m: &mut Machine, d: Ref, out: Ref, loc: Ref) -> R<()> {
    let _ = d;
    let lk = m.mem.i16(loc + loc::KIND);

    if lk < 0 {
        m.mem.set_i16(out + operand::KIND, lk);
        match m.mem.i16(out + operand::KIND) {
            DK_LONG | DK_FIXED => m.mem.set_i32(out + operand::PTR, loc.wrapping_add(4)),
            DK_SHORT2 => m.mem.set_i32(out + operand::PTR, loc.wrapping_add(2)),
            DK_SYNC => m.mem.set_i32(out + operand::PTR, loc.wrapping_add(4)),
            _ => {}
        }
        m.mem.set_i8(out + operand::FLAG, 0);
        return Ok(());
    }

    if m.mem.i16(loc + loc::FIELD) == -1 {
        m.mem.set_i16(out + operand::KIND, lk);
        m.mem.set_i32(out + operand::PTR, loc.wrapping_add(4));
        m.mem.set_i8(out + operand::FLAG, 0);
        return Ok(());
    }

    let e = stmt_at(m, lk as i32)?;
    let f = m.mem.i16(loc + loc::FIELD) as i32;

    let ptr = stmt_get(m, e, f, loc.wrapping_add(4))?;
    m.mem.set_i32(out + operand::PTR, ptr);
    let fd = field_at(m, e, f);
    let k = m.mem.i16(fd + fielddesc::KIND);
    m.mem.set_i16(out + operand::KIND, k);
    let fl = m.mem.i8(fd + fielddesc::FLAG);
    m.mem.set_i8(out + operand::FLAG, fl);
    Ok(())
}

/// C: `src/delta/delta.c`, `startloop`.
pub fn startloop(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    let v = vars_of(m, d);
    m.mem.set_i32(v + vars::TEST_TAG, tag as i32);
    clearDeltaStackBack(m, d)?;
    let v = vars_of(m, d);
    m.mem.set_i8(v + vars::TESTING, 0);
    Ok(())
}

/// C: `src/delta/delta.c`, `save_var`.
pub fn save_var(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, v, loc)?;
    vpush_var(m, d, v)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `testFldeq`.
pub fn testFldeq(m: &mut Machine, d: Ref, st: u8, fld: u8, val: u8) -> R<i32> {
    let v = vars_of(m, d);
    let mut p = m.mem.i32(v + vars::SCAN_PTR);
    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        p = scan_link(m, d, p);

        if p == 0 {
            return Ok(1);
        }
        if (rd(m, p) & 2) == 0 {
            break;
        }
    }

    let e = stmt_at(m, st as i32)?;
    let rec = TFLDS(m, p)?;
    let q = stmt_get(m, e, fld as i32, rec)?;
    Ok(if m.mem.u8(q) == val { 0 } else { 1 })
}

/// C: `src/delta/delta.c`, `vinitflds`.
pub fn vinitflds(m: &mut Machine, d: Ref, st: u8, dst: Ref, src: Ref) -> R<()> {
    let _ = d;
    let e = stmt_at(m, st as i32)?;

    let deflt = m.mem.i32(e + stmt::DEFLT);
    let length = m.mem.i32(e + stmt::LENGTH);
    m.mem.copy(dst, deflt, length as u32 as usize);
    stmt_put(m, e, 0, dst, src)?;

    let variants = m.mem.i32(e + stmt::VARIANTS);
    if variants == 0 {
        return Ok(());
    }

    let f0 = field_at(m, e, 0);
    let kind = m.mem.i16(f0 + fielddesc::KIND);
    let stride = m.mem.i32(e + stmt::STRIDE);
    let varlen = m.mem.i32(e + stmt::VARLEN);
    if kind == DK_SHORT {
        let k = m.mem.i16(src) as i32;
        m.mem.copy(dst, variants.wrapping_add(k.wrapping_mul(stride)), varlen as u32 as usize);
    } else if kind == DK_UBYTE {
        let k = m.mem.u8(src) as i32;
        m.mem.copy(dst, variants.wrapping_add(k.wrapping_mul(stride)), varlen as u32 as usize);
    }
    Ok(())
}

/// `scan_fenced(d, cur, field, usefence, &i)`
fn scan_fenced_at(m: &mut Machine, d: Ref, cur: i32, field: i32, usefence: i32) -> R<(i32, i32)> {
    let mark = m.mem.stack_mark();
    let ip = m.mem.stack_alloc(4);
    let r = scan_fenced(m, d, cur, field, usefence, ip)?;
    let i = m.mem.i32(ip);
    m.mem.stack_release(mark);
    Ok((r, i))
}

/// C: `src/delta/delta.c`, `vscanadvOverToken`.
pub fn vscanadvOverToken(m: &mut Machine, d: Ref, usefence: i32) -> R<i32> {
    let v = vars_of(m, d);
    let mut cur = m.mem.i32(v + vars::SCAN_PTR);
    let field = m.mem.u8(v + vars::SCAN_FIELD) as i32;
    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if cur == 0 {
            return Ok(0);
        }

        let (fenced, i) = scan_fenced_at(m, d, cur, field, usefence)?;
        if fenced != 0 {
            return Ok(0);
        }

        let next = scan_step(m, d, cur, field)?;
        if next == 0 {
            return Ok(0);
        }

        m.mem.set_i32(v + vars::SCAN_PTR, next);
        m.mem.set_u8(v + vars::SCAN_HELD, 0);
        clear_marks_from(m, d, i);

        if (rd(m, next) & 2) != 0 {
            cur = next;
            continue;
        }

        if m.mem.u8(v + vars::SCAN_REV) != 0 {
            let x = rd(m, next.wrapping_add(4)) & !3;
            m.mem.set_i32(v + vars::SCAN_PTR, x);
        } else {
            let x = rd(m, next) & !3;
            m.mem.set_i32(v + vars::SCAN_PTR, x);
        }
        return Ok(1);
    }
}

/// C: `src/delta/delta.c`, `vscanadvUptoTokenOrMarker`.
pub fn vscanadvUptoTokenOrMarker(m: &mut Machine, d: Ref, target: i32, usefence: i32) -> R<i32> {
    let v = vars_of(m, d);
    let mut cur = m.mem.i32(v + vars::SCAN_PTR);
    let field = m.mem.u8(v + vars::SCAN_FIELD) as i32;
    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if cur == 0 {
            return Ok(0);
        }

        let (fenced, i) = scan_fenced_at(m, d, cur, field, usefence)?;
        if fenced != 0 {
            return Ok(0);
        }

        let next = scan_step(m, d, cur, field)?;
        if next == 0 {
            return Ok(0);
        }
        if (rd(m, next) & 2) == 0 {
            return Ok(1);
        }

        cur = next;
        m.mem.set_i32(v + vars::SCAN_PTR, next);
        m.mem.set_u8(v + vars::SCAN_HELD, 0);
        clear_marks_from(m, d, i);

        if next == target {
            return Ok(1);
        }
    }
}

/// C: `src/delta/delta.c`, `seqscan`.
pub fn seqscan(m: &mut Machine, d: Ref, c: Ref) -> R<()> {
    let base = fence_base(m, d);
    let back = m.mem.i8(c + seqctl::KIND) == 1;
    let mut t = m.mem.i32(c + seqctl::START);
    let mut fields = [0u8; 104];
    let mut n: u8 = 0;
    let mut w = EVV_WALK_MAX;

    let start = m.mem.i32(c + seqctl::START);
    m.mem.set_i32(c + seqctl::CUR, start);

    let peer = if back { rd(m, t.wrapping_add(4)) & !3 } else { rd(m, t.wrapping_add(base.wrapping_mul(4)).wrapping_sub(8)) & !3 };

    let mut i: u8 = 0;
    while i < m.mem.u8(d + state::NSTMTS) {
        if (rd(m, peer.wrapping_add(base.wrapping_add(i as i32).wrapping_mul(4))) & 1) != 0 {
            fields[n as usize] = i;
            n = n.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }

    loop {
        EVV_WALKED(m, d, &mut w)?;

        for &fi in &fields[..n as usize] {
            if (rd(m, t.wrapping_add(base.wrapping_add(fi as i32).wrapping_mul(4))) & 1) != 0 {
                return Ok(());
            }
        }

        if ONESTM(m, t)? == 0 || ALLNSQ(m, t)? == 0 {
            m.mem.set_i32(c + seqctl::FLAG, 1);
        }

        m.mem.set_i32(c + seqctl::CUR, t);

        if back {
            t = rd(m, t.wrapping_add(base.wrapping_mul(4)).wrapping_sub(8)) & !3;
        } else {
            t = rd(m, t.wrapping_add(4)) & !3;
        }
    }
}

/// C: `src/delta/delta.c`, `advance_tok`.
pub fn advance_tok(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(if vscanadvOverToken(m, d, 1)? != 0 { 0 } else { 1 })
}

/// C: `src/delta/delta.c`, `advanc`.
pub fn advanc(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(if vscanadv(m, d, 0, 1)? != 0 { 0 } else { 1 })
}

/// C: `src/delta/delta.c`, `forall_cont_from`.
pub fn forall_cont_from(m: &mut Machine, d: Ref, tag: i16, loop_: i16, unused: i32, dst: Ref, src: Ref) -> R<i32> {
    let _ = unused;
    let mark = m.mem.stack_mark();
    let dv = m.mem.stack_alloc(operand::SIZE as usize);
    let sv = m.mem.stack_alloc(operand::SIZE as usize);

    if m.mem.i8(vars_of(m, d) + vars::TESTING) != 0 {
        save_var(m, d, dst)?;
    }

    vinitloc_new(m, d, dv, dst)?;
    vinitloc_new(m, d, sv, src)?;
    vassign(m, d, dv, sv)?;

    let v = vars_of(m, d);
    m.mem.set_i32(v + vars::LOOP_TAG, loop_ as i32);
    m.mem.set_i32(v + vars::TEST_TAG, tag as i32);
    clearDeltaStackBack(m, d)?;
    let s = stack_of(m, d);
    m.mem.set_i32(s + stack::UNKNOWN_9C, 0);

    reset_field(m, dst)?;
    reset_field(m, src)?;
    m.mem.stack_release(mark);
    Ok(2)
}

/// C: `src/delta/delta.c`, `for_cont_from`.
pub fn for_cont_from(m: &mut Machine, d: Ref, tag: i16, loop_: i16, unused: i32, dst: Ref, src: Ref) -> R<i32> {
    forall_cont_from(m, d, tag, loop_, unused, dst, src)
}

/// C: `src/delta/delta.c`, `push_ca_and_scan`.
pub fn push_ca_and_scan(m: &mut Machine, d: Ref, tag: i16) -> R<()> {
    let s = stack_of(m, d);

    let need = m.mem.i32(s + stack::CA_SIZE).wrapping_add(m.mem.i32(s + stack::SIZE_B0));
    bs_room(m, d, s, need)?;

    let ca_size = m.mem.i32(s + stack::CA_SIZE);
    let top = m.mem.i32(s + stack::TOP).wrapping_sub(ca_size);
    m.mem.set_i32(s + stack::TOP, top);
    let ca = top;
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_sub(ca_size);
    m.mem.set_i32(s + stack::LIMIT, limit);
    m.mem.set_u8(ca, 3);
    m.mem.set_i32(ca + 4, tag as i32);

    let size_b0 = m.mem.i32(s + stack::SIZE_B0);
    let top = m.mem.i32(s + stack::TOP).wrapping_sub(size_b0);
    m.mem.set_i32(s + stack::TOP, top);
    let save = top;
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_sub(size_b0);
    m.mem.set_i32(s + stack::LIMIT, limit);
    m.mem.set_u8(save, 1);
    let v = vars_of(m, d);
    m.mem.copy(save + 4, v + vars::SCAN_PTR, 8);
    Ok(())
}

/// C: `src/delta/delta.c`, `savescptr`.
pub fn savescptr(m: &mut Machine, d: Ref, tag: i16, v: Ref) -> R<()> {
    if m.mem.i8(vars_of(m, d) + vars::TESTING) != 0 {
        save_var(m, d, v)?;
    }

    let sp = m.mem.i32(vars_of(m, d) + vars::SCAN_PTR);
    m.mem.set_i32(v + loc::VALUE, sp);
    push_ca_and_scan(m, d, tag)
}

/// C: `src/delta/delta.c`, `get_parm`.
pub fn get_parm(m: &mut Machine, d: Ref, out: Ref, loc: Ref, kind: i16) -> R<i32> {
    let mut err: i32 = 0;
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    m.mem.set_i16(out + loc::KIND, kind);

    match m.mem.i16(out + loc::KIND) {
        DK_SYNC => {
            let x = m.mem.i32(loc + loc::VALUE);
            m.mem.set_i32(out + loc::VALUE, x);
            if push_ptr(m, d, out)? == 0 {
                err = 1;
            }
        }

        DK_LONG => {
            let lk = m.mem.i16(loc + loc::KIND);
            if lk == DK_LONG {
                let x = m.mem.i32(loc + loc::VALUE);
                m.mem.set_i32(out + loc::VALUE, x);
            } else if lk == DK_SHORT2 {
                let x = m.mem.i16(loc + loc::FIELD) as i32;
                m.mem.set_i32(out + loc::VALUE, x);
            } else if lk == DK_FIXED {
                let x = delta_fixed_int(m.mem.i32(loc + loc::VALUE));
                m.mem.set_i32(out + loc::VALUE, x);
            } else if lk >= 0 {
                vinitloc_new(m, d, v, loc)?;
                let p = m.mem.i32(v + operand::PTR);
                let x = m.mem.i16(p) as i32;
                m.mem.set_i32(out + loc::VALUE, x);
                reset_field(m, loc)?;
            } else {
                err = 1;
            }
        }

        DK_FIXED => {
            let lk = m.mem.i16(loc + loc::KIND);
            if lk == DK_FIXED {
                let x = m.mem.i32(loc + loc::VALUE);
                m.mem.set_i32(out + loc::VALUE, x);
            } else if lk == DK_SHORT2 {
                let x = delta_int_fixed(m.mem.i16(loc + loc::FIELD) as i32);
                m.mem.set_i32(out + loc::VALUE, x);
            } else if lk == DK_LONG {
                let x = delta_int_fixed(m.mem.i32(loc + loc::VALUE));
                m.mem.set_i32(out + loc::VALUE, x);
            } else if lk >= 0 {
                vinitloc_new(m, d, v, loc)?;
                let p = m.mem.i32(v + operand::PTR);
                let x = delta_int_fixed(m.mem.i16(p) as i32);
                m.mem.set_i32(out + loc::VALUE, x);
                reset_field(m, loc)?;
            } else {
                err = 1;
            }
        }

        DK_SHORT2 => {
            let lk = m.mem.i16(loc + loc::KIND);
            if lk == DK_LONG {
                let x = m.mem.i32(loc + loc::VALUE) as i16;
                m.mem.set_i16(out + loc::FIELD, x);
            } else if lk == DK_SHORT2 {
                let x = m.mem.i16(loc + loc::FIELD);
                m.mem.set_i16(out + loc::FIELD, x);
            } else if lk == DK_FIXED {
                let x = delta_fixed_int(m.mem.i32(loc + loc::VALUE)) as i16;
                m.mem.set_i16(out + loc::FIELD, x);
            } else if lk >= 0 {
                vinitloc_new(m, d, v, loc)?;
                let p = m.mem.i32(v + operand::PTR);
                let x = m.mem.i16(p);
                m.mem.set_i16(out + loc::FIELD, x);
                reset_field(m, loc)?;
            } else {
                err = 1;
            }
        }

        _ => {
            err = 1;
        }
    }

    m.mem.stack_release(mark);
    Ok(err)
}

/// C: `src/delta/delta.c`, `test_synch`.
pub fn test_synch(m: &mut Machine, d: Ref, tag: i16, n: u8, list: Ref) -> R<i32> {
    let v = vars_of(m, d);
    let mut ok: i32 = 0;
    let mut i: i32;

    let mut w = EVV_WALK_MAX;

    while ok == 0 {
        EVV_WALKED(m, d, &mut w)?;
        ok = 1;
        i = 0;
        while i < n as i32 && ok != 0 {
            let sp = m.mem.i32(v + vars::SCAN_PTR);
            let fb = m.mem.i32(v + vars::FENCE_BASE);
            let li = m.mem.u8(list.wrapping_add(i)) as i32;
            if (rd(m, sp.wrapping_add(fb.wrapping_add(li).wrapping_mul(4))) & 1) != 0 {
                i += 1;
                continue;
            }

            ok = 0;
            if vscanadv(m, d, 0, 1)? == 0 {
                return Ok(1);
            }
            i += 1;
        }
    }

    push_ca_and_scan(m, d, tag)?;

    i = 0;
    while i < n as i32 {
        let li = m.mem.u8(list.wrapping_add(i)) as i32;
        let index = m.mem.i32(d + state::FENCE_INDEX);
        let k = m.mem.u8(index.wrapping_add(li)) as i32;
        let marks = m.mem.i32(d + state::FENCE_MARKS);
        m.mem.set_u8(marks.wrapping_add(k), 1);
        i += 1;
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `scan_peek`.
pub fn scan_peek(m: &mut Machine, d: Ref) -> R<i32> {
    let v = vars_of(m, d);
    let sp = m.mem.i32(v + vars::SCAN_PTR);
    let sf = m.mem.u8(v + vars::SCAN_FIELD) as i32;

    if m.mem.u8(v + vars::SCAN_REV) != 0 {
        let fb = m.mem.i32(v + vars::FENCE_BASE);
        return Ok(rd(m, sp.wrapping_add(fb.wrapping_add(sf).wrapping_mul(4))) & !3);
    }
    Ok(rd(m, sp.wrapping_add(0xc).wrapping_add(sf.wrapping_mul(4))) & !3)
}

fn decode16(p0: u8, p1: u8) -> i16 {
    let x = ((((p0 & 0x7f) as i32) << 8) | p1 as i32) as i16;
    if (p0 & 0x80) != 0 {
        x.wrapping_neg()
    } else {
        x
    }
}

fn decode32(p0: u8, p1: u8, p2: u8, p3: u8) -> i32 {
    let x = ((((p0 & 0x7f) as u32) << 24) | ((p1 as u32) << 16) | ((p2 as u32) << 8) | p3 as u32) as i32;
    if (p0 & 0x80) != 0 {
        x.wrapping_neg()
    } else {
        x
    }
}

/// `e->get[0](TFLDS(node))`
fn first_field_of(m: &mut Machine, e: Ref, node: i32) -> R<Ref> {
    let rec = TFLDS(m, node)?;
    stmt_get(m, e, 0, rec)
}

fn compare_differs(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<bool> {
    vcompare(m, d, a, b)?;
    Ok(m.mem.i8(vars_of(m, d) + vars::COMPARED_EQUAL) != 0)
}

/// C: `src/delta/delta.c`, `test_string_i`.
pub fn test_string_i(m: &mut Machine, d: Ref, st: u8, n: u8, str: Ref) -> R<i32> {
    let e = stmt_at(m, st as i32)?;
    let mut p = str;
    let end = str.wrapping_add(n as i32);
    let mark = m.mem.stack_mark();
    let want = m.mem.stack_alloc(2);
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    let f0 = field_at(m, e, 0);
    m.mem.set_i32(a + operand::PTR, want);
    m.mem.set_i16(a + operand::KIND, DK_SHORT2);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(a + operand::FLAG, fl);
    let k = m.mem.i16(f0 + fielddesc::KIND);
    m.mem.set_i16(b + operand::KIND, k);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(b + operand::FLAG, fl);

    while p < end {
        let node = scan_peek(m, d)?;

        if node == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }

        if (rd(m, node) & 2) == 0 {
            let x = decode16(m.mem.u8(p), m.mem.u8(p + 1));
            m.mem.set_i16(want, x);
            p += 2;

            let bp = first_field_of(m, e, node)?;
            m.mem.set_i32(b + operand::PTR, bp);
            if compare_differs(m, d, a, b)? {
                m.mem.stack_release(mark);
                return Ok(1);
            }
        }

        if vscanadv(m, d, 1, 1)? == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `test_string_s`.
pub fn test_string_s(m: &mut Machine, d: Ref, st: u8, n: u8, str: Ref) -> R<i32> {
    let e = stmt_at(m, st as i32)?;
    let mut p = str;
    let end = str.wrapping_add(n as i32);
    let f0 = field_at(m, e, 0);

    if m.mem.i16(f0 + fielddesc::KIND) == DK_UBYTE {
        while p < end {
            let node = scan_peek(m, d)?;

            if node == 0 {
                return Ok(1);
            }

            if (rd(m, node) & 2) == 0 {
                let q = first_field_of(m, e, node)?;
                if m.mem.u8(q) != m.mem.u8(p) {
                    return Ok(1);
                }
                p += 1;
            }

            if vscanadv(m, d, 1, 1)? == 0 {
                return Ok(1);
            }
        }

        return Ok(0);
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    m.mem.set_i16(a + operand::KIND, DK_UBYTE);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(a + operand::FLAG, fl);
    let k = m.mem.i16(f0 + fielddesc::KIND);
    m.mem.set_i16(b + operand::KIND, k);
    let fl = m.mem.i8(a + operand::FLAG);
    m.mem.set_i8(b + operand::FLAG, fl);

    while p < end {
        let node = scan_peek(m, d)?;

        if node == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }

        if (rd(m, node) & 2) == 0 {
            m.mem.set_i32(a + operand::PTR, p);
            p += 1;

            let bp = first_field_of(m, e, node)?;
            m.mem.set_i32(b + operand::PTR, bp);
            if compare_differs(m, d, a, b)? {
                m.mem.stack_release(mark);
                return Ok(1);
            }
        }

        if vscanadv(m, d, 1, 1)? == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `test_string_l`.
pub fn test_string_l(m: &mut Machine, d: Ref, st: u8, n: u8, str: Ref) -> R<i32> {
    let e = stmt_at(m, st as i32)?;
    let mut p = str;
    let end = str.wrapping_add(n as i32);
    let mark = m.mem.stack_mark();
    let value = m.mem.stack_alloc(2);
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    let f0 = field_at(m, e, 0);
    m.mem.set_i16(a + operand::KIND, DK_SHORT);
    m.mem.set_i32(a + operand::PTR, value);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(a + operand::FLAG, fl);
    let k = m.mem.i16(f0 + fielddesc::KIND);
    m.mem.set_i16(b + operand::KIND, k);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(b + operand::FLAG, fl);

    while p < end {
        let node = scan_peek(m, d)?;

        if node == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }

        if (rd(m, node) & 2) == 0 {
            let x = decode16(m.mem.u8(p), m.mem.u8(p + 1));
            m.mem.set_i16(value, x);
            p += 2;

            let bp = first_field_of(m, e, node)?;
            m.mem.set_i32(b + operand::PTR, bp);
            if compare_differs(m, d, a, b)? {
                m.mem.stack_release(mark);
                return Ok(1);
            }
        }

        if vscanadv(m, d, 1, 1)? == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `test_string_lng`.
pub fn test_string_lng(m: &mut Machine, d: Ref, st: u8, n: u8, str: Ref) -> R<i32> {
    let e = stmt_at(m, st as i32)?;
    let mut p = str;
    let end = str.wrapping_add(n as i32);
    let mark = m.mem.stack_mark();
    let value = m.mem.stack_alloc(4);
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    let f0 = field_at(m, e, 0);
    m.mem.set_i16(a + operand::KIND, DK_LONG);
    m.mem.set_i32(a + operand::PTR, value);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(a + operand::FLAG, fl);
    let k = m.mem.i16(f0 + fielddesc::KIND);
    m.mem.set_i16(b + operand::KIND, k);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(b + operand::FLAG, fl);

    while p < end {
        let node = scan_peek(m, d)?;

        if node == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }

        if (rd(m, node) & 2) == 0 {
            let x = decode32(m.mem.u8(p), m.mem.u8(p + 1), m.mem.u8(p + 2), m.mem.u8(p + 3));
            m.mem.set_i32(value, x);
            p += 4;

            let bp = first_field_of(m, e, node)?;
            m.mem.set_i32(b + operand::PTR, bp);
            if compare_differs(m, d, a, b)? {
                m.mem.stack_release(mark);
                return Ok(1);
            }
        }

        if vscanadv(m, d, 1, 1)? == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `test_string`.
pub fn test_string(m: &mut Machine, d: Ref, st: u8, n: u8, str: Ref) -> R<i32> {
    let e = stmt_at(m, st as i32)?;
    let mut p = str;
    let end = str.wrapping_add(n as i32);

    if n == 0 {
        return Ok(if vscanadvOverToken(m, d, 1)? != 0 { 0 } else { 1 });
    }

    let mark = m.mem.stack_mark();
    let v16 = m.mem.stack_alloc(2);
    let v32 = m.mem.stack_alloc(4);
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    let marker = m.mem.u8(p) as i32;
    p += 1;

    m.mem.set_i32(a + operand::PTR, 0);
    m.mem.set_i16(a + operand::KIND, 0);
    match marker {
        199 => m.mem.set_i16(a + operand::KIND, DK_UBYTE),
        200 => {
            m.mem.set_i16(a + operand::KIND, DK_SHORT);
            m.mem.set_i32(a + operand::PTR, v16);
        }
        201 => {
            m.mem.set_i16(a + operand::KIND, DK_LONG);
            m.mem.set_i32(a + operand::PTR, v32);
        }
        202 => {
            m.mem.set_i16(a + operand::KIND, DK_SHORT2);
            m.mem.set_i32(a + operand::PTR, v16);
        }
        _ => {}
    }
    let f0 = field_at(m, e, 0);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(a + operand::FLAG, fl);
    let k = m.mem.i16(f0 + fielddesc::KIND);
    m.mem.set_i16(b + operand::KIND, k);
    let fl = m.mem.i8(f0 + fielddesc::FLAG);
    m.mem.set_i8(b + operand::FLAG, fl);

    while p < end {
        let node = scan_peek(m, d)?;

        if node == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }

        if (rd(m, node) & 2) == 0 {
            match marker {
                199 => {
                    m.mem.set_i32(a + operand::PTR, p);
                    p += 1;
                }
                200 | 201 => {
                    let x = decode32(m.mem.u8(p), m.mem.u8(p + 1), m.mem.u8(p + 2), m.mem.u8(p + 3));
                    m.mem.set_i32(v32, x);
                    p += 4;
                }
                202 => {
                    let x = decode16(m.mem.u8(p), m.mem.u8(p + 1));
                    m.mem.set_i16(v16, x);
                    p += 2;
                }
                _ => {}
            }

            let bp = first_field_of(m, e, node)?;
            m.mem.set_i32(b + operand::PTR, bp);
            if compare_differs(m, d, a, b)? {
                m.mem.stack_release(mark);
                return Ok(1);
            }
        }

        if vscanadv(m, d, 1, 1)? == 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// `*clink(d, p)`
fn clink_rd(m: &mut Machine, d: Ref, p: i32) -> R<i32> {
    let at = clink(m, d, p)?;
    Ok(m.mem.i32(at))
}

/// `*clink(d, p) = x`
fn clink_wr(m: &mut Machine, d: Ref, p: i32, x: i32) -> R<()> {
    let at = clink(m, d, p)?;
    m.mem.set_i32(at, x);
    Ok(())
}

/// C: `src/delta/delta.c`, `ctxlook`.
pub fn ctxlook(m: &mut Machine, d: Ref, t: i32, f: u8, right: i32) -> R<i32> {
    let base = fence_base(m, d);
    let mut first = t;
    let mut anchor = t;
    let mut cur = t;
    let mut marked: i32 = 0;
    let mut depth: i32 = 1;
    let mut next: i32;
    let mut result: i32;

    let mut w1 = EVV_WALK_MAX;

    while depth > 0 {
        let mut w0 = EVV_WALK_MAX;

        EVV_WALKED(m, d, &mut w1)?;

        while cur != 0 && (rd(m, cur.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4))) & 1) != 0 {
            EVV_WALKED(m, d, &mut w0)?;
            marked = cur;
            cur = clink_rd(m, d, cur)? & !3;
        }

        if cur == 0 {
            break;
        }

        let mut i: u8 = 0;
        while i < m.mem.u8(d + state::NSTMTS) {
            if (rd(m, cur.wrapping_add(base.wrapping_add(i as i32).wrapping_mul(4))) & 1) == 0 {
                i = i.wrapping_add(1);
                continue;
            }

            let sync = if right != 0 { VLSYNC(m, cur, i as i8)? } else { VRSYNC(m, d, cur, i as i8)? };

            if sync == 0 || (clink_rd(m, d, sync)? & !3) != 0 || sync == anchor {
                i = i.wrapping_add(1);
                continue;
            }

            let x = clink_rd(m, d, anchor)?;
            clink_wr(m, d, anchor, (x & 3) | sync)?;
            anchor = sync;
            depth += 1;
            i = i.wrapping_add(1);
        }

        next = clink_rd(m, d, cur)? & !3;
        let x = clink_rd(m, d, cur)?;
        clink_wr(m, d, cur, x & 3)?;

        if marked != 0 {
            let x = clink_rd(m, d, marked)?;
            clink_wr(m, d, marked, (x & 3) | next)?;
        } else {
            first = next;
        }

        cur = next;
        depth -= 1;
    }

    let s = stack_of(m, d);
    let limit = if right != 0 { m.mem.i32(s + stack::SPINE_R) } else { m.mem.i32(s + stack::SPINE_L) };
    result = 0;

    let mut w2 = EVV_WALK_MAX;

    while depth > 1 {
        let mut w3 = EVV_WALK_MAX;

        EVV_WALKED(m, d, &mut w2)?;
        cur = first;

        while cur != 0 {
            let n = cur;

            EVV_WALKED(m, d, &mut w3)?;

            next = clink_rd(m, d, cur)? & !3;

            let f8 = m.mem.i32(n + node::FLAGS8);
            if (f8 & 1) != 0 {
                cur = next;
                continue;
            }

            let nx = f8 & !3;
            let from = if nx != 0 { nx } else { cur };

            let sync = if right != 0 { VRSYNC(m, d, from, f as i8)? } else { VLSYNC(m, from, f as i8)? };

            if sync == limit {
                depth = 1;
                result = cur;
                break;
            }

            if (clink_rd(m, d, sync)? & !3) != 0 || sync == anchor {
                let f8 = m.mem.i32(n + node::FLAGS8);
                m.mem.set_i32(n + node::FLAGS8, f8 | 1);
                depth -= 1;
            } else {
                let f8 = m.mem.i32(n + node::FLAGS8);
                m.mem.set_i32(n + node::FLAGS8, (f8 & 3) | sync);
            }

            cur = next;
        }
    }

    cur = first;
    let mut w4 = EVV_WALK_MAX;

    while cur != 0 {
        let n = cur;

        EVV_WALKED(m, d, &mut w4)?;

        if result == 0 && (m.mem.i32(n + node::FLAGS8) & 1) == 0 {
            result = cur;
        }

        next = clink_rd(m, d, cur)? & !3;

        let x = clink_rd(m, d, cur)?;
        clink_wr(m, d, cur, x & 3)?;
        let f8 = m.mem.i32(n + node::FLAGS8);
        m.mem.set_i32(n + node::FLAGS8, f8 & 3);
        let f8 = m.mem.i32(n + node::FLAGS8);
        m.mem.set_i32(n + node::FLAGS8, f8 & !1);
        let x = clink_rd(m, d, cur)?;
        clink_wr(m, d, cur, x & !1)?;

        cur = next;
    }

    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sixteen_bit_codes_decode_sign_first() {
        assert_eq!(decode16(0x00, 0x05), 5);
        assert_eq!(decode16(0x80, 0x05), -5);
        assert_eq!(decode16(0x7f, 0xff), 0x7fff);
        assert_eq!(decode16(0x81, 0x00), -256);
    }

    #[test]
    fn thirty_two_bit_codes_decode_sign_first() {
        assert_eq!(decode32(0, 0, 1, 0), 256);
        assert_eq!(decode32(0x80, 0, 0, 7), -7);
        assert_eq!(decode32(0x7f, 0xff, 0xff, 0xff), i32::MAX);
    }

    #[test]
    fn spine_links_keep_their_tag_bits() {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let v = m.mem.alloc(vars::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_i32(v + vars::FENCE_BASE, 11);
        let a = m.mem.alloc(64);
        let b = m.mem.alloc(64);
        let n = m.mem.alloc(64);
        m.mem.set_i32(a + node::LINK, b | 1);
        m.mem.set_i32(b + 36, a | 2);
        m.mem.set_i32(n + node::LINK, 3);
        m.mem.set_i32(n + 36, 3);

        INSSPINEL(&mut m, d, n, a).unwrap();
        assert_eq!(m.mem.i32(a + node::LINK), n | 1);
        assert_eq!(m.mem.i32(n + node::LINK), b | 3);
        assert_eq!(m.mem.i32(n + 36), a | 3);
        assert_eq!(m.mem.i32(b + 36), n | 2);
        assert_eq!(m.g.spine_changed, 1);

        DELSPINE(&mut m, d, n).unwrap();
        assert_eq!(m.mem.i32(a + node::LINK), b | 1);
        assert_eq!(m.mem.i32(b + 36), a | 2);
        assert_eq!(m.g.spine_changed, 2);
    }

    #[test]
    fn a_compiled_location_becomes_an_operand() {
        let mut m = Machine::new();
        let l = m.mem.alloc(8);
        let out = m.mem.alloc(8);
        m.mem.set_i16(l + loc::KIND, DK_SHORT2);
        vinitloc_new(&mut m, 0, out, l).unwrap();
        assert_eq!(m.mem.i32(out + operand::PTR), l + 2);
        assert_eq!(m.mem.i16(out + operand::KIND), DK_SHORT2);

        m.mem.set_i16(l + loc::KIND, 3);
        m.mem.set_i16(l + loc::FIELD, -1);
        vinitloc_new(&mut m, 0, out, l).unwrap();
        assert_eq!(m.mem.i32(out + operand::PTR), l + 4);
        assert_eq!(m.mem.i16(out + operand::KIND), 3);
    }

    #[test]
    fn assignment_carries_unset_across_kinds() {
        let mut m = Machine::new();
        let cells = m.mem.alloc(16);
        let dst = m.mem.alloc(8);
        let src = m.mem.alloc(8);
        m.mem.set_i32(dst + operand::PTR, cells);
        m.mem.set_i32(src + operand::PTR, cells + 8);

        m.mem.set_i16(dst + operand::KIND, DK_LONG);
        m.mem.set_i16(src + operand::KIND, DK_FIXED);
        m.mem.set_i32(cells + 8, DELTA_FIXED_UNSET);
        vassign(&mut m, 0, dst, src).unwrap();
        assert_eq!(m.mem.u32(cells), 0x8000_0001);
        m.mem.set_i32(cells + 8, -25_000);
        vassign(&mut m, 0, dst, src).unwrap();
        assert_eq!(m.mem.i32(cells), -2);

        m.mem.set_i16(dst + operand::KIND, DK_FIXED);
        m.mem.set_i16(src + operand::KIND, DK_SHORT2);
        m.mem.set_u16(cells + 8, 0x8001);
        vassign(&mut m, 0, dst, src).unwrap();
        assert_eq!(m.mem.i32(cells), DELTA_FIXED_UNSET);
        m.mem.set_i16(cells + 8, -3);
        vassign(&mut m, 0, dst, src).unwrap();
        assert_eq!(m.mem.i32(cells), -30_000);
    }
}
