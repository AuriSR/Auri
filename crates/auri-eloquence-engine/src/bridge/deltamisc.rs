//! Translated from `src/eci/bridge/eci_deltamisc.c`.

use crate::bridge::*;
use crate::delta::layout::{fielddesc, operand, owner, stack, state, stmt, tpos, vars, DK_LONG, DK_SHORT2};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `VARS_1128(d)`
const VARS_1128: i32 = 0x1128;

const UNDEF: i32 = 0x8000_0001_u32 as i32;

/// `NODE(n)[k]`: `((const int32_t *)n)[k]`
fn word(m: &Machine, n: i32, k: i32) -> i32 {
    m.mem.i32(n.wrapping_add(k.wrapping_mul(4)))
}

/// `EVV_AT(delta_vars *, d->vars)->fence_base`
fn fence_base(m: &Machine, d: Ref) -> i32 {
    let v = m.mem.i32(d + state::VARS);
    m.mem.i32(v + vars::FENCE_BASE)
}

/// `&vstmtbl[f]`
fn stmt_at(m: &mut Machine, f: i32) -> R<Ref> {
    Ok(vstmtbl(m)?.wrapping_add(f.wrapping_mul(stmt::SIZE)))
}

/// `e->fields[i].kind`
fn field_kind(m: &Machine, e: Ref, i: i32) -> i16 {
    let fields = m.mem.i32(e + stmt::FIELDS);
    m.mem.i16(fields.wrapping_add(i.wrapping_mul(fielddesc::SIZE)) + fielddesc::KIND)
}

