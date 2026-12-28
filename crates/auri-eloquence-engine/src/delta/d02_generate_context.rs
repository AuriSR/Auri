//! Translated from `src/delta/delta.c`.

use crate::bridge::*;
use crate::delta::layout::{
    gencell, loc, operand, stack, state, stmt, tpos, vars, DK_FIXED, DK_LONG, DK_SHORT, DK_SHORT2, DK_SYNC, DK_UBYTE, EVV_WALK_MAX,
};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `d->stack`
fn stk(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `d->vars`
fn vrs(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::VARS)
}

/// `d->nstmts`
fn nstmts(m: &Machine, d: Ref) -> i32 {
    i32::from(m.mem.u8(d + state::NSTMTS))
}

/// `((int32_t *)at)[i]`
fn word(m: &Machine, at: Ref, i: i32) -> i32 {
    m.mem.i32(at.wrapping_add(i.wrapping_mul(4)))
}

/// `((int32_t *)at)[i] = v`
fn set_word(m: &mut Machine, at: Ref, i: i32, v: i32) {
    m.mem.set_i32(at.wrapping_add(i.wrapping_mul(4)), v);
}

/// `sprintf(line, "%d ", v)`
fn put_number(m: &mut Machine, line: Ref, v: i32) {
    let text = format!("{v} ");
    m.mem.set_cstr(line, text.as_bytes());
}

/// C: `src/delta/delta.c`, `vgen`.
pub fn vgen(m: &mut Machine, d: Ref, l: Ref, r: Ref, g: Ref, lf: i32) -> R<i32> {
    let mark = m.mem.stack_mark();
    let line = m.mem.stack_alloc(20);
    let worked = m.mem.stack_alloc(4);
    let answer = vgen_in(m, d, l, r, g, lf, line, worked)?;
    m.mem.stack_release(mark);
    Ok(answer)
}

