//! Translated from `src/delta/delta.c`.

use crate::bridge::layout::eloqc;
use crate::bridge::{ins_tokens, vmerge};
use crate::delta::layout::{
    fielddesc, node, operand, owner, seqctl, stack, state, stmt, tpos, vars, DK_LONG, DK_SHORT, DK_SHORT2, DK_SYNC, DK_UBYTE, EVV_WALK_MAX,
};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `EVV_AT(delta_vars *, d->vars)`
fn vars_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::VARS)
}

/// `EVV_AT(delta_stack *, d->stack)`
fn stack_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `EVV_AT(delta_vars *, d->vars)->fence_base`
fn fence_base(m: &Machine, d: Ref) -> i32 {
    m.mem.i32(vars_of(m, d) + vars::FENCE_BASE)
}

/// `EVV_AT(delta_owner *, d->owner)->changed = 1;`
fn set_changed(m: &mut Machine, d: Ref) {
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);
}

/// `&vstmtbl[f]`
fn stmt_entry(m: &mut Machine, f: i32) -> R<Ref> {
    Ok(vstmtbl(m)?.wrapping_add(f.wrapping_mul(stmt::SIZE)))
}

/// `e->fields[i].flag`
fn field_flag(m: &Machine, e: Ref, i: i32) -> i8 {
    let fields = m.mem.i32(e + stmt::FIELDS);
    m.mem.i8(fields + i * fielddesc::SIZE + fielddesc::FLAG)
}

/// `e->fields[i].kind`
fn field_kind(m: &Machine, e: Ref, i: i32) -> i16 {
    let fields = m.mem.i32(e + stmt::FIELDS);
    m.mem.i16(fields + i * fielddesc::SIZE + fielddesc::KIND)
}

/// `*EVV_AT(int32_t *, a) = (*EVV_AT(int32_t *, a) & 3) | v;`
fn relink_word(m: &mut Machine, a: Ref, v: i32) {
    let w = m.mem.i32(a);
    m.mem.set_i32(a, (w & 3) | v);
}

/// `d->lpta.node`
fn lpta_node(m: &Machine, d: Ref) -> i32 {
    m.mem.i32(d + state::LPTA + tpos::NODE)
}

/// `d->rpta.node`
fn rpta_node(m: &Machine, d: Ref) -> i32 {
    m.mem.i32(d + state::RPTA + tpos::NODE)
}

/// C: `src/delta/delta.c`, `vseqbad`.
pub fn vseqbad(m: &mut Machine, w: Ref, x: Ref, y: Ref, what: Ref) -> R<Ref> {
    let _ = (w, x, y);
    Ok(match m.mem.i8(what) as u8 {
        b'p' => m.lit(b"projection"),
        b'i' => m.lit(b"insertion"),
        b'd' => m.lit(b"deletion"),
        _ => m.lit(b"???"),
    })
}

/// C: `src/delta/delta.c`, `cacheDeletedDeltaObject`.
pub fn cacheDeletedDeltaObject(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    free_heap(m, d, p)
}

/// C: `src/delta/delta.c`, `compare_ptas`.
pub fn compare_ptas(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((vcomp_pta(m, d, d + state::LPTA, d + state::RPTA)? != 0) as i32)
}

/// C: `src/delta/delta.c`, `delsync`.
pub fn delsync(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    cacheDeletedDeltaObject(m, d, p)
}