/// `get(TFLDS(at))`
fn get_field(m: &mut Machine, e: Ref, fld: i32, at: i32) -> R<Ref> {
    let t = TFLDS(m, at)?;
    stmt_get(m, e, fld, t)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `ccode_misc_new`.
pub fn ccode_misc_new(m: &mut Machine, d: Ref) -> R<()> {
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_u8(v + vars::RETURN_CODE, 0xff);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `ccode_misc_delete`.
pub fn ccode_misc_delete(m: &mut Machine) -> R<()> {
    let _ = m;
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `noop1`.
pub fn noop1(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `code_end`.
pub fn code_end(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `goto_1`.
pub fn goto_1(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `c_code`.
pub fn c_code(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `call`.
pub fn call(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `call2`.
pub fn call2(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `execcmd`.
pub fn execcmd(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `startcmd`.
pub fn startcmd(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `startstmt`.
pub fn startstmt(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `startstmt_e`.
pub fn startstmt_e(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `startstmt_l`.
pub fn startstmt_l(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `tag`.
pub fn tag(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `tag_e`.
pub fn tag_e(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `tag_l`.
pub fn tag_l(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `nullines`.
pub fn nullines(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `nullines_l`.
pub fn nullines_l(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `fail`.
pub fn fail(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `halt`.
pub fn halt(m: &mut Machine, d: Ref) -> R<()> {
    let _ = d;
    Err(m.fault("halt: C ends the program with exit(0)"))
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `abort_1`.
pub fn abort_1(m: &mut Machine, d: Ref) -> R<()> {
    let _ = d;
    Err(m.fault("abort_1: C ends the program with exit(5)"))
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `prt_tvar`.
pub fn prt_tvar(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `etiwinMainDLL`.
pub fn etiwinMainDLL(m: &mut Machine, d: Ref, argc: i32, argv: Ref) -> R<i32> {
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::ARGC, argc.wrapping_sub(1));
    if argc > 1 {
        let a1 = m.mem.i32(argv + 4);
        m.mem.set_i32(o + owner::ARGV, a1);
    } else {
        m.mem.set_i32(o + owner::ARGV, 0);
    }

    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + VARS_1128, 0);

    let o = m.mem.i32(d + state::OWNER);
    let oargc = m.mem.i32(o + owner::ARGC);
    let oargv = m.mem.i32(o + owner::ARGV);
    if vcmdinit(m, d, oargc, oargv)? == 0 {
        return Ok(0);
    }
    if vinitrun(m, d)? == 0 {
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `etiwinMain`.
pub fn etiwinMain(m: &mut Machine, d: Ref, argc: i32, argv: Ref) -> R<i32> {
    let o = m.mem.i32(d + state::OWNER);

    m.mem.set_i32(o + owner::ARGC, argc.wrapping_sub(1));
    if argc > 1 {
        m.mem.set_i32(o + owner::ARGV, argv.wrapping_add(4));
    } else {
        m.mem.set_i32(o + owner::ARGV, 0);
    }

    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + VARS_1128, 0);

    let oargc = m.mem.i32(o + owner::ARGC);
    let oargv = m.mem.i32(o + owner::ARGV);
    if vcmdinit(m, d, oargc, oargv)? == 0 {
        return Ok(1);
    }
    if vinitrun(m, d)? == 0 {
        return Ok(1);
    }

    let l = delta_lang_of(m, d)?;
    lang_proc(m, l, "DeltaProc_main", d)?;
    vcmdend(m, d, 0)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `dtSetErrorCallback`.
pub fn dtSetErrorCallback(m: &mut Machine, d: Ref, fn_: Ref) -> R<i32> {
    logicalIOSetErrorCallback(m, d, fn_)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `vsetsc`.
#[allow(non_snake_case)]
pub fn vsetsc(m: &mut Machine, d: Ref, fromStart: i32, unused: i32, table: Ref, idx: u8, bits: i32) -> R<()> {
    let _ = unused;

    let at = if fromStart != 0 { 3 + i32::from(idx) } else { fence_base(m, d).wrapping_add(i32::from(idx)) };

    let p = table.wrapping_add(at.wrapping_mul(4));
    let old = m.mem.i32(p);
    m.mem.set_i32(p, (old & 3) | bits);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `dictinit`.
fn dictinit(m: &mut Machine, d: Ref, entry: Ref, is_action: i32, index: i32) -> R<i32> {
    let rec = entry;
    let st = i32::from(m.mem.u8(rec + 8));
    let e = stmt_at(m, st)?;
    let kind = i32::from(field_kind(m, e, 0));
    let mut width = 0i32;
    let mut value = [0u8; 4];

    match kind {
        -1 => width = 1,
        -2 => width = 2,
        -3 => {
            width = 4;
            value[0] = 0x01;
            value[3] = 0x80;
        }
        -4 => {
            width = 2;
            value[1] = 0x80;
            value[0] = 0x01;
        }
        _ => {}
    }

    for i in 0..width {
        m.mem.set_u8(rec + 0x19 + i, value[i as usize]);
    }
    m.mem.set_u8(rec + 0x18, width as u8);

    let stores = if is_action != 0 { m.mem.i32(d + state::ACT_STORE) } else { m.mem.i32(d + state::SET_STORE) };
    let p = m.mem.i32(stores.wrapping_add(index.wrapping_mul(4)));
    let at = delta_low_at(m, p)?;
    m.mem.set_i32(rec + 4, at);

    Ok(1)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `vdictinit`.
pub fn vdictinit(m: &mut Machine, d: Ref) -> R<i32> {
    if m.mem.i16(d + state::NSETS) == 0 && m.mem.i16(d + state::NACTIONS) == 0 {
        return Ok(1);
    }

    let mut i = 0i32;
    while i < i32::from(m.mem.i16(d + state::NSETS)) {
        let sets = m.mem.i32(d + state::SETS);
        if dictinit(m, d, sets.wrapping_add(i * 0x24), 0, i)? == 0 {
            return Ok(0);
        }
        i += 1;
    }

    let mut i = 0i32;
    while i < i32::from(m.mem.i16(d + state::NACTIONS)) {
        let table = m.mem.i32(d + state::ACT_TABLE);
        if dictinit(m, d, table.wrapping_add(i * 0x28), 1, i)? == 0 {
            return Ok(0);
        }
        i += 1;
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `durcalc`.
pub fn durcalc(m: &mut Machine, d: Ref, a: Ref, b: Ref, f: i8, cache: Ref, direct: i32) -> R<i32> {
    if direct != 0 {
        return dur2(m, d, a, b, f, 0);
    }

    let mark = m.mem.stack_mark();
    let was_l = m.mem.stack_alloc(tpos::SIZE as usize);
    let was_r = m.mem.stack_alloc(tpos::SIZE as usize);
    m.mem.fill(was_l, 0, tpos::SIZE as usize);
    m.mem.fill(was_r, 0, tpos::SIZE as usize);

    m.mem.set_i32(was_l + tpos::NODE, m.mem.i32(cache));
    m.mem.set_i32(was_l + tpos::OFFSET, 0);
    m.mem.set_u8(was_l + tpos::FLAGS, 1);

    m.mem.set_i32(was_r + tpos::NODE, m.mem.i32(cache + 4));
    m.mem.set_i32(was_r + tpos::OFFSET, 0);
    m.mem.set_u8(was_r + tpos::FLAGS, 1);

    let c2 = m.mem.i32(cache + 8);
    let to_b = dur2(m, d, was_r, b, f, 1)?;
    let to_a = dur2(m, d, was_l, a, f, 1)?;
    let v = c2.wrapping_add(to_b).wrapping_sub(to_a);

    let b_off = m.mem.i32(b + tpos::OFFSET);
    let a_off = m.mem.i32(a + tpos::OFFSET);
    m.mem.set_i32(cache + 8, v.wrapping_sub(b_off).wrapping_add(a_off));
    m.mem.set_i32(cache, m.mem.i32(a + tpos::NODE));
    m.mem.set_i32(cache + 4, m.mem.i32(b + tpos::NODE));

    m.mem.stack_release(mark);
    Ok(v)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `firstdefd`.
pub fn firstdefd(m: &mut Machine, d: Ref, f: i8, t: i32, st: u8, back: i32) -> R<i32> {
    let fi = i32::from(f);
    let e = stmt_at(m, fi)?;
    let walkable = m.mem.u8(e + stmt::WALKABLE);
    let base = fence_base(m, d);
    let mut at = t;

    loop {
        let mut undefined = false;

        if at != 0 && (m.mem.i32(at) & 2) != 0 {
            if (word(m, at, base.wrapping_add(i32::from(st))) & 1) != 0 {
                return Ok(at);
            }

            at = if back != 0 { word(m, at, base.wrapping_add(fi)) & !3 } else { word(m, at, 3 + fi) & !3 };

            continue;
        }

        match field_kind(m, e, 0) {
            DK_LONG => {
                undefined = at != 0 && walkable != 0 && {
                    let p = get_field(m, e, 0, at)?;
                    m.mem.i32(p) == 0
                };
            }

            DK_SHORT2 => {
                undefined = at != 0 && walkable != 0 && {
                    let p = get_field(m, e, 0, at)?;
                    m.mem.i16(p) == 0
                };
            }

            _ => {}
        }

        if !undefined {
            return Ok(t);
        }

        at = if back != 0 { m.mem.i32(at + 4) & !3 } else { m.mem.i32(at) & !3 };
    }
}

fn read_value(m: &mut Machine, e: Ref, fld: i32, at: i32) -> R<Option<i32>> {
    let kind = {
        let fields = m.mem.i32(e + stmt::FIELDS);
        m.mem.i16(fields.wrapping_add(fld.wrapping_mul(fielddesc::SIZE)) + fielddesc::KIND)
    };
    if kind == DK_LONG {
        let p = get_field(m, e, fld, at)?;
        return Ok(Some(m.mem.i32(p)));
    }
    if kind == DK_SHORT2 {
        let p = get_field(m, e, fld, at)?;
        let mut v = i32::from(m.mem.i16(p));
        if v == -32767 {
            v = UNDEF;
        }
        return Ok(Some(v));
    }
    Ok(None)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `val_expr2`.
#[allow(clippy::too_many_arguments)]
pub fn val_expr2(m: &mut Machine, d: Ref, p: Ref, st: i8, fld: u8, which: i32, mode: i32, out: Ref) -> R<i32> {
    let s = m.mem.i32(d + state::STACK);
    let base = fence_base(m, d);
    let f = m.mem.i8(p + tpos::FIELD);
    let fi = i32::from(f);
    let sti = i32::from(st);
    let fldi = i32::from(fld);
    let e = stmt_at(m, sti)?;
    let direct: i32;
    let mut l = 0i32;
    let mut r = 0i32;
    let mut lval = UNDEF;
    let mut rval = 0i32;

    m.mem.set_i32(out, 0);

    let sel = if which != 0 {
        which
    } else if m.mem.i32(e + stmt::UNKNOWN_3C) as i8 != 0 {
        let ef = stmt_at(m, fi)?;
        m.mem.i32(ef + stmt::GEN_SEL)
    } else {
        0
    };

    if mode == 9 {
        direct = 1;
        let mode = vnormalize(m, d, p)?;

        match mode {
            0 | 1 => return Ok(UNDEF),

            2 => {
                let node = m.mem.i32(p + tpos::NODE);
                if m.mem.i32(p + tpos::OFFSET) < 0 {
                    let t = word(m, node, 3 + fi) & !3;
                    let lt = m.mem.i32(t) & !3;
                    l = gcql(m, d, lt, st, f)?;
                    let node = m.mem.i32(p + tpos::NODE);
                    r = gcqr(m, d, node, st, f)?;
                } else {
                    let t = word(m, node, base.wrapping_add(fi)) & !3;
                    l = gcql(m, d, node, st, f)?;
                    let rt = word(m, t, 1) & !3;
                    r = gcqr(m, d, rt, st, f)?;
                }
            }

            4 => {
                let node = m.mem.i32(p + tpos::NODE);
                l = gcql(m, d, node, st, f)?;
                let node = m.mem.i32(p + tpos::NODE);
                r = gcqr(m, d, node, st, f)?;
            }

            3 => {
                let node = m.mem.i32(p + tpos::NODE);
                let rm = rmost(m, d, f, node)?;
                let rr = firstdefd(m, d, f, rm, st as u8, 0)?;
                let node = m.mem.i32(p + tpos::NODE);
                let lm = lmost(m, d, f, node)?;
                let ll = firstdefd(m, d, f, lm, st as u8, 1)?;

                l = gcql(m, d, ll, st, f)?;
                r = gcqr(m, d, rr, st, f)?;
            }

            _ => {}
        }
    } else {
        direct = 0;
        let el = m.mem.i32(s + stack::EXPR_L);
        l = m.mem.i32(el.wrapping_add(sti.wrapping_mul(4)));
        let er = m.mem.i32(s + stack::EXPR_R);
        r = m.mem.i32(er.wrapping_add(sti.wrapping_mul(4)));
    }

    let mut at = l;
    while at != r {
        if at == 0 || (m.mem.i32(at) & 2) == 0 {
            return Err(m.fault("val_expr2: a node between the ends that is no mark (C hangs)"));
        }

        at = word(m, at, base.wrapping_add(sti)) & !3;

        let v = read_value(m, e, fldi, at)?.unwrap_or(0);

        if lval == UNDEF {
            lval = v;
        } else if lval != v {
            return Ok(UNDEF);
        }

        at = word(m, at, 1) & !3;
    }

    if lval != UNDEF {
        return Ok(lval);
    }

    let mark = m.mem.stack_mark();
    let lpos = m.mem.stack_alloc(tpos::SIZE as usize);
    let rpos = m.mem.stack_alloc(tpos::SIZE as usize);
    m.mem.fill(lpos, 0, tpos::SIZE as usize);
    m.mem.fill(rpos, 0, tpos::SIZE as usize);
    m.mem.set_i32(lpos + tpos::OFFSET, 0);
    m.mem.set_u8(lpos + tpos::FLAGS, 1);
    m.mem.set_i32(rpos + tpos::OFFSET, 0);
    m.mem.set_u8(rpos + tpos::FLAGS, 1);

    let mut at = l;
    while at != 0 && (m.mem.i32(at) & 2) != 0 {
        at = word(m, at, 3 + sti) & !3;
    }

    if at != 0 {
        let t = word(m, at, 1) & !3;

        if (word(m, t, base.wrapping_add(fi)) & 1) != 0 {
            m.mem.set_i32(lpos + tpos::NODE, t);
        } else {
            let n = vgetsc(m, d, 0, 1, t, f as u8)?;
            m.mem.set_i32(lpos + tpos::NODE, n);
        }

        if let Some(v) = read_value(m, e, fldi, at)? {
            lval = v;
        }
    }

    let mut at2 = r;
    while at2 != 0 && (m.mem.i32(at2) & 2) != 0 {
        at2 = word(m, at2, base.wrapping_add(sti)) & !3;
    }

    if at2 != 0 {
        let t = m.mem.i32(at2) & !3;

        if (word(m, t, base.wrapping_add(fi)) & 1) != 0 {
            m.mem.set_i32(rpos + tpos::NODE, t);
        } else {
            let n = vgetsc(m, d, 1, 1, t, f as u8)?;
            m.mem.set_i32(rpos + tpos::NODE, n);
        }

        if let Some(v) = read_value(m, e, fldi, at2)? {
            rval = v;
        }
    }

    let cache = |m: &Machine, field: i32| -> Ref { m.mem.i32(s + field).wrapping_add(sti.wrapping_mul(3).wrapping_mul(4)) };

    if at != 0 && at2 != 0 {
        let ca = cache(m, stack::DUR_CACHE_A);
        let span = durcalc(m, d, lpos, rpos, f, ca, direct)?;

        if span != 0 && span != UNDEF {
            m.mem.set_i32(out, 1);

            let cb = cache(m, stack::DUR_CACHE_B);
            let mut into = durcalc(m, d, lpos, p, f, cb, direct)?;
            if into == UNDEF {
                into = 0;
            }

            m.mem.stack_release(mark);
            let v = lval.wrapping_add(into.wrapping_mul(1000).wrapping_div(span).wrapping_mul(rval.wrapping_sub(lval)).wrapping_div(1000));
            return Ok(v);
        }

        m.mem.stack_release(mark);
        return Ok(match sel {
            -1 => lval,
            0 => lval.wrapping_add(rval) / 2,
            1 => rval,
            _ => UNDEF,
        });
    }

    if at != 0 {
        let cb = cache(m, stack::DUR_CACHE_B);
        let span = durcalc(m, d, lpos, p, f, cb, direct)?;

        m.mem.stack_release(mark);
        if span != 0 && span != UNDEF {
            return Ok(UNDEF);
        }
        return Ok(lval);
    }

    if at2 != 0 {
        let cc = cache(m, stack::DUR_CACHE_C);
        let span = durcalc(m, d, p, rpos, f, cc, direct)?;

        m.mem.stack_release(mark);
        if span != 0 && span != UNDEF {
            return Ok(UNDEF);
        }
        return Ok(rval);
    }

    m.mem.stack_release(mark);
    Ok(0xffff_8001_u32 as i32)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `val_expr`.
pub fn val_expr(m: &mut Machine, d: Ref, p: Ref, st: i8, fld: u8, which: i32) -> R<i32> {
    let mark = m.mem.stack_mark();
    let worked_out = m.mem.stack_alloc(4);
    m.mem.set_i32(worked_out, 0);

    let v = val_expr2(m, d, p, st, fld, which, 9, worked_out)?;
    m.mem.stack_release(mark);
    Ok(v)
}

/// C: `src/eci/bridge/eci_deltamisc.c`, `val_expr1`.
pub fn val_expr1(m: &mut Machine, d: Ref, loc: Ref, st: u8, fld: u8) -> R<()> {
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(4);
    let src = m.mem.stack_alloc(operand::SIZE as usize);
    let dst = m.mem.stack_alloc(operand::SIZE as usize);

    let value = val_expr(m, d, d + state::LPTA, st as i8, fld, 0)?;
    m.mem.set_i32(v, value);

    if m.mem.i32(v) == UNDEF {
        reset_field(m, loc)?;
        forceErrorBacktrack(m, d)?;
    }

    m.mem.set_i32(src + operand::PTR, v);
    m.mem.set_i16(src + operand::KIND, DK_LONG);
    let e = stmt_at(m, i32::from(st))?;
    let fields = m.mem.i32(e + stmt::FIELDS);
    let flag = m.mem.i8(fields.wrapping_add(i32::from(fld).wrapping_mul(fielddesc::SIZE)) + fielddesc::FLAG);
    m.mem.set_i8(src + operand::FLAG, flag);

    vinitloc_new(m, d, dst, loc)?;
    vassign(m, d, dst, src)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vsetsc_keeps_the_bottom_two_bits() {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let v = m.mem.alloc(vars::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_i32(v + vars::FENCE_BASE, 8);
        let table = m.mem.alloc(4 * 16);

        m.mem.set_i32(table + 4 * (3 + 2), 0x0f);
        vsetsc(&mut m, d, 1, 0, table, 2, 0x100).unwrap();
        assert_eq!(m.mem.i32(table + 4 * 5), 0x103);

        m.mem.set_i32(table + 4 * (8 + 1), 0x7e);
        vsetsc(&mut m, d, 0, 0, table, 1, 0x40).unwrap();
        assert_eq!(m.mem.i32(table + 4 * 9), 0x42);
    }

    #[test]
    fn misc_commands_do_nothing_and_stops_fault() {
        let mut m = Machine::new();
        assert!(noop1(&mut m, 0).is_ok());
        assert!(prt_tvar(&mut m, 0).is_ok());
        assert!(ccode_misc_delete(&mut m).is_ok());
        assert!(halt(&mut m, 0).is_err());
        assert!(abort_1(&mut m, 0).is_err());

        let d = m.mem.alloc(state::SIZE as usize);
        let v = m.mem.alloc(vars::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        ccode_misc_new(&mut m, d).unwrap();
        assert_eq!(m.mem.u8(v + vars::RETURN_CODE), 0xff);
    }
}