#[allow(clippy::too_many_arguments)]
fn vgen_in(m: &mut Machine, d: Ref, l: Ref, r: Ref, g: Ref, lf: i32, line: Ref, worked: Ref) -> R<i32> {
    let s = stk(m, d);
    let base = m.mem.i32(vrs(m, d) + vars::FENCE_BASE);
    let mut taken: i32 = 0;
    let mut mode: i32 = 0;
    let mut gaps: i32 = 0;
    let mut total: u8 = 0;

    let gflags = m.mem.u8(g + gencell::FLAGS);
    if (gflags & 1) == 0 {
        return Ok(0);
    }
    if (gflags & 2) == 0 {
        return Ok(0);
    }
    if (gflags & 4) == 0 {
        return Ok(0);
    }

    m.mem.set_i8(l + tpos::FIELD, m.mem.u8(g + gencell::TIME) as i8);
    let f = m.mem.i8(l + tpos::FIELD);
    m.mem.set_u8(l + tpos::FLAGS, 2);
    m.mem.set_i32(l + tpos::OFFSET, 0);

    let mut buf = dynaBufNew(m, 0x28)?;
    if buf == 0 {
        return Ok(0);
    }

    if m.mem.i32(s + stack::EXPR_L) == 0 {
        let n = nstmts(m, d) as usize;
        let a = m.mem.alloc(n * 4);
        m.mem.set_i32(s + stack::EXPR_L, a);
        let a = m.mem.alloc(n * 4);
        m.mem.set_i32(s + stack::EXPR_R, a);
        let a = m.mem.alloc(n * 12);
        m.mem.set_i32(s + stack::DUR_CACHE_B, a);
        let a = m.mem.alloc(n * 12);
        m.mem.set_i32(s + stack::DUR_CACHE_A, a);
        let a = m.mem.alloc(n * 12);
        m.mem.set_i32(s + stack::DUR_CACHE_C, a);

        if m.mem.i32(s + stack::EXPR_L) == 0
            || m.mem.i32(s + stack::EXPR_R) == 0
            || m.mem.i32(s + stack::DUR_CACHE_B) == 0
            || m.mem.i32(s + stack::DUR_CACHE_C) == 0
        {
            for at in [stack::EXPR_L, stack::EXPR_R, stack::DUR_CACHE_B, stack::DUR_CACHE_A, stack::DUR_CACHE_C] {
                let p = m.mem.i32(s + at);
                if p != 0 {
                    m.mem.free(p);
                }
            }
            return Ok(0);
        }
    }

    let mut i: i8 = 0;
    while i32::from(i) < nstmts(m, d) {
        let a = m.mem.i32(s + stack::DUR_CACHE_A);
        let b = m.mem.i32(s + stack::DUR_CACHE_B);
        let c = m.mem.i32(s + stack::DUR_CACHE_C);
        let ii = i32::from(i);

        let er = m.mem.i32(s + stack::EXPR_R);
        set_word(m, er, ii, 0);
        let el = m.mem.i32(s + stack::EXPR_L);
        set_word(m, el, ii, 0);

        let spine_l = m.mem.i32(s + stack::SPINE_L);
        set_word(m, c, ii * 3 + 1, spine_l);
        set_word(m, c, ii * 3, spine_l);
        set_word(m, a, ii * 3 + 1, spine_l);
        set_word(m, a, ii * 3, spine_l);
        set_word(m, b, ii * 3 + 1, spine_l);
        set_word(m, b, ii * 3, spine_l);

        set_word(m, c, ii * 3 + 2, 0);
        set_word(m, a, ii * 3 + 2, 0);
        set_word(m, b, ii * 3 + 2, 0);
        i = i.wrapping_add(1);
    }

    let params = m.mem.i32(g + gencell::PARAMS);
    let mut p = dynaBufContents(m, params)?;
    let nstm = m.mem.i8(p);
    p = p.wrapping_add(1);

    let mut i: i8 = 0;
    while i < nstm {
        let st = m.mem.i8(p);
        p = p.wrapping_add(1);
        let sti = i32::from(st);

        let node = m.mem.i32(l + tpos::NODE);
        let mut at = vgetsc(m, d, 1, 1, node, st as u8)?;
        if at != 0 {
            let mut next = word(m, at, 3 + sti) & !3;
            let mut wl = EVV_WALK_MAX;

            while at != 0 && next != 0 && (m.mem.i32(next) & 2) != 0 {
                EVV_WALKED(m, d, &mut wl)?;
                at = next;
                next = word(m, at, 3 + sti) & !3;
            }
        }

        let node = m.mem.i32(r + tpos::NODE);
        let mut at2 = vgetsc(m, d, 0, 1, node, st as u8)?;
        if at2 != 0 {
            let mut next = word(m, at2, base.wrapping_add(sti)) & !3;
            let mut wr = EVV_WALK_MAX;

            while at2 != 0 && next != 0 && (m.mem.i32(next) & 2) != 0 {
                EVV_WALKED(m, d, &mut wr)?;
                at2 = next;
                next = word(m, at2, base.wrapping_add(sti)) & !3;
            }
        }

        let mut walk = at;
        let mut ww = EVV_WALK_MAX;

        while walk != 0 {
            EVV_WALKED(m, d, &mut ww)?;

            if (word(m, walk, base.wrapping_add(i32::from(f))) & 1) == 0 {
                gaps = gaps.wrapping_add(1);
                if gaps <= 10 {
                    dynaBufDelete(m, buf)?;
                    return Ok(0);
                }
            }

            walk = VRSYNC(m, d, walk, st)?;
            if walk == 0 || walk == at2 {
                break;
            }
        }

        if gaps == 0 {
            let node = m.mem.i32(l + tpos::NODE);
            let v = gcql(m, d, node, st, f)?;
            let el = m.mem.i32(s + stack::EXPR_L);
            set_word(m, el, sti, v);
            let node = m.mem.i32(l + tpos::NODE);
            let v = gcqr(m, d, node, st, f)?;
            let er = m.mem.i32(s + stack::EXPR_R);
            set_word(m, er, sti, v);
        }

        let nfld = m.mem.u8(p);
        p = p.wrapping_add(1);
        let mut j: u8 = 0;
        while j < nfld {
            if total == m.mem.u8(g + gencell::NPARAMS) {
                total = total.wrapping_add(1);
            }
            total = total.wrapping_add(1);
            p = p.wrapping_add(1);
            j = j.wrapping_add(1);
        }
        i = i.wrapping_add(1);
    }

    if gaps != 0 {
        dynaBufDelete(m, buf)?;
        return Ok(0);
    }

    let cache = m.mem.alloc((nstmts(m, d) * 4) as u32 as usize * usize::from(total));
    if cache == 0 {
        dynaBufDelete(m, buf)?;
        return Ok(0);
    }

    let time = m.mem.u8(g + gencell::TIME);
    let dur = vdur(m, d, l, r, time as i8)?;
    let mut first = true;

    let mut left = dur;
    while left > 0 {
        let mut skip = false;
        let mut stop = m.mem.i32(l + tpos::NODE);

        if !first && mode == 3 {
            stop = lmost(m, d, f, stop)?;
        }

        mode = vnormalize(m, d, l)?;

        match mode {
            2 => {
                if m.mem.i32(l + tpos::OFFSET) > taken {
                    skip = true;
                }
            }
            3 | 4 => {}
            _ => {
                dynaBufDelete(m, buf)?;
                m.mem.free(cache);
                return Ok(0);
            }
        }

        let value = m.mem.i32(g + gencell::VALUE);
        taken = if left < value { left } else { value };

        buf = dynaBufReset(m, buf)?;
        let params = m.mem.i32(g + gencell::PARAMS);
        p = dynaBufContents(m, params)?;
        let mut k: u8 = 0;
        let nstm = m.mem.i8(p);
        p = p.wrapping_add(1);

        let mut i: i8 = 0;
        while i < nstm {
            let st = m.mem.i8(p);
            p = p.wrapping_add(1);
            let nfld = m.mem.u8(p);
            p = p.wrapping_add(1);
            let sti = i32::from(st);

            let saved_l = word(m, m.mem.i32(s + stack::EXPR_L), sti);
            let saved_r = word(m, m.mem.i32(s + stack::EXPR_R), sti);

            let mut at = m.mem.i32(l + tpos::NODE);
            let mut at2 = at;

            let mut case2 = false;
            if mode == 3 {
                at2 = firstdefd(m, d, f, at, st as u8, 0)?;
                let lm = lmost(m, d, f, at)?;
                at = firstdefd(m, d, f, lm, st as u8, 1)?;
            }
            if mode == 3 || mode == 4 {
                if (word(m, at, base.wrapping_add(sti)) & 1) != 0 {
                    let er = m.mem.i32(s + stack::EXPR_R);
                    set_word(m, er, sti, at2);
                    let el = m.mem.i32(s + stack::EXPR_L);
                    set_word(m, el, sti, at);
                } else {
                    case2 = true;
                }
            } else if mode == 2 {
                case2 = true;
            } else {
                dynaBufDelete(m, buf)?;
                m.mem.free(cache);
                return Ok(0);
            }
            if case2 {
                let mut found = 0;
                if !skip {
                    let mut wf = EVV_WALK_MAX;

                    loop {
                        EVV_WALKED(m, d, &mut wf)?;

                        if (word(m, at, base.wrapping_add(sti)) & 1) != 0 {
                            found = at;
                            break;
                        }
                        if at == stop {
                            break;
                        }
                        at = VLSYNC(m, at, f)?;
                    }
                }

                if found != 0 {
                    let el = m.mem.i32(s + stack::EXPR_L);
                    set_word(m, el, sti, found);
                    let v = VRSYNC(m, d, found, st)?;
                    let er = m.mem.i32(s + stack::EXPR_R);
                    set_word(m, er, sti, v);
                }
            }

            let same =
                mode == 2 && !first && saved_l == word(m, m.mem.i32(s + stack::EXPR_L), sti) && saved_r == word(m, m.mem.i32(s + stack::EXPR_R), sti);

            let mut j: u8 = 0;
            while j < nfld {
                if k == m.mem.u8(g + gencell::NPARAMS) {
                    put_number(m, line, taken);
                    dynaBufAddString(m, buf, line, 0)?;
                    k = k.wrapping_add(1);
                }

                let sel = if left == dur {
                    let time = i32::from(m.mem.u8(g + gencell::TIME));
                    let tbl = vstmtbl(m)?;
                    m.mem.i32(tbl + time * stmt::SIZE + stmt::GEN_SEL)
                } else {
                    0
                };
                let fld = m.mem.u8(p);
                p = p.wrapping_add(1);

                let ki = i32::from(k);
                let v = if same && word(m, cache, ki) != i32::MIN {
                    word(m, cache, ki)
                } else {
                    m.mem.set_i32(worked, 0);

                    let v = val_expr2(m, d, l, st, fld, sel, mode, worked)?;
                    let w = if m.mem.i32(worked) != 0 { i32::MIN } else { v };
                    set_word(m, cache, ki, w);
                    v
                };

                if v == 0x8000_0001_u32 as i32 {
                    dynaBufDelete(m, buf)?;
                    m.mem.free(cache);
                    return Ok(0);
                }

                put_number(m, line, v);
                dynaBufAddString(m, buf, line, 0)?;
                k = k.wrapping_add(1);

                if checkInterrupt(m, d)? != 0 {
                    break;
                }
                j = j.wrapping_add(1);
            }

            if checkInterrupt(m, d)? != 0 {
                break;
            }
            i = i.wrapping_add(1);
        }

        if checkInterrupt(m, d)? != 0 {
            break;
        }

        if k == m.mem.u8(g + gencell::NPARAMS) {
            put_number(m, line, taken);
            dynaBufAddString(m, buf, line, 0)?;
            k = k.wrapping_add(1);
        }
        let _ = k;

        dynaBufAddChar(m, buf, b'\n' as i8, 0)?;
        dynaBufAddChar(m, buf, 0, 0)?;
        let text = dynaBufContents(m, buf)?;
        vf_puts(m, d, lf, text, 1)?;

        m.mem.set_u8(l + tpos::FLAGS, 2);
        let off = m.mem.i32(l + tpos::OFFSET);
        let value = m.mem.i32(g + gencell::VALUE);
        m.mem.set_i32(l + tpos::OFFSET, off.wrapping_add(value));
        first = false;

        let value = m.mem.i32(g + gencell::VALUE);
        left = left.wrapping_sub(value);
    }

    dynaBufDelete(m, buf)?;
    m.mem.free(cache);
    Ok(1)
}