/// C: `src/delta/delta.c`, `mashtoks`.
pub fn mashtoks(m: &mut Machine, d: Ref, f: u8, t: i32) -> R<i32> {
    let f = f as i32;
    let base = fence_base(m, d);
    let l = m.mem.i32(t + 0xc + f * 4) & !3;
    let r = m.mem.i32(t + (base + f) * 4) & !3;
    let e = stmt_entry(m, f)?;

    if (l != 0 && (m.mem.i32(l) & 2) != 0) || (r != 0 && (m.mem.i32(r) & 2) != 0) {
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    let kind = STMTYP(m, f as i8)?;
    m.mem.set_i16(b + operand::KIND, kind);
    m.mem.set_i16(a + operand::KIND, kind);
    let flag = field_flag(m, e, 0);
    m.mem.set_i8(b + operand::FLAG, flag);
    m.mem.set_i8(a + operand::FLAG, flag);

    let pl = TFLDS(m, l)?;
    let pa = stmt_get(m, e, 0, pl)?;
    m.mem.set_i32(a + operand::PTR, pa);
    let pr = TFLDS(m, r)?;
    let pb = stmt_get(m, e, 0, pr)?;
    m.mem.set_i32(b + operand::PTR, pb);

    if m.mem.u8(e + stmt::WALKABLE) == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    vadd(m, d, b, a)?;
    let pa = m.mem.i32(a + operand::PTR);
    let pb = m.mem.i32(b + operand::PTR);
    vinitflds(m, d, f as u8, pa, pb)?;

    set_changed(m, d);

    let nx = m.mem.i32(r + 4) & !3;

    relink_word(m, t + (base + f) * 4, nx);
    relink_word(m, nx + 0xc + f * 4, t);

    cacheDeletedDeltaObject(m, d, r)?;
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/delta/delta.c`, `vchkseqbad`.
pub fn vchkseqbad(m: &mut Machine, d: Ref, t: i32, f: u8, what: Ref) -> R<i32> {
    let mut present: i32 = 0;
    let mut marked: i32 = 0;

    if ONESTM(m, t)? == 0 && ALLNSQ(m, t)? == 0 {
        vseqbad(m, d, t, f as i32, what)?;
        return Ok(0);
    }

    let mut i: u8 = 0;
    while i < m.mem.u8(d + state::NSTMTS) {
        let base = fence_base(m, d);
        if (m.mem.i32(t + (base + i as i32) * 4) & 1) == 0 {
            i = i.wrapping_add(1);
            continue;
        }

        present += 1;
        let marks = m.mem.i32(vars_of(m, d) + vars::NSQ_MARKS);
        if m.mem.i8(marks + i as i32) != 0 {
            marked += 1;
        }
        i = i.wrapping_add(1);
    }

    if marked < present && present > 1 {
        vseqbad(m, d, t, f as i32, what)?;
        return Ok(0);
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `vins_sync`.
pub fn vins_sync(m: &mut Machine, d: Ref, f: u8, l: i32, r: i32) -> R<Ref> {
    let fi = f as i32;
    let v = vars_of(m, d);
    let base = m.mem.i32(v + vars::FENCE_BASE);
    let s = alloc_sync(m, d)?;

    if s == 0 {
        return Ok(0);
    }

    let sv = s;

    let a = sv + (base + fi) * 4;
    let w = m.mem.i32(a);
    m.mem.set_i32(a, w | 1);

    let marks = m.mem.i32(v + vars::NSQ_MARKS);
    if m.mem.i8(marks + fi) != 0 {
        SETALLNSQ(m, s)?;
    }

    set_changed(m, d);

    let left;
    if l != 0 && (m.mem.i32(l) & 2) != 0 {
        left = l;
        relink_word(m, left + (base + fi) * 4, sv);
    } else {
        left = m.mem.i32(l) & !3;
        m.mem.set_i32(l + node::LINK, sv);
    }

    relink_word(m, sv + 0xc + fi * 4, l);

    let right;
    if r != 0 && (m.mem.i32(r) & 2) != 0 {
        right = r;
        relink_word(m, right + 0xc + fi * 4, sv);
    } else {
        right = m.mem.i32(r + 4) & !3;
        m.mem.set_i32(r, sv);
    }

    relink_word(m, sv + (base + fi) * 4, r);

    if m.mem.i32(v + vars::RELINK) != 0 {
        let at = rlink(m, d, left)?;
        let mut p = m.mem.i32(at) & !3;

        if p != right {
            let mut nonseq = 0;

            let marks = m.mem.i32(v + vars::NSQ_MARKS);
            if m.mem.i8(marks + fi) != 0 {
                nonseq = 1;
            } else {
                let mut w1 = EVV_WALK_MAX;

                while p != right {
                    EVV_WALKED(m, d, &mut w1)?;

                    if ONESTM(m, p)? == 0 && ALLNSQ(m, p)? == 0 {
                        nonseq = 1;
                        break;
                    }
                    let at = rlink(m, d, p)?;
                    p = m.mem.i32(at) & !3;
                }
            }

            if nonseq != 0 {
                SETNONSEQ(m, s)?;
                if m.mem.i32(v + vars::CTX_BOTH) != 0 && ONESTM(m, s)? == 0 {
                    let what = m.lit(b"i5");
                    if vchkseqbad(m, d, sv, f, what)? == 0 {
                        return Ok(0);
                    }
                }
            } else {
                let at = rlink(m, d, left)?;
                p = m.mem.i32(at) & !3;
                let mut w2 = EVV_WALK_MAX;

                while p != right {
                    EVV_WALKED(m, d, &mut w2)?;
                    SETNONSEQ(m, p)?;
                    if m.mem.i32(v + vars::CTX_BOTH) != 0 && ONESTM(m, p)? == 0 {
                        let what = m.lit(b"i1");
                        if vchkseqbad(m, d, p, f, what)? == 0 {
                            return Ok(0);
                        }
                    }
                    let at = rlink(m, d, p)?;
                    p = m.mem.i32(at) & !3;
                }
            }
        }

        INSSPINER(m, d, s, left)?;
    }

    m.mem.set_i32(v + vars::UNKNOWN_1170, 0);
    Ok(s)
}

/// `CARRIES(node, fld)`
fn carries(m: &Machine, base: i32, n: i32, fld: i32) -> bool {
    (m.mem.i32(n + (base + fld) * 4) & 1) != 0
}

/// `&s->runs[k]`
fn run_at(s: Ref, k: i32) -> Ref {
    s + stack::RUNS + k * seqctl::SIZE
}

/// C: `src/delta/delta.c`, `chkdelnonseq`.
pub fn chkdelnonseq(m: &mut Machine, d: Ref, t: i32, f: u8) -> R<i32> {
    let s = stack_of(m, d);
    let v = vars_of(m, d);
    let base = m.mem.i32(v + vars::FENCE_BASE);
    let mut nboth: i32 = 0;
    let mut nleft: i32 = 0;
    let mut nright: i32 = 0;
    let mut wl = EVV_WALK_MAX;
    let mut wr = EVV_WALK_MAX;
    let mut wm = EVV_WALK_MAX;

    if m.mem.i32(v + vars::RELINK) == 0 {
        return Ok(1);
    }

    let mut l = m.mem.i32(t + node::LINK) & !3;
    while l != 0 && NONSEQ(m, l)? != 0 {
        EVV_WALKED(m, d, &mut wl)?;
        l = m.mem.i32(l + node::LINK) & !3;
    }

    let at = rlink(m, d, t)?;
    let mut r = m.mem.i32(at) & !3;
    while r != 0 && NONSEQ(m, r)? != 0 {
        EVV_WALKED(m, d, &mut wr)?;
        let at = rlink(m, d, r)?;
        r = m.mem.i32(at) & !3;
    }

    if l == 0 || r == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let fi = f as i32;
    let mut i = m.mem.u8(d + state::NSTMTS) as i32 - 1;
    while i >= fi {
        if carries(m, base, t, i) {
            if carries(m, base, l, i) {
                if nright != 0 {
                    return Ok(0);
                }
                if carries(m, base, r, i) {
                    return Ok(0);
                }
                nleft += 1;
            } else if nright == 0 && carries(m, base, r, i) {
                if nleft != 0 {
                    return Ok(0);
                }
                nright += 1;
            }
        } else if nboth == 0 && carries(m, base, l, i) && carries(m, base, r, i) {
            nboth += 1;
        }
        i -= 1;
    }

    i = 0;
    while i < fi {
        if carries(m, base, t, i) {
            if carries(m, base, l, i) {
                nleft += 1;
                if nright != 0 {
                    return Ok(0);
                }
                if carries(m, base, r, i) {
                    return Ok(0);
                }
            } else if nright == 0 {
                if carries(m, base, r, i) {
                    if nleft != 0 {
                        return Ok(0);
                    }
                    nright += 1;
                } else if nleft != 0 {
                    return Ok(0);
                }
            }
        } else if nboth == 0 && carries(m, base, l, i) && carries(m, base, r, i) {
            nboth += 1;
        }
        i += 1;
    }

    if nright != 0 && nleft != 0 {
        return Ok(0);
    }

    let r0 = run_at(s, 0);
    let r1 = run_at(s, 1);
    let r2 = run_at(s, 2);

    if nboth != 0 {
        m.mem.set_i8(r0 + seqctl::KIND, 0);
        m.mem.set_i32(r0 + seqctl::CUR, t);
        m.mem.set_i32(r0 + seqctl::START, t);
        let flag = ALLNSQ(m, t)? == 0 && ONESTM(m, t)? == 0;
        m.mem.set_i32(r0 + seqctl::FLAG, flag as i32);

        if nright != 0 {
            m.mem.set_i32(r1 + seqctl::START, l);
            m.mem.set_i8(r1 + seqctl::KIND, -1);
        } else if nleft != 0 {
            m.mem.set_i32(r1 + seqctl::START, r);
            m.mem.set_i8(r1 + seqctl::KIND, 1);
        } else {
            m.mem.set_i8(r1 + seqctl::KIND, 2);
        }
    } else if nright != 0 {
        m.mem.set_i32(r0 + seqctl::START, l);
        m.mem.set_i8(r0 + seqctl::KIND, -1);
        m.mem.set_i32(r1 + seqctl::START, t);
        m.mem.set_i8(r1 + seqctl::KIND, 1);
    } else if nleft != 0 {
        m.mem.set_i32(r0 + seqctl::START, r);
        m.mem.set_i8(r0 + seqctl::KIND, 1);
        m.mem.set_i32(r1 + seqctl::START, t);
        m.mem.set_i8(r1 + seqctl::KIND, -1);
    } else {
        return Ok(0);
    }

    if m.mem.i8(r0 + seqctl::KIND) != 0 {
        seqscan(m, d, r0)?;
    }

    let mut kind = m.mem.i8(r1 + seqctl::KIND) as i32;

    if kind == -1 || kind == 1 {
        seqscan(m, d, r1)?;
    } else if kind == 2 {
        if m.mem.i32(r0 + seqctl::START) != l || m.mem.i8(r0 + seqctl::KIND) != -1 {
            m.mem.set_i32(r2 + seqctl::START, l);
            m.mem.set_i8(r2 + seqctl::KIND, -1);
            seqscan(m, d, r2)?;
        } else {
            m.mem.set_i32(r2 + seqctl::START, l);
            m.mem.set_i8(r2 + seqctl::KIND, -1);
            let cur = m.mem.i32(r0 + seqctl::CUR);
            m.mem.set_i32(r2 + seqctl::CUR, cur);
            let flag = m.mem.i32(r0 + seqctl::FLAG);
            m.mem.set_i32(r2 + seqctl::FLAG, flag);
        }

        m.mem.set_i8(r1 + seqctl::KIND, 1);
        m.mem.set_i32(r1 + seqctl::START, r);
        seqscan(m, d, r1)?;

        let cur2 = m.mem.i32(r2 + seqctl::CUR);
        m.mem.set_i32(r1 + seqctl::START, cur2);
        let flag = m.mem.i32(r1 + seqctl::FLAG) | m.mem.i32(r2 + seqctl::FLAG);
        m.mem.set_i32(r1 + seqctl::FLAG, flag);
    }

    let ctl = run_at(s, if m.mem.i32(r0 + seqctl::FLAG) != 0 { 1 } else { 0 });
    kind = m.mem.i8(ctl + seqctl::KIND) as i32;
    let mut p = m.mem.i32(ctl + seqctl::START);

    loop {
        EVV_WALKED(m, d, &mut wm)?;
        SETNONSEQ(m, p)?;

        if m.mem.i32(v + vars::CTX_BOTH) != 0 && ONESTM(m, p)? == 0 {
            let what = m.lit(b"d8");
            if vchkseqbad(m, d, p, f, what)? == 0 {
                return Ok(0);
            }
        }

        if p == m.mem.i32(ctl + seqctl::CUR) {
            return Ok(1);
        }

        if kind >= 0 {
            let at = rlink(m, d, p)?;
            p = m.mem.i32(at) & !3;
        } else {
            p = m.mem.i32(p + node::LINK) & !3;
        }
    }
}

/// C: `src/delta/delta.c`, `fdeldel`.
pub fn fdeldel(m: &mut Machine, d: Ref, from: i32, to: i32, arg: i32) -> R<i32> {
    let s = stack_of(m, d);
    let v = vars_of(m, d);
    let base = m.mem.i32(v + vars::FENCE_BASE);
    let fd = m.mem.i8(s + stack::DEL_FIELD) as i32;
    let mut next: i32;

    let _ = arg;

    set_changed(m, d);

    let before = if from != 0 && (m.mem.i32(from) & 2) != 0 { m.mem.i32(from + 0xc + fd * 4) & !3 } else { m.mem.i32(from) & !3 };

    let mut p = from;

    let mut w = EVV_WALK_MAX;

    loop {
        EVV_WALKED(m, d, &mut w)?;

        if p == 0 {
            return Ok(0);
        }

        if (m.mem.i32(p) & 2) != 0 {
            let t = p;

            next = m.mem.i32(t + (base + fd) * 4) & !3;
            let nonseq = if ONESTM(m, t)? != 0 { 0 } else { 1 };

            let a = t + (base + fd) * 4;
            let x = m.mem.i32(a);
            m.mem.set_i32(a, x & !1);
            let b = t + 0xc + fd * 4;
            let x = m.mem.i32(b);
            m.mem.set_i32(b, x & 3);
            let x = m.mem.i32(a);
            m.mem.set_i32(a, x & 3);

            if nonseq == 0 {
                if m.mem.i32(v + vars::RELINK) != 0 {
                    DELSPINE(m, d, t)?;
                }
                delsync(m, d, t)?;
            } else {
                vnsqflags(m, d, t)?;
                chkdelnonseq(m, d, t, fd as u8)?;
            }
        } else {
            next = m.mem.i32(p + 4) & !3;
            cacheDeletedDeltaObject(m, d, p)?;
        }

        if p == to {
            break;
        }

        p = next;
    }

    if before != 0 && (m.mem.i32(before) & 2) != 0 {
        relink_word(m, before + (base + fd) * 4, next);
    } else {
        if next == 0 || (m.mem.i32(next) & 2) == 0 {
            return Ok(0);
        }
        m.mem.set_i32(before + node::LINK, next);
    }

    if next != 0 && (m.mem.i32(next) & 2) != 0 {
        relink_word(m, next + 0xc + fd * 4, before);
    } else {
        m.mem.set_i32(next, before);
    }

    flushDeletedDeltaObjects(m, d)?;
    Ok(1)
}

/// C: `src/delta/delta.c`, `fdel`.
pub fn fdel(m: &mut Machine, d: Ref, whole: i32, arg: i32) -> R<()> {
    let s = stack_of(m, d);
    let fd = m.mem.i8(s + stack::DEL_FIELD) as i32;

    if whole != 0 {
        let from = m.mem.i32(s + stack::DEL_FROM);
        let to = m.mem.i32(s + stack::DEL_TO);
        fdeldel(m, d, from, to, arg)?;
    } else {
        let base = fence_base(m, d);
        let from = m.mem.i32(m.mem.i32(s + stack::DEL_LEFT) + (base + fd) * 4) & !3;
        let to = m.mem.i32(m.mem.i32(s + stack::DEL_RIGHT) + 0xc + fd * 4) & !3;

        fdeldel(m, d, from, to, arg)?;
    }

    flushDeletedDeltaObjects(m, d)
}

/// C: `src/delta/delta.c`, `vdel_1pt`.
pub fn vdel_1pt(m: &mut Machine, d: Ref, f: u8, t: i32, arg: i32) -> R<i32> {
    let s = stack_of(m, d);

    set_changed(m, d);

    m.mem.set_i8(s + stack::DEL_FIELD, f as i8);
    m.mem.set_i32(s + stack::DEL_TO, t);
    m.mem.set_i32(s + stack::DEL_FROM, t);
    let fld = m.mem.i8(s + stack::DEL_FIELD);
    let left = VLSYNC(m, t, fld)?;
    m.mem.set_i32(s + stack::DEL_LEFT, left);
    let fld = m.mem.i8(s + stack::DEL_FIELD);
    let right = VRSYNC(m, d, t, fld)?;
    m.mem.set_i32(s + stack::DEL_RIGHT, right);

    let base = fence_base(m, d);
    if (m.mem.i32(t + (base + f as i32) * 4) & 1) == 0 {
        return Ok(1);
    }

    mashtoks(m, d, f, t)?;
    fdel(m, d, 1, arg)?;
    Ok(1)
}

/// C: `src/delta/delta.c`, `vdel_2pt`.
pub fn vdel_2pt(m: &mut Machine, d: Ref, f: u8, l: i32, r: i32) -> R<i32> {
    let s = stack_of(m, d);

    m.mem.set_i8(s + stack::DEL_FIELD, f as i8);
    m.mem.set_i32(s + stack::DEL_LEFT, l);
    m.mem.set_i32(s + stack::DEL_RIGHT, r);
    let dl = m.mem.i32(s + stack::DEL_LEFT);
    let fld = m.mem.i8(s + stack::DEL_FIELD);
    let from = VRSYNC(m, d, dl, fld)?;
    m.mem.set_i32(s + stack::DEL_FROM, from);
    let dr = m.mem.i32(s + stack::DEL_RIGHT);
    let fld = m.mem.i8(s + stack::DEL_FIELD);
    let to = VLSYNC(m, dr, fld)?;
    m.mem.set_i32(s + stack::DEL_TO, to);

    set_changed(m, d);

    if m.mem.i32(s + stack::DEL_RIGHT) == m.mem.i32(s + stack::DEL_FROM) {
        let base = fence_base(m, d);
        let dl = m.mem.i32(s + stack::DEL_LEFT);
        let fld = m.mem.i8(s + stack::DEL_FIELD) as i32;
        let p = m.mem.i32(dl + (base + fld) * 4) & !3;

        if p == 0 || (m.mem.i32(p) & 2) == 0 {
            fdeldel(m, d, p, p, 0)?;
        }
    } else {
        fdel(m, d, 0, 0)?;
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `vins_tok`.
pub fn vins_tok(m: &mut Machine, d: Ref, f: u8, l: i32, r: i32, v: Ref) -> R<i32> {
    let fi = f as i32;
    let base = fence_base(m, d);

    set_changed(m, d);

    if (m.mem.i32(l + (base + fi) * 4) & !3) != r || (m.mem.i32(r + 0xc + fi * 4) & !3) != l {
        vdel_2pt(m, d, f, l, r)?;
    }

    let e = stmt_entry(m, fi)?;
    let t = alloc_tok(m, d, e)?;
    if t == 0 {
        return Ok(0);
    }

    relink_word(m, l + (base + fi) * 4, t);
    relink_word(m, r + 0xc + fi * 4, t);

    m.mem.set_i32(t + node::LINK, r);
    m.mem.set_i32(t, l);

    if m.mem.i16(v + operand::KIND) >= 0 {
        let dst = TFLDS(m, t)?;
        let src = m.mem.i32(v + operand::PTR);
        let e = stmt_entry(m, fi)?;
        let len = m.mem.i32(e + stmt::LENGTH) as u32 as usize;
        m.mem.copy(dst, src, len);
    } else {
        let src = m.mem.i32(v + operand::PTR);
        vinitflds(m, d, f, t + 8, src)?;
    }

    set_changed(m, d);
    let vv = vars_of(m, d);
    m.mem.set_i32(vv + vars::UNKNOWN_1170, 0);
    Ok(1)
}

/// C: `src/delta/delta.c`, `vinit_stm`.
pub fn vinit_stm(m: &mut Machine, d: Ref, f: i8) -> R<i32> {
    let e = stmt_entry(m, f as i32)?;
    let s = stack_of(m, d);

    let sl = m.mem.i32(s + stack::SPINE_L);
    let sr = m.mem.i32(s + stack::SPINE_R);
    vdel_2pt(m, d, f as u8, sl, sr)?;

    if m.mem.i32(e + stmt::UNKNOWN_18) == 0 {
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    let kind = field_kind(m, e, 0);
    m.mem.set_i16(v + operand::KIND, kind);
    let flag = field_flag(m, e, 0);
    m.mem.set_i8(v + operand::FLAG, flag);
    let deflt = m.mem.i32(e + stmt::DEFLT);
    let ptr = stmt_get(m, e, 0, deflt)?;
    m.mem.set_i32(v + operand::PTR, ptr);

    let sl = m.mem.i32(s + stack::SPINE_L);
    let sr = m.mem.i32(s + stack::SPINE_R);
    if vins_tok(m, d, f as u8, sl, sr, v)? == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    m.mem.stack_release(mark);
    Ok(1)
}

fn decode_long(b: [u8; 4]) -> i32 {
    let mut lng = ((((b[0] & 0x7f) as u32) << 24) | ((b[1] as u32) << 16) | ((b[2] as u32) << 8) | (b[3] as u32)) as i32;
    if (b[0] & 0x80) != 0 {
        lng = lng.wrapping_neg();
    }
    lng
}

fn decode_short(b: [u8; 2]) -> i16 {
    let mut shrt = ((((b[0] & 0x7f) as i32) << 8) | b[1] as i32) as i16;
    if (b[0] & 0x80) != 0 {
        shrt = shrt.wrapping_neg();
    }
    shrt
}

/// C: `src/delta/delta.c`, `ins_tokens_run`.
pub fn ins_tokens_run(m: &mut Machine, d: Ref, f: u8, str: Ref, n: u8, arg: i32, kind: i16) -> R<i32> {
    let fi = f as i32;
    let mut str = str;

    if n == 0 {
        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        vdel_2pt(m, d, f, l, r)?;
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);
    let ch = m.mem.stack_alloc(1);
    let lng = m.mem.stack_alloc(4);
    let shrt = m.mem.stack_alloc(2);

    let ak = STMTYP(m, f as i8)?;
    m.mem.set_i16(a + operand::KIND, ak);
    let e = stmt_entry(m, fi)?;
    let flag = field_flag(m, e, 0);
    m.mem.set_i8(a + operand::FLAG, flag);

    match STMTYP(m, f as i8)? {
        DK_UBYTE => m.mem.set_i32(a + operand::PTR, ch),
        DK_LONG => m.mem.set_i32(a + operand::PTR, lng),
        DK_SHORT2 | DK_SHORT => m.mem.set_i32(a + operand::PTR, shrt),
        _ => {
            m.mem.stack_release(mark);
            return Ok(0);
        }
    }

    let end = str.wrapping_add(n as i32);

    m.mem.set_i16(b + operand::KIND, kind);
    match kind {
        DK_LONG => m.mem.set_i32(b + operand::PTR, lng),
        DK_UBYTE => m.mem.set_i32(b + operand::PTR, ch),
        _ => m.mem.set_i32(b + operand::PTR, shrt),
    }
    let e = stmt_entry(m, fi)?;
    let flag = field_flag(m, e, 0);
    m.mem.set_i8(b + operand::FLAG, flag);

    while str < end {
        match kind {
            DK_UBYTE => {
                let c = m.mem.u8(str);
                m.mem.set_u8(ch, c);
                str += 1;
            }
            DK_LONG => {
                let v = decode_long([m.mem.u8(str), m.mem.u8(str + 1), m.mem.u8(str + 2), m.mem.u8(str + 3)]);
                m.mem.set_i32(lng, v);
                str += 4;
            }
            _ => {
                let v = decode_short([m.mem.u8(str), m.mem.u8(str + 1)]);
                m.mem.set_i16(shrt, v);
                str += 2;
            }
        }

        if m.mem.i16(a + operand::KIND) != m.mem.i16(b + operand::KIND) {
            vassign(m, d, a, b)?;
        }

        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        if vins_tok(m, d, f, l, r, a)? == 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        if str < end {
            let r = rpta_node(m, d);
            let left = m.mem.i32(r + 0xc + fi * 4) & !3;
            let node = vins_sync(m, d, f, left, r)?;
            m.mem.set_i32(d + state::LPTA + tpos::NODE, node);
            let _ = arg;
            if lpta_node(m, d) == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }
        }
    }

    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/delta/delta.c`, `ins_tokens_s`.
pub fn ins_tokens_s(m: &mut Machine, d: Ref, f: u8, str: Ref, n: u8, arg: i32) -> R<i32> {
    ins_tokens_run(m, d, f, str, n, arg, DK_UBYTE)
}

/// C: `src/delta/delta.c`, `ins_tokens_i`.
pub fn ins_tokens_i(m: &mut Machine, d: Ref, f: u8, str: Ref, n: u8, arg: i32) -> R<i32> {
    ins_tokens_run(m, d, f, str, n, arg, DK_SHORT2)
}

/// C: `src/delta/delta.c`, `ins_tokens_l`.
pub fn ins_tokens_l(m: &mut Machine, d: Ref, f: u8, str: Ref, n: u8, arg: i32) -> R<i32> {
    ins_tokens_run(m, d, f, str, n, arg, DK_SHORT)
}

/// C: `src/delta/delta.c`, `ins_tokens_lng`.
pub fn ins_tokens_lng(m: &mut Machine, d: Ref, f: u8, str: Ref, n: u8, arg: i32) -> R<i32> {
    ins_tokens_run(m, d, f, str, n, arg, DK_LONG)
}

/// C: `src/delta/delta.c`, `vsplit_time`.
pub fn vsplit_time(m: &mut Machine, d: Ref, f: u8, t: i32, off: i32) -> R<i32> {
    let fi = f as i32;
    let e = stmt_entry(m, fi)?;
    let base = fence_base(m, d);
    let mut t = t;
    let neighbour;
    let keep;
    let l;
    let r;

    let mark = m.mem.stack_mark();
    let amount = m.mem.stack_alloc(4);
    let wide = m.mem.stack_alloc(4);
    let narrow = m.mem.stack_alloc(2);
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    if off < 0 {
        neighbour = m.mem.i32(t + 0xc + fi * 4) & !3;
        keep = if neighbour != 0 && (m.mem.i32(neighbour) & 2) != 0 { 0 } else { neighbour };
        r = t;
        l = vins_sync(m, d, f, neighbour, t)?;
        t = l;
    } else {
        neighbour = m.mem.i32(t + (base + fi) * 4) & !3;
        keep = if neighbour != 0 && (m.mem.i32(neighbour) & 2) != 0 { 0 } else { neighbour };
        l = t;
        r = vins_sync(m, d, f, t, neighbour)?;
        t = r;
    }

    if t == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    if keep != 0 {
        let p = TFLDS(m, keep)?;

        if field_kind(m, e, 0) == DK_LONG {
            let at = stmt_get(m, e, 0, p)?;
            let w = m.mem.i32(at).wrapping_sub(off.wrapping_abs());
            m.mem.set_i32(wide, w);
            let dst = TFLDS(m, keep)?;
            vinitflds(m, d, f, dst, wide)?;
        } else if field_kind(m, e, 0) == DK_SHORT2 {
            let at = stmt_get(m, e, 0, p)?;
            let w = (m.mem.i16(at) as i32).wrapping_sub(off.wrapping_abs());
            m.mem.set_i32(wide, w);
            m.mem.set_i16(narrow, w as i16);
            let dst = TFLDS(m, keep)?;
            vinitflds(m, d, f, dst, narrow)?;
        }
    }

    m.mem.set_i32(amount, off.wrapping_abs());

    if field_kind(m, e, 0) == DK_LONG {
        m.mem.set_i16(v + operand::KIND, DK_LONG);
        m.mem.set_i32(v + operand::PTR, amount);
        m.mem.set_i8(v + operand::FLAG, 0);
    } else if field_kind(m, e, 0) == DK_SHORT2 {
        m.mem.set_i16(v + operand::KIND, DK_SHORT2);
        let am = m.mem.i32(amount);
        m.mem.set_i16(narrow, am as i16);
        m.mem.set_i32(v + operand::PTR, narrow);
        m.mem.set_i8(v + operand::FLAG, 0);
    }

    if vins_tok(m, d, f, l, r, v)? == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    m.mem.stack_release(mark);
    Ok(t)
}

/// C: `src/delta/delta.c`, `vsync_tv`.
pub fn vsync_tv(m: &mut Machine, d: Ref, p: Ref) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(1);
    }

    let r = vnormalize(m, d, p)?;
    let off = m.mem.i32(p + tpos::OFFSET);

    if r == 2 {
        let field = m.mem.i8(p + tpos::FIELD) as u8;
        let n = m.mem.i32(p + tpos::NODE);
        let n = vsplit_time(m, d, field, n, off)?;
        m.mem.set_i32(p + tpos::NODE, n);
    }

    m.mem.set_u8(p + tpos::FLAGS, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `vtmark_tv`.
pub fn vtmark_tv(m: &mut Machine, d: Ref, p: Ref, back: u8) -> R<i32> {
    if (m.mem.u8(p + tpos::FLAGS) & 1) != 0 {
        return Ok(1);
    }

    let r = vnormalize(m, d, p)?;
    let off = m.mem.i32(p + tpos::OFFSET);

    if r == 2 {
        let field = m.mem.i8(p + tpos::FIELD) as u8;
        let n = m.mem.i32(p + tpos::NODE);
        let n = vsplit_time(m, d, field, n, off)?;
        m.mem.set_i32(p + tpos::NODE, n);
    } else if r == 3 {
        let field = m.mem.i8(p + tpos::FIELD);
        let n = m.mem.i32(p + tpos::NODE);
        let n = if back == 0 { rmost(m, d, field, n)? } else { lmost(m, d, field, n)? };
        m.mem.set_i32(p + tpos::NODE, n);
    }

    m.mem.set_u8(p + tpos::FLAGS, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `delete_1pt`.
pub fn delete_1pt(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let failed = if vsync_tv(m, d, d + state::LPTA)? == 0 {
        true
    } else {
        let n = lpta_node(m, d);
        vdel_1pt(m, d, f, n, 1)? == 0
    };
    if failed {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_storep`.
pub fn lpta_storep(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    if vsync_tv(m, d, d + state::LPTA)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    if m.mem.i8(vars_of(m, d) + vars::TESTING) != 0 {
        save_var(m, d, loc)?;
    }

    let n = lpta_node(m, d);
    m.mem.set_i32(loc + crate::delta::layout::loc::VALUE, n);
    Ok(())
}

/// C: `src/delta/delta.c`, `vrange_l`.
pub fn vrange_l(m: &mut Machine, d: Ref, p: Ref, out: Ref, f: i8, dup: u8) -> R<i32> {
    if vtmark_tv(m, d, p, 1)? == 0 {
        return Ok(0);
    }
    let n = m.mem.i32(p + tpos::NODE);
    if vdef_proj(m, d, n, f as u8)? == 0 {
        return Ok(0);
    }

    let n = m.mem.i32(p + tpos::NODE);
    if n == m.mem.i32(stack_of(m, d) + stack::SPINE_L) {
        return Ok(0);
    }

    let left = m.mem.i32(n + 0xc + f as i32 * 4) & !3;
    let s = vins_sync(m, d, f as u8, left, n)?;
    m.mem.set_i32(out + tpos::NODE, s);

    if m.mem.i32(out + tpos::NODE) == 0 {
        return Ok(0);
    }

    if dup != 0 {
        let o = m.mem.i32(out + tpos::NODE);
        let n = m.mem.i32(p + tpos::NODE);
        dupsync(m, d, o, n, 1)?;
    }

    m.mem.set_u8(out + tpos::FLAGS, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `vrange_r`.
pub fn vrange_r(m: &mut Machine, d: Ref, p: Ref, out: Ref, f: i8, dup: u8) -> R<i32> {
    if vtmark_tv(m, d, p, 0)? == 0 {
        return Ok(0);
    }
    let n = m.mem.i32(p + tpos::NODE);
    if vdef_proj(m, d, n, f as u8)? == 0 {
        return Ok(0);
    }

    let n = m.mem.i32(p + tpos::NODE);
    if n == m.mem.i32(stack_of(m, d) + stack::SPINE_R) {
        return Ok(0);
    }

    let base = fence_base(m, d);
    let right = m.mem.i32(n + (base + f as i32) * 4) & !3;
    let s = vins_sync(m, d, f as u8, n, right)?;
    m.mem.set_i32(out + tpos::NODE, s);

    if m.mem.i32(out + tpos::NODE) == 0 {
        return Ok(0);
    }

    if dup != 0 {
        let o = m.mem.i32(out + tpos::NODE);
        let n = m.mem.i32(p + tpos::NODE);
        dupsync(m, d, o, n, 0)?;
    }

    m.mem.set_u8(out + tpos::FLAGS, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `insert_l`.
pub fn insert_l(m: &mut Machine, d: Ref, f: i8, n: u8, str: Ref, dup: u8) -> R<()> {
    if vrange_l(m, d, d + state::RPTA, d + state::LPTA, f, dup)? == 0 || ins_tokens(m, d, f, str, n, 0)? == 0 {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `insert_r`.
pub fn insert_r(m: &mut Machine, d: Ref, f: i8, n: u8, str: Ref, dup: u8) -> R<()> {
    if vrange_r(m, d, d + state::LPTA, d + state::RPTA, f, dup)? == 0 || ins_tokens(m, d, f, str, n, 0)? == 0 {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vrange_2pt`.
pub fn vrange_2pt(m: &mut Machine, d: Ref, a: Ref, b: Ref, f: i8, mode: u8) -> R<i32> {
    let base = fence_base(m, d);

    if mode == 0 {
        let mark = m.mem.stack_mark();
        let ca = m.mem.stack_alloc(tpos::SIZE as usize);
        let cb = m.mem.stack_alloc(tpos::SIZE as usize);

        m.mem.copy(ca, a, tpos::SIZE as usize);
        m.mem.copy(cb, b, tpos::SIZE as usize);

        let res = 'blk: {
            if vcomp_pta(m, d, ca, cb)? != 0 {
                break 'blk 1;
            }
            if m.mem.i8(vars_of(m, d) + vars::COMPARED_EQUAL) == 0 {
                break 'blk 1;
            }

            if vtmark_tv(m, d, a, 0)? == 0 {
                break 'blk 1;
            }
            if vtmark_tv(m, d, b, 1)? == 0 {
                break 'blk 1;
            }

            let n = m.mem.i32(a + tpos::NODE);
            if vdef_proj(m, d, n, f as u8)? == 0 {
                break 'blk 1;
            }
            let n = m.mem.i32(b + tpos::NODE);
            if vdef_proj(m, d, n, f as u8)? == 0 {
                break 'blk 1;
            }

            0
        };
        m.mem.stack_release(mark);
        return Ok(res);
    }

    let afield = |m: &Machine| m.mem.i8(a + tpos::FIELD);
    let anode = |m: &Machine| m.mem.i32(a + tpos::NODE);

    let r = if (m.mem.i32(anode(m) + (base + afield(m) as i32) * 4) & 1) != 0 && m.mem.i32(a + tpos::OFFSET) == 0 { 3 } else { vnormalize(m, d, a)? };

    'settle: {
        if r == 2 {
            let off = m.mem.i32(a + tpos::OFFSET);

            let n = vsplit_time(m, d, afield(m) as u8, anode(m), off)?;
            m.mem.set_i32(a + tpos::NODE, n);
            let fl = afield(m);
            let an = anode(m);
            let right = m.mem.i32(an + (base + fl as i32) * 4) & !3;
            let n = vins_sync(m, d, fl as u8, an, right)?;
            m.mem.set_i32(b + tpos::NODE, n);

            if m.mem.i32(b + tpos::NODE) == 0 {
                return Ok(1);
            }
        } else if r == 3 || r == 4 {
            if r == 3 {
                let an = anode(m);
                m.mem.set_i32(b + tpos::NODE, an);

                if mode == 0xcd || mode == 0xce {
                    let n = lmost(m, d, afield(m), anode(m))?;
                    m.mem.set_i32(a + tpos::NODE, n);
                }

                if mode == 0xcd || mode == 0xcf {
                    let bn = m.mem.i32(b + tpos::NODE);
                    let n = rmost(m, d, afield(m), bn)?;
                    m.mem.set_i32(b + tpos::NODE, n);
                }

                if anode(m) != m.mem.i32(b + tpos::NODE) {
                    break 'settle;
                }
            }

            if mode == 0xce || (mode == 0xcd && anode(m) == m.mem.i32(stack_of(m, d) + stack::SPINE_R)) {
                if anode(m) == m.mem.i32(stack_of(m, d) + stack::SPINE_L) {
                    return Ok(1);
                }

                let an = anode(m);
                m.mem.set_i32(b + tpos::NODE, an);
                let fl = afield(m);
                let left = m.mem.i32(an + 0xc + fl as i32 * 4) & !3;
                let n = vins_sync(m, d, fl as u8, left, an)?;
                m.mem.set_i32(a + tpos::NODE, n);

                if anode(m) == 0 {
                    return Ok(1);
                }
            } else {
                if anode(m) == m.mem.i32(stack_of(m, d) + stack::SPINE_R) {
                    return Ok(1);
                }

                let fl = afield(m);
                let an = anode(m);
                let right = m.mem.i32(an + (base + fl as i32) * 4) & !3;
                let n = vins_sync(m, d, fl as u8, an, right)?;
                m.mem.set_i32(b + tpos::NODE, n);

                if m.mem.i32(b + tpos::NODE) == 0 {
                    return Ok(1);
                }
            }
        } else {
            return Ok(1);
        }
    }

    m.mem.set_u8(a + tpos::FLAGS, 1);
    m.mem.set_u8(b + tpos::FLAGS, 1);

    let n = anode(m);
    if vdef_proj(m, d, n, f as u8)? == 0 {
        return Ok(1);
    }
    let n = m.mem.i32(b + tpos::NODE);
    if vdef_proj(m, d, n, f as u8)? == 0 {
        return Ok(1);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `insert_2pt_s`.
pub fn insert_2pt_s(m: &mut Machine, d: Ref, f: u8, n: u8, str: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        return Ok(1);
    }

    ins_tokens_s(m, d, f, str, n, 0)?;
    Ok(0)
}

/// C: `src/delta/delta.c`, `insert_2pt`.
pub fn insert_2pt(m: &mut Machine, d: Ref, f: u8, n: u8, str: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        return Ok(1);
    }

    let l = lpta_node(m, d);
    let r = rpta_node(m, d);
    let arg = visnonseq(m, d, f, l, r)?;

    if ins_tokens(m, d, f as i8, str, n, arg)? == 0 {
        return Ok(0xf5);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `merge`.
pub fn merge(m: &mut Machine, d: Ref) -> R<i32> {
    if vsync_tv(m, d, d + state::LPTA)? == 0 || vsync_tv(m, d, d + state::RPTA)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let l = lpta_node(m, d);
    let r = rpta_node(m, d);
    if vmergable(m, d, l, r)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let l = lpta_node(m, d);
    let r = rpta_node(m, d);
    vmerge(m, d, l, r)
}

/// C: `src/delta/delta.c`, `insert_2pt_l`.
pub fn insert_2pt_l(m: &mut Machine, d: Ref, f: u8, n: u8, str: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        return Ok(1);
    }

    ins_tokens_l(m, d, f, str, n, 0)?;
    Ok(0)
}

/// C: `src/delta/delta.c`, `insert_2pt_lng`.
pub fn insert_2pt_lng(m: &mut Machine, d: Ref, f: u8, n: u8, str: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        return Ok(1);
    }

    ins_tokens_lng(m, d, f, str, n, 0)?;
    Ok(0)
}

/// C: `src/delta/delta.c`, `insert_2pt_i`.
pub fn insert_2pt_i(m: &mut Machine, d: Ref, f: u8, n: u8, str: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        return Ok(1);
    }

    ins_tokens_i(m, d, f, str, n, 0)?;
    Ok(0)
}

/// C: `src/delta/delta.c`, `delete_2pt`.
pub fn delete_2pt(m: &mut Machine, d: Ref, f: u8, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        return Ok(1);
    }

    let l = lpta_node(m, d);
    let r = rpta_node(m, d);
    vdel_2pt(m, d, f, l, r)?;
    Ok(0)
}

/// C: `src/delta/delta.c`, `mark_s`.
pub fn mark_s(m: &mut Machine, d: Ref, f: u8, fld: u8, value: u8, mode: u8) -> R<i32> {
    let mark = m.mem.stack_mark();
    let pv = m.mem.stack_alloc(1);
    m.mem.set_u8(pv, value);

    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        m.mem.stack_release(mark);
        return Ok(1);
    }

    let e = stmt_entry(m, f as i32)?;
    if field_kind(m, e, fld as i32) == DK_UBYTE {
        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        vmark(m, d, f, fld, l, r, pv)?;
    }

    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `mark_v`.
pub fn mark_v(m: &mut Machine, d: Ref, f: u8, fld: u8, loc: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        reset_field(m, loc)?;
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, v, loc)?;

    let e = stmt_entry(m, f as i32)?;
    if m.mem.i16(v + operand::KIND) == field_kind(m, e, fld as i32) {
        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        let p = m.mem.i32(v + operand::PTR);
        vmark(m, d, f, fld, l, r, p)?;

        let k = m.mem.i16(v + operand::KIND);
        if k == DK_SYNC || (k > -5 && k < 0) {
            let l = lpta_node(m, d);
            let r = rpta_node(m, d);
            let p = m.mem.i32(v + operand::PTR);
            vmark(m, d, f, fld, l, r, p)?;
        }
    }

    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(0)
}

/// `ELOQ_CB(d, off)`
fn eloq_cb(m: &Machine, d: Ref, off: i32) -> i32 {
    let e = m.mem.i32(d + state::ELOQC);
    m.mem.i32(e + eloqc::CB + 4 * ((off - 0x14) / 4))
}

/// C: `src/delta/delta.c`, `wordIndexCallback`.
pub fn wordIndexCallback(m: &mut Machine, d: Ref, loc: Ref) -> R<i32> {
    let f = eloq_cb(m, d, 0x1c);

    if f != 0 {
        let field = m.mem.i16(loc + crate::delta::layout::loc::FIELD) as i32;
        let arg = eloq_cb(m, d, 0x20);
        m.call_handle(f, &[field, arg])?;
    }
    Ok(0)
}

/// C: `src/delta/delta.c`, `userIndexCallback`.
pub fn userIndexCallback(m: &mut Machine, d: Ref) -> R<i32> {
    let f = eloq_cb(m, d, 0x24);

    if f != 0 {
        let arg = eloq_cb(m, d, 0x28);
        m.call_handle(f, &[arg])?;
    }
    Ok(0)
}

/// `a.ptr`
fn scratch_for(m: &Machine, d: Ref, kind: i16) -> Option<Ref> {
    let v = vars_of(m, d);
    match kind {
        DK_UBYTE => Some(v + vars::SCRATCH_B),
        DK_LONG => Some(v + vars::SCRATCH_L),
        DK_SHORT2 | DK_SHORT => Some(v + vars::SCRATCH_S),
        _ => None,
    }
}

/// C: `src/delta/delta.c`, `insert_rv`.
pub fn insert_rv(m: &mut Machine, d: Ref, f: u8, loc: Ref, dup: u8) -> R<i32> {
    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    if vrange_r(m, d, d + state::LPTA, d + state::RPTA, f as i8, dup)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let lk = m.mem.i16(loc + crate::delta::layout::loc::KIND);
    if lk < 0 && lk != STMTYP(m, f as i8)? {
        let ak = STMTYP(m, f as i8)?;
        m.mem.set_i16(a + operand::KIND, ak);

        match scratch_for(m, d, ak) {
            Some(p) => m.mem.set_i32(a + operand::PTR, p),
            None => forceErrorBacktrack(m, d)?,
        }

        let e = stmt_entry(m, f as i32)?;
        let flag = field_flag(m, e, 0);
        m.mem.set_i8(a + operand::FLAG, flag);

        vinitloc_new(m, d, b, loc)?;
        vassign(m, d, a, b)?;

        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        if vins_tok(m, d, f, l, r, a)? == 0 {
            forceErrorBacktrack(m, d)?;
        }
    } else {
        vinitloc_new(m, d, b, loc)?;

        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        if vins_tok(m, d, f, l, r, b)? == 0 {
            forceErrorBacktrack(m, d)?;
        }
    }

    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `insert_2ptv`.
pub fn insert_2ptv(m: &mut Machine, d: Ref, f: u8, loc: Ref, mode: u8) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, f as i8, mode)? != 0 {
        reset_field(m, loc)?;
        return Ok(1);
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    let lk = m.mem.i16(loc + crate::delta::layout::loc::KIND);
    if lk < 0 && lk != STMTYP(m, f as i8)? {
        let ak = STMTYP(m, f as i8)?;
        m.mem.set_i16(a + operand::KIND, ak);

        if let Some(p) = scratch_for(m, d, ak) {
            m.mem.set_i32(a + operand::PTR, p);
        }

        let e = stmt_entry(m, f as i32)?;
        let flag = field_flag(m, e, 0);
        m.mem.set_i8(a + operand::FLAG, flag);

        vinitloc_new(m, d, b, loc)?;
        vassign(m, d, a, b)?;

        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        if vins_tok(m, d, f, l, r, a)? == 0 {
            forceErrorBacktrack(m, d)?;
            m.mem.stack_release(mark);
            return Ok(1);
        }
    } else {
        vinitloc_new(m, d, b, loc)?;

        let l = lpta_node(m, d);
        let r = rpta_node(m, d);
        if vins_tok(m, d, f, l, r, b)? == 0 {
            forceErrorBacktrack(m, d)?;
            m.mem.stack_release(mark);
            return Ok(1);
        }
    }

    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_strings_decode_sign_first() {
        assert_eq!(decode_long([0x00, 0x00, 0x01, 0x02]), 0x0102);
        assert_eq!(decode_long([0x80, 0x00, 0x00, 0x05]), -5);
        assert_eq!(decode_long([0x7f, 0xff, 0xff, 0xff]), i32::MAX);
        assert_eq!(decode_long([0x80, 0, 0, 0]), 0);
    }

    #[test]
    fn short_strings_decode_sign_first() {
        assert_eq!(decode_short([0x01, 0x02]), 0x0102);
        assert_eq!(decode_short([0x80, 0x07]), -7);
        assert_eq!(decode_short([0x7f, 0xff]), i16::MAX);
    }

    #[test]
    fn vseqbad_names_the_change() {
        let mut m = Machine::new();
        let p = m.lit(b"p1");
        let i = m.lit(b"i5");
        let x = m.lit(b"z");
        let got = vseqbad(&mut m, 0, 0, 0, p).unwrap();
        assert_eq!(m.mem.cstr(got), b"projection");
        let got = vseqbad(&mut m, 0, 0, 0, i).unwrap();
        assert_eq!(m.mem.cstr(got), b"insertion");
        let got = vseqbad(&mut m, 0, 0, 0, x).unwrap();
        assert_eq!(m.mem.cstr(got), b"???");
    }
}