/// C: `src/delta/delta.c`, `vgenerate`.
pub fn vgenerate(m: &mut Machine, d: Ref) -> R<i32> {
    let v = vrs(m, d);

    if vprt_range(m, d, d + state::LPTA, d + state::RPTA)? == 0 {
        return Ok(0xf5);
    }
    let len = i32::from(m.mem.u8(v + vars::GEN_LEN));
    if vgen(m, d, d + state::LPTA, d + state::RPTA, v + vars::GEN_DONE, len)? == 0 {
        return Ok(0xf5);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `generate`.
pub fn generate(m: &mut Machine, d: Ref, lf: i32) -> R<()> {
    let v = vrs(m, d);

    if vprt_range(m, d, d + state::LPTA, d + state::RPTA)? == 0 || vgen(m, d, d + state::LPTA, d + state::RPTA, v + vars::GEN_DONE, lf)? == 0 {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vctxtinit`.
pub fn vctxtinit(m: &mut Machine, d: Ref) -> R<i32> {
    let s = stk(m, d);

    if nstmts(m, d) == 0 {
        return Ok(1);
    }

    let n = nstmts(m, d) as usize;
    let a = m.mem.alloc(n * 4);
    m.mem.set_i32(s + stack::CTXT_A, a);
    let a = m.mem.alloc(n * 4);
    m.mem.set_i32(s + stack::CTXT_B, a);
    let a = m.mem.alloc(n * 4);
    m.mem.set_i32(s + stack::CTXT_C, a);
    let a = m.mem.alloc(n * 4);
    m.mem.set_i32(s + stack::CTXT_D, a);
    let a = m.mem.alloc(n);
    m.mem.set_i32(s + stack::CTXT_E, a);
    let a = m.mem.alloc(n);
    m.mem.set_i32(s + stack::CTXT_F, a);

    let all = [stack::CTXT_A, stack::CTXT_B, stack::CTXT_C, stack::CTXT_D, stack::CTXT_E, stack::CTXT_F];
    if all.iter().all(|&at| m.mem.i32(s + at) != 0) {
        return Ok(1);
    }

    for at in all {
        let p = m.mem.i32(s + at);
        if p != 0 {
            m.mem.free(p);
        }
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `chksyncsflags`.
pub fn chksyncsflags(m: &mut Machine, d: Ref) -> R<i32> {
    let s = stk(m, d);
    let base = m.mem.i32(vrs(m, d) + vars::FENCE_BASE);
    let b3 = base.wrapping_sub(3);

    let mut i: i8 = 0;
    while i32::from(i) < nstmts(m, d) {
        let mut t = m.mem.i32(s + stack::SPINE_R);

        while t != 0 {
            let node = t;

            if m.mem.i32(s + stack::CTXT_ARG) != 0
                && ((word(m, node, b3) & 2) != 0
                    || (word(m, node, 0) & 1) != 0
                    || (word(m, node, b3) & 1) != 0
                    || (word(m, node, 0) & !3) != 0
                    || (word(m, node, b3) & !3) != 0)
            {
                if checkInterrupt(m, d)? != 0 {
                    m.mem.set_i32(s + stack::CTXT_ARG, 0);
                }

                if m.mem.i32(s + stack::CTXT_ARG) != 0 {
                    m.mem.set_i32(s + stack::CTXT_CLEARED, 1);
                    return Ok(0);
                }
            }

            let w = word(m, node, b3);
            set_word(m, node, b3, w & !2);
            let w = word(m, node, 0);
            set_word(m, node, 0, w & !1);
            let w = word(m, node, b3);
            set_word(m, node, b3, w & !1);
            let w = word(m, node, 0);
            set_word(m, node, 0, w & 3);
            let w = word(m, node, b3);
            set_word(m, node, b3, w & 3);

            t = VLSYNC(m, t, i)?;
        }
        i = i.wrapping_add(1);
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `vclrctxt`.
pub fn vclrctxt(m: &mut Machine, d: Ref, unused: i32) -> R<i32> {
    let s = stk(m, d);
    let base = m.mem.i32(vrs(m, d) + vars::FENCE_BASE);

    let _ = unused;

    let mut i: i8 = 0;
    while i32::from(i) < nstmts(m, d) {
        let mut t = m.mem.i32(s + stack::SPINE_R);

        while t != 0 {
            let mut j: i8 = 0;
            while i32::from(j) < nstmts(m, d) {
                let node = t;
                let jj = i32::from(j);

                if (word(m, node, base.wrapping_add(jj)) & 1) == 0 {
                    let w = word(m, node, 3 + jj);
                    set_word(m, node, 3 + jj, w & 3);
                    let w = word(m, node, base.wrapping_add(jj));
                    set_word(m, node, base.wrapping_add(jj), w & 3);
                    m.mem.set_i32(s + stack::CTXT_CLEARED, 1);
                }
                j = j.wrapping_add(1);
            }

            t = VLSYNC(m, t, i)?;
        }
        i = i.wrapping_add(1);
    }

    Ok(1)
}

/// C: `src/delta/delta.c`, `mapsyncs`.
pub fn mapsyncs(m: &mut Machine, d: Ref, t: i32) -> R<()> {
    let s = stk(m, d);
    let base = m.mem.i32(vrs(m, d) + vars::FENCE_BASE);
    let n = absoluteSyncNum(m, d, t)?;
    let b3 = base.wrapping_sub(3);

    let w = word(m, t, b3);
    set_word(m, t, b3, w | 2);

    let map = m.mem.i32(s + stack::SYNC_MAP);
    let next = m.mem.i32(s + stack::SYNC_NEXT);
    m.mem.set_i16(map.wrapping_add(n.wrapping_mul(2)), next as i16);
    m.mem.set_i32(s + stack::SYNC_NEXT, next.wrapping_add(1));

    let mut i: i8 = 0;
    while i32::from(i) < nstmts(m, d) {
        'body: {
            if (word(m, t, base.wrapping_add(i32::from(i))) & 1) == 0 {
                break 'body;
            }

            let next = VRSYNC(m, d, t, i)?;
            if next == 0 {
                break 'body;
            }
            if (word(m, next, b3) & 2) != 0 {
                break 'body;
            }

            mapsyncs(m, d, next)?;
        }
        i = i.wrapping_add(1);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `vredoctxt`.
pub fn vredoctxt(m: &mut Machine, d: Ref, arg: i32) -> R<i32> {
    let s = stk(m, d);

    m.mem.set_i32(s + stack::CTXT_DONE, 0);
    m.mem.set_i32(s + stack::CTXT_CLEARED, 0);
    m.mem.set_i32(s + stack::CTXT_ARG, arg);

    chksyncsflags(m, d)?;

    if vclrctxt(m, d, arg)? == 0 {
        return Ok(0);
    }

    if arg != 0 && m.mem.i32(s + stack::CTXT_CLEARED) == 0 {
        let logio = m.mem.i32(d + state::LOGIO);
        let lf = i32::from(m.mem.i8(logio + 4));
        let fmt = m.lit(b"The delta is correct.\n");
        vf_printf(m, d, lf, 1, fmt, &[])?;
    }

    m.mem.set_i32(s + stack::CTXT_DONE, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `reset_field`.
pub fn reset_field(m: &mut Machine, f: Ref) -> R<()> {
    if m.mem.i16(f + loc::KIND) >= 0 {
        m.mem.set_i16(f + loc::FIELD, -1);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `push_ptr`.
pub fn push_ptr(m: &mut Machine, d: Ref, p: i32) -> R<i32> {
    let v = vrs(m, d);

    let count = m.mem.i32(v + vars::PTR_COUNT);
    if count >= 999 {
        return Ok(0);
    }

    set_word(m, v + vars::PTR_STACK, count, p);
    m.mem.set_i32(v + vars::PTR_COUNT, count.wrapping_add(1));
    Ok(1)
}

/// C: `src/delta/delta.c`, `ret_ptr_active_record`.
pub fn ret_ptr_active_record(m: &mut Machine, d: Ref) -> R<i32> {
    let v = vrs(m, d);

    if m.mem.i32(v + vars::PTR_COUNT) <= 0 {
        return Ok(0);
    }

    let count = m.mem.i32(v + vars::ACTIVE_RECORD);
    m.mem.set_i32(v + vars::PTR_COUNT, count);
    let count = count.wrapping_sub(1);
    m.mem.set_i32(v + vars::PTR_COUNT, count);
    let rec = word(m, v + vars::PTR_STACK, count);
    m.mem.set_i32(v + vars::ACTIVE_RECORD, rec);
    Ok(1)
}

/// C: `src/delta/delta.c`, `throwDeltaErrorNow`.
pub fn throwDeltaErrorNow(m: &mut Machine, d: Ref) -> R<()> {
    let v = vrs(m, d);
    m.mem.set_i32(v + vars::ERROR_THROWN, 1);
    Ok(())
}

/// C: `src/delta/delta.c`, `vnspop`.
pub fn vnspop(m: &mut Machine, d: Ref, out: Ref) -> R<()> {
    let s = stk(m, d);
    let depth = i32::from(m.mem.i8(s + stack::NAMES_DEPTH));
    let slot = m.mem.i32(s + stack::NAMES).wrapping_add(depth.wrapping_mul(8));

    m.mem.set_i16(out + operand::KIND, m.mem.i16(slot + 4));
    m.mem.set_i8(out + 6, 0);

    match m.mem.i16(out + operand::KIND) {
        DK_UBYTE | DK_SHORT | DK_LONG | DK_SHORT2 | DK_FIXED => {
            m.mem.set_i32(out + operand::PTR, slot);
        }
        _ => {}
    }

    let depth = m.mem.i8(s + stack::NAMES_DEPTH);
    m.mem.set_i8(s + stack::NAMES_DEPTH, depth.wrapping_sub(1));
    Ok(())
}

/// C: `src/delta/delta.c`, `vpush_var`.
pub fn vpush_var(m: &mut Machine, d: Ref, v: Ref) -> R<()> {
    let s = stk(m, d);
    let kind = m.mem.i16(v + operand::KIND);

    let size = if kind == DK_SYNC || kind == DK_FIXED {
        4
    } else if kind == DK_SHORT2 {
        2
    } else if kind <= DK_SHORT2 {
        stmt_length(m, i32::from(kind))?
    } else if kind <= DK_SHORT {
        4
    } else if kind == DK_UBYTE {
        1
    } else {
        stmt_length(m, i32::from(kind))?
    };

    let pad = (size.wrapping_sub(1) & !1) | 1;
    let step = m.mem.i32(s + stack::SIZE_AC).wrapping_add(pad).wrapping_add(1);

    bs_room(m, d, s, step)?;
    let top = m.mem.i32(s + stack::TOP).wrapping_sub(step);
    m.mem.set_i32(s + stack::TOP, top);
    let slot = m.mem.i32(s + stack::TOP);
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_sub(step);
    m.mem.set_i32(s + stack::LIMIT, limit);

    m.mem.set_u8(slot, 2);
    m.mem.set_i16(slot + 2, m.mem.i16(v + operand::KIND));
    m.mem.set_i32(slot + 8, size);
    m.mem.set_i32(slot + 4, m.mem.i32(v + operand::PTR));

    let size_ac = m.mem.i32(s + stack::SIZE_AC);
    let src = m.mem.i32(v + operand::PTR);
    m.mem.copy(slot.wrapping_add(size_ac), src, pad.wrapping_add(1) as u32 as usize);
    Ok(())
}
