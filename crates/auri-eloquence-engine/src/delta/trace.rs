//! Translated from `src/delta/delta_trace.c`.

use crate::bridge::{checkInterrupt, cleanLiteral, field_value, logicalFileName, logicalFileOpen, vf_getc, vf_puts, vf_ungetc};
use crate::delta::layout::{fielddesc, frame, loc as dloc, operand, owner, stack, state, stmt, tpos, vars, DK_LONG, DK_SHORT, DK_SHORT2, DK_UBYTE};
use crate::delta::{
    absoluteSyncNum, chk_itok, forceErrorBacktrack, getDeltaStackVBot, reset_field, setDeltaStackVBot, strcat, strcmp, strcpy, vinitflds,
    vinitloc_new, vprt_range, vpush_var, vstmtbl, STMTYP, TFLDS,
};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const VPRT_BUF: usize = 0x50;

const VLOC_LONG: i16 = -3;
const VLOC_SHORT: i16 = -4;
const VLOC_NODE: i16 = -6;

const VLOC_NO_FIELD: i16 = 0xff;

const VARS_LANG_TABLE: i32 = 0x11e4;

/// `sprintf(out, "%d", v)`
fn sprintf_d(m: &mut Machine, out: Ref, v: i32) {
    let text = format!("{v}");
    m.mem.set_cstr(out, text.as_bytes());
}

fn atol(m: &Machine, s: Ref) -> i32 {
    let text = m.mem.cstr(s);
    let mut i = 0;
    while i < text.len() && matches!(text[i], b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut neg = false;
    if i < text.len() && (text[i] == b'+' || text[i] == b'-') {
        neg = text[i] == b'-';
        i += 1;
    }
    let mut v: i64 = 0;
    while i < text.len() && text[i].is_ascii_digit() {
        v = v * 10 + (text[i] - b'0') as i64;
        if v > i32::MAX as i64 + 1 {
            v = i32::MAX as i64 + 1;
        }
        i += 1;
    }
    let v = if neg { -v } else { v };
    v.clamp(i32::MIN as i64, i32::MAX as i64) as i32
}

fn atoi(m: &Machine, s: Ref) -> i32 {
    atol(m, s)
}

/// `&vstmtbl[st]`
fn stmt_at(m: &mut Machine, st: i32) -> R<Ref> {
    Ok(vstmtbl(m)? + st * stmt::SIZE)
}

/// C: `src/delta/delta_trace.c`, `getbksl`.
pub fn getbksl(m: &mut Machine, d: Ref, f: i32) -> R<i8> {
    let mut c = vf_getc(m, d, f)?;
    let mut v: i32 = 0;

    if c >= b'0' as i32 && c <= b'7' as i32 {
        while c >= b'0' as i32 && c <= b'7' as i32 {
            v = v.wrapping_mul(8).wrapping_add(c - b'0' as i32);
            c = vf_getc(m, d, f)?;
        }
        vf_ungetc(m, d, f)?;
        return Ok(v as i8);
    }

    if c == b'x' as i32 || c == b'X' as i32 {
        loop {
            c = vf_getc(m, d, f)?;
            let adjust: i32 = if c >= b'0' as i32 && c <= b'9' as i32 {
                -(b'0' as i32)
            } else if c >= b'a' as i32 && c <= b'f' as i32 {
                -(b'a' as i32 - 10)
            } else if c >= b'A' as i32 && c <= b'F' as i32 {
                -(b'A' as i32 - 10)
            } else {
                break;
            };
            v = v.wrapping_mul(16).wrapping_add(c).wrapping_add(adjust);
        }
        vf_ungetc(m, d, f)?;
        return Ok(v as i8);
    }

    v = match c {
        0x61 => 7,  // 'a'
        0x62 => 8,  // 'b'
        0x66 => 12, // 'f'
        0x6e => 10, // 'n'
        0x72 => 13, // 'r'
        0x74 => 9,  // 't'
        0x76 => 11, // 'v'
        _ => c,
    };
    Ok(v as i8)
}

/// C: `src/delta/delta_trace.c`, `getnum` (static).
fn getnum(m: &mut Machine, d: Ref, f: i32, buf: Ref) -> R<i8> {
    let mut buf = buf;
    let mut started = false;

    loop {
        let c = vf_getc(m, d, f)?;

        if c == 10 {
            m.mem.set_i8(buf, 0);
            return Ok(c as i8);
        }
        if c == -1 || c == 0 {
            m.mem.set_i8(buf, 0);
            return Ok(0);
        }
        if c == b' ' as i32 {
            if !started {
                continue;
            }
            m.mem.set_i8(buf, 0);
            return Ok(c as i8);
        }
        m.mem.set_i8(buf, c as i8);
        buf = buf.wrapping_add(1);
        started = true;
    }
}

/// The bytes a caller of [`read_token`] has for the token.
const TOKEN_BUF: usize = 40;

/// C: `src/delta/delta_trace.c`, `read_token`.
fn read_token(m: &mut Machine, d: Ref, st: u8, f: i32, buf: Ref) -> R<i8> {
    let end = buf + TOKEN_BUF as i32 - 2;
    let mut buf = buf;
    let e = stmt_at(m, st as i32)?;
    let kind = STMTYP(m, st as i8)?;
    let whole = m.mem.i32(e + stmt::WHOLE_TOKEN) == 1;
    let numeric = kind == DK_SHORT2 || kind == DK_LONG;
    let mut quoted = false;
    let mut started = false;

    loop {
        let mut ch: i32;
        let mut plain = true;

        ch = vf_getc(m, d, f)?;
        if ch == b'\\' as i32 {
            ch = getbksl(m, d, f)? as i32;
            plain = false;
        }

        let mark0 = m.mem.u8(e + stmt::MARKS) as i8 as i32;
        let mark1 = m.mem.u8(e + stmt::MARKS + 1) as i8 as i32;

        if plain && ch == 10 {
            if quoted {
                if !whole {
                    return Ok(0);
                }
                m.mem.set_i8(buf, mark0 as i8);
                buf = buf.wrapping_add(1);
                m.mem.set_i8(buf, 0);
                return Ok(m.mem.i8(buf.wrapping_sub(1)));
            }
            m.mem.set_i8(buf, 0);
            if !started {
                return Ok(ch as i8);
            }
            vf_ungetc(m, d, f)?;
            return Ok(m.mem.i8(buf.wrapping_sub(1)));
        }

        if plain && (ch == -1 || ch == 0) {
            m.mem.set_i8(buf, 0);
            return Ok(0);
        }

        if plain && ch == mark0 {
            if !quoted {
                quoted = true;
                continue;
            }
            if ch != mark1 {
                return Ok(0);
            }
            m.mem.set_i8(buf, 0);
            return Ok(m.mem.i8(buf.wrapping_sub(1)));
        }

        if plain && ch == mark1 {
            if !quoted {
                return Ok(0);
            }
            m.mem.set_i8(buf, 0);
            return Ok(m.mem.i8(buf.wrapping_sub(1)));
        }

        if plain && ch == b' ' as i32 && !whole && !quoted {
            if !started {
                continue;
            }
            m.mem.set_i8(buf, 0);
            return Ok(ch as i8);
        }

        if buf >= end {
            // C writes on, over what is after the buffer.
            m.delta_run_give_up();
            m.mem.set_i8(buf, 0);
            return Ok(0);
        }
        m.mem.set_i8(buf, ch as i8);
        buf = buf.wrapping_add(1);
        if numeric || !whole {
            started = true;
            continue;
        }
        if quoted {
            continue;
        }
        m.mem.set_i8(buf, 0);
        return Ok(m.mem.i8(buf.wrapping_sub(1)));
    }
}

/// C: `src/delta/delta_trace.c`, `print_lit`.
pub fn print_lit(m: &mut Machine, d: Ref, lf: i32, s: Ref) -> R<()> {
    vf_puts(m, d, lf, s, 1)?;
    Ok(())
}

/// C: `src/delta/delta_trace.c`, `vprt_var`.
pub fn vprt_var(m: &mut Machine, d: Ref, lf: i32, loc: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(VPRT_BUF);

    match m.mem.i16(loc + dloc::KIND) {
        VLOC_LONG => {
            let v = m.mem.i32(loc + dloc::VALUE);
            sprintf_d(m, buf, v);
            vf_puts(m, d, lf, buf, 1)?;
        }

        VLOC_SHORT => {
            let v = m.mem.i16(loc + dloc::FIELD) as i32;
            sprintf_d(m, buf, v);
            vf_puts(m, d, lf, buf, 1)?;
        }

        VLOC_NODE => {
            let value = m.mem.i32(loc + dloc::VALUE);
            if value == 0 {
                let s = m.lit(b"NULL");
                vf_puts(m, d, lf, s, 1)?;
            } else if value == 1 {
                let s = m.lit(b"dangling");
                vf_puts(m, d, lf, s, 1)?;
            } else {
                let n = absoluteSyncNum(m, d, value)?;
                sprintf_d(m, buf, n);
                vf_puts(m, d, lf, buf, 1)?;
            }
        }

        _ => {
            if m.mem.i16(loc + dloc::FIELD) == VLOC_NO_FIELD {
                m.mem.stack_release(mark);
                return Ok(());
            }
            let kind = m.mem.i16(loc + dloc::KIND) as i32;
            let field = m.mem.i16(loc + dloc::FIELD) as i32;
            disptok(m, d, loc + dloc::VALUE, kind, field, buf)?;
            if m.mem.i8(buf) == b'\\' as i8 {
                cleanLiteral(m, buf, 0, 0)?;
            }
            vf_puts(m, d, lf, buf, 1)?;
        }
    }
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta_trace.c`, `print_var`.
pub fn print_var(m: &mut Machine, d: Ref, lf: i32, loc: Ref) -> R<()> {
    vprt_var(m, d, lf, loc)?;
    reset_field(m, loc)
}

/// C: `src/delta/delta_trace.c`, `print_stream`.
pub fn print_stream(m: &mut Machine, d: Ref, lf: i32, stream: i32, field: i32, sep: Ref) -> R<()> {
    if vprt_range(m, d, d + state::LPTA, d + state::RPTA)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let from = m.mem.i32(d + state::LPTA + tpos::NODE);
    let to = m.mem.i32(d + state::RPTA + tpos::NODE);
    vprt_strm(m, d, lf, from, to, stream as u8, field as u8, sep)
}

/// C: `src/delta/delta_trace.c`, `vprt_strm`.
#[allow(clippy::too_many_arguments)]
pub fn vprt_strm(m: &mut Machine, d: Ref, lf: i32, from: i32, to: i32, stream: u8, field: u8, sep: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(VPRT_BUF);
    let mut from = from;

    loop {
        let stk = m.mem.i32(d + state::STACK);
        if !(from != m.mem.i32(stk + stack::SPINE_R) && from != to) {
            break;
        }
        let v = m.mem.i32(d + state::VARS);
        let fence = m.mem.i32(v + vars::FENCE_BASE).wrapping_add(stream as i32);
        let next = m.mem.i32(from.wrapping_add(fence.wrapping_mul(4))) & !3;

        if next != 0 && (m.mem.i32(next) & 2) != 0 {
            from = next;
            continue;
        }

        let tok = TFLDS(m, next)?;
        disptok(m, d, tok, stream as i32, field as i32, buf)?;
        if m.mem.i8(buf) == b'\\' as i8 {
            cleanLiteral(m, buf, 0, 0)?;
        }
        strcat(m, buf, sep)?;
        vf_puts(m, d, lf, buf, 0)?;

        from = m.mem.i32(next + 4) & !3;
    }

    let n = m.mem.strlen(sep);
    m.mem.fill(buf, 0x08, n);
    m.mem.set_i8(buf + n as i32, 0);
    vf_puts(m, d, lf, buf, 0)?;
    m.mem.fill(buf, b' ', n);
    vf_puts(m, d, lf, buf, 1)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta_trace.c`, `disptok`.
pub fn disptok(m: &mut Machine, d: Ref, at: Ref, stream: i32, field: i32, out: Ref) -> R<()> {
    m.mem.set_i8(out, 0);
    if at == 0 || stream < 0 || stream >= m.mem.u8(d + state::NSTMTS) as i32 {
        return Ok(());
    }
    let e = stmt_at(m, stream)?;
    if field < 0 || field >= m.mem.i32(e + stmt::NFIELDS) {
        return Ok(());
    }
    let name = field_value(m, stream as i8, at.wrapping_sub(8), field)?;
    strcpy(m, out, name)?;
    Ok(())
}

/// C: `src/delta/delta_trace.c`, `lithex`.
pub fn lithex(m: &mut Machine, in_: Ref, out: Ref, max: i32) -> R<()> {
    let _ = (in_, max);
    m.mem.set_i8(out, 0);
    Ok(())
}

/// C: `src/delta/delta_trace.c`, `open_input`.
pub fn open_input(m: &mut Machine, d: Ref, which: i32) -> R<i32> {
    let name = logicalFileName(m, d, which)?;
    let r = logicalFileOpen(m, d, name, 0)?;

    if r == 0 {
        forceErrorBacktrack(m, d)?;
    }
    Ok(r)
}

/// C: `src/delta/delta_trace.c`, `open_output`.
pub fn open_output(m: &mut Machine, d: Ref, which: i32) -> R<i32> {
    let name = logicalFileName(m, d, which)?;
    let r = logicalFileOpen(m, d, name, 1)?;

    if r == 0 {
        forceErrorBacktrack(m, d)?;
    }
    Ok(r)
}

fn clear_owner(m: &mut Machine, d: Ref) {
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i8(o + owner::UNKNOWN_14, 0);
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::UNKNOWN_1A8, 0);
}

/// C: `src/delta/delta_trace.c`, `vrd_tvar`.
pub fn vrd_tvar(m: &mut Machine, d: Ref, f: i32, v: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(40);
    let lval_at = m.mem.stack_alloc(4);
    let ival_at = m.mem.stack_alloc(4);
    let sval_at = m.mem.stack_alloc(2);
    let bval_at = m.mem.stack_alloc(1);
    let st = m.mem.i16(v + operand::KIND) as u8;
    let fd = {
        let e = stmt_at(m, st as i32)?;
        m.mem.i32(e + stmt::FIELDS)
    };
    let names = m.mem.i32(fd + fielddesc::VALUES);
    let mut where_: Ref = 0;
    let mut lval: i32 = 0;
    let mut ival: i32 = 0;
    let mut sval: i16 = 0;
    let mut bval: u8 = 0;
    let mut c: i8 = 0;
    let mut again = true;

    while again {
        again = false;
        c = read_token(m, d, st, f, buf)?;

        if c == 0 || checkInterrupt(m, d)? != 0 {
            clear_owner(m, d);
            m.mem.stack_release(mark);
            return Ok(1);
        }
        if c == 10 {
            again = true;
            continue;
        }

        let kind = STMTYP(m, st as i8)?;
        if kind == DK_UBYTE {
            bval = 0;
            while (bval as i32) < m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                let name = m.mem.i32(names + 4 * bval as i32);
                if strcmp(m, buf, name)? == 0 {
                    break;
                }
                bval = bval.wrapping_add(1);
            }
            if bval as i32 != m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                where_ = bval_at;
            } else {
                if rdtokverr(m, d, f, st, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
                again = true;
            }
        } else if kind == DK_SHORT {
            ival = 0;
            while ival < m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                let name = m.mem.i32(names + 4 * ival);
                if strcmp(m, buf, name)? == 0 {
                    break;
                }
                ival = ival.wrapping_add(1);
            }
            if ival != m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                where_ = ival_at;
            } else {
                if rdtokverr(m, d, f, st, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
                again = true;
            }
        } else if kind == DK_LONG {
            where_ = lval_at;
            if chk_itok(m, buf)? != 0 {
                lval = atol(m, buf);
            } else {
                if rdtokverr(m, d, f, st, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
                again = true;
            }
        } else if kind == DK_SHORT2 {
            where_ = sval_at;
            if chk_itok(m, buf)? != 0 {
                sval = atoi(m, buf) as i16;
            } else {
                if rdtokverr(m, d, f, st, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
                again = true;
            }
        }
    }

    m.mem.set_i32(lval_at, lval);
    m.mem.set_i32(ival_at, ival);
    m.mem.set_i16(sval_at, sval);
    m.mem.set_u8(bval_at, bval);
    let dst = m.mem.i32(v + operand::PTR);
    vinitflds(m, d, st, dst, where_)?;

    if c != 10 && vf_getc(m, d, f)? != 10 {
        vf_ungetc(m, d, f)?;
    }
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta_trace.c`, `read_tvar`.
pub fn read_tvar(m: &mut Machine, d: Ref, f: i8, field: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, v, field)?;
    let r = if vrd_tvar(m, d, f as i32, v)? != 0 { 1 } else { 0 };
    reset_field(m, field)?;
    m.mem.stack_release(mark);
    Ok(r)
}

/// C: `src/delta/delta_trace.c`, `readErrorReport`.
pub fn readErrorReport(m: &mut Machine, d: Ref, va: &[i32]) -> R<()> {
    let _ = (m, d, va);
    Ok(())
}

/// C: `src/delta/delta_trace.c`, `var_rderr`.
pub fn var_rderr(m: &mut Machine, d: Ref, f: i32, buf: Ref) -> R<i32> {
    let _ = (m, d, f, buf);
    Ok(1)
}

/// C: `src/delta/delta_trace.c`, `dlt_rderr` (static).
fn dlt_rderr(m: &mut Machine, d: Ref, f: i32, buf: Ref) -> R<i32> {
    var_rderr(m, d, f, buf)
}

/// C: `src/delta/delta_trace.c`, `rdtokverr`.
pub fn rdtokverr(m: &mut Machine, d: Ref, f: i32, st: u8, buf: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let spelt = m.mem.stack_alloc(75);

    lithex(m, buf, spelt, 75)?;
    let deltio = m.lit(b"DELTIO");
    let fmt = m.lit(b"\"%s\" is not a token name in stream %s");
    let e = stmt_at(m, st as i32)?;
    let name = m.mem.i32(e + stmt::NAME);
    readErrorReport(m, d, &[f, deltio, fmt, spelt, name])?;
    let r = if var_rderr(m, d, f, spelt)? != 0 { 1 } else { 0 };
    m.mem.stack_release(mark);
    Ok(r)
}

/// C: `src/delta/delta_trace.c`, `vonstack`.
pub fn vonstack(m: &mut Machine, d: Ref, ctx: i32) -> R<Ref> {
    let v = m.mem.i32(d + state::VARS);
    let mut p = m.mem.i32(v + vars::BACK);

    while p != 0 {
        let act = m.mem.i32(p + 4);
        let found = m.mem.i32(act) == ctx;

        p = m.mem.i32(act + 4 * 7);
        if found {
            return Ok(m.mem.i32(p + 4));
        }
    }
    Ok(0)
}

/// C: `src/delta/delta_trace.c`, `varloc`.
pub fn varloc(m: &mut Machine, d: Ref, hi: u8, lo: u8, ctx: i32) -> R<Ref> {
    let r = ((hi as i32) << 8) | lo as i32;
    let idx = r & 0x3fff;
    let mut ctx = ctx;

    if r & 0x8000 != 0 {
        let v = m.mem.i32(d + state::VARS);
        return Ok(m.mem.i32(v + VARS_LANG_TABLE + 4 * idx));
    }

    if ctx == 0 {
        let v = m.mem.i32(d + state::VARS);
        ctx = m.mem.i32(v + vars::RUNNING);
    }
    let v = m.mem.i32(d + state::VARS);
    let act: Ref = if ctx == m.mem.i32(v + vars::RUNNING) {
        let back = m.mem.i32(v + vars::BACK);
        m.mem.i32(back + 4)
    } else {
        vonstack(m, d, ctx)?
    };
    if act == 0 {
        return Ok(0);
    }
    let table = m.mem.i32(act + 4 * 2);
    Ok(m.mem.i32(table + 4 * idx))
}

/// C: `src/delta/delta_trace.c`, `vrd_nvar`.
pub fn vrd_nvar(m: &mut Machine, d: Ref, f: i32, v: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(44);
    let mut c: i8 = 0;
    let mut again = true;

    while again {
        again = false;
        c = getnum(m, d, f, buf)?;

        if c == 0 {
            clear_owner(m, d);
            again = true;
            if var_rderr(m, d, f, buf)? != 0 {
                m.mem.stack_release(mark);
                return Ok(1);
            }
            continue;
        }

        let kind = m.mem.i16(v + operand::KIND);
        if kind == DK_LONG {
            if chk_itok(m, buf)? != 0 {
                let ptr = m.mem.i32(v + operand::PTR);
                let val = atol(m, buf);
                m.mem.set_i32(ptr, val);
            } else {
                let deltio = m.lit(b"DELTIO");
                let fmt = m.lit(b"\"%s\" is not an long integer (long)");
                readErrorReport(m, d, &[f, deltio, fmt, buf])?;
                if var_rderr(m, d, f, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
                again = true;
            }
        } else if kind == DK_SHORT2 {
            if chk_itok(m, buf)? != 0 {
                let ptr = m.mem.i32(v + operand::PTR);
                let val = atoi(m, buf) as i16;
                m.mem.set_i16(ptr, val);
            } else {
                let deltio = m.lit(b"DELTIO");
                let fmt = m.lit(b"\"%s\" is not an integer");
                readErrorReport(m, d, &[f, deltio, fmt, buf])?;
                if var_rderr(m, d, f, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
                again = true;
            }
        }
    }

    if c != 10 && vf_getc(m, d, f)? != 10 {
        vf_ungetc(m, d, f)?;
    }
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta_trace.c`, `vrd_delta`.
pub fn vrd_delta(m: &mut Machine, d: Ref, f: i32, st: u8) -> R<i32> {
    let mark = m.mem.stack_mark();
    let buf = m.mem.stack_alloc(40);
    let v = m.mem.stack_alloc(operand::SIZE as usize);
    let lval_at = m.mem.stack_alloc(4);
    let ival_at = m.mem.stack_alloc(4);
    let sval_at = m.mem.stack_alloc(2);
    let bval_at = m.mem.stack_alloc(1);
    let fd = {
        let e = stmt_at(m, st as i32)?;
        m.mem.i32(e + stmt::FIELDS)
    };

    m.mem.set_i32(v + operand::PTR, 0);
    let kind = STMTYP(m, st as i8)?;
    m.mem.set_i16(v + operand::KIND, kind);
    let flag = m.mem.i8(fd + fielddesc::FLAG);
    m.mem.set_i8(v + operand::FLAG, flag);

    let stk = m.mem.i32(d + state::STACK);
    let top = m.mem.i32(stk + stack::TOP).wrapping_sub(m.mem.i32(stk + stack::SIZE_B8));
    m.mem.set_i32(stk + stack::TOP, top);
    let stk = m.mem.i32(d + state::STACK);
    let block = m.mem.i32(stk + stack::TOP);
    let stk = m.mem.i32(d + state::STACK);
    let limit = m.mem.i32(stk + stack::LIMIT).wrapping_sub(m.mem.i32(stk + stack::SIZE_B8));
    m.mem.set_i32(stk + stack::LIMIT, limit);
    m.mem.set_i8(block + frame::KIND, 5);
    let vbot = getDeltaStackVBot(m, d)?;
    m.mem.set_i32(block + frame::VALUE, vbot);
    setDeltaStackVBot(m, d, block)?;

    loop {
        let c = read_token(m, d, st, f, buf)?;

        if c == 10 {
            m.mem.stack_release(mark);
            return Ok(0);
        }
        if checkInterrupt(m, d)? != 0 {
            m.mem.stack_release(mark);
            return Ok(1);
        }
        if c == 0 {
            clear_owner(m, d);
            m.mem.stack_release(mark);
            return Ok(1);
        }

        let kind = STMTYP(m, st as i8)?;
        if kind == DK_UBYTE {
            m.mem.set_i32(v + operand::PTR, bval_at);
            let mut bval: u8 = 0;
            m.mem.set_u8(bval_at, bval);
            while (bval as i32) < m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                let names = m.mem.i32(fd + fielddesc::VALUES);
                let name = m.mem.i32(names + 4 * bval as i32);
                if strcmp(m, buf, name)? == 0 {
                    break;
                }
                bval = bval.wrapping_add(1);
                m.mem.set_u8(bval_at, bval);
            }
            if bval as i32 == m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                let deltio = m.lit(b"DELTIO");
                let fmt = m.lit(b"\"%s\" is not a token name");
                readErrorReport(m, d, &[f, deltio, fmt, buf])?;
                if dlt_rderr(m, d, f, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
            }
        } else if kind == DK_SHORT {
            m.mem.set_i32(v + operand::PTR, ival_at);
            let mut ival: i32 = 0;
            m.mem.set_i32(ival_at, ival);
            while ival < m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                let names = m.mem.i32(fd + fielddesc::VALUES);
                let name = m.mem.i32(names + 4 * ival);
                if strcmp(m, buf, name)? == 0 {
                    break;
                }
                ival = ival.wrapping_add(1);
                m.mem.set_i32(ival_at, ival);
            }
            if ival == m.mem.i16(fd + fielddesc::NVALUES) as i32 {
                let deltio = m.lit(b"DELTIO");
                let fmt = m.lit(b"\"%s\" is not a token name");
                readErrorReport(m, d, &[f, deltio, fmt, buf])?;
                m.mem.set_i32(v + operand::PTR, 0);
                if dlt_rderr(m, d, f, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
            }
        } else if kind == DK_LONG {
            m.mem.set_i32(v + operand::PTR, lval_at);
            if chk_itok(m, buf)? != 0 {
                let val = atol(m, buf);
                m.mem.set_i32(lval_at, val);
            } else {
                let deltio = m.lit(b"DELTIO");
                let fmt = m.lit(b"\"%s\" is not a token name");
                readErrorReport(m, d, &[f, deltio, fmt, buf])?;
                if dlt_rderr(m, d, f, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
            }
        } else if kind == DK_SHORT2 {
            m.mem.set_i32(v + operand::PTR, sval_at);
            if chk_itok(m, buf)? != 0 {
                let val = atoi(m, buf) as i16;
                m.mem.set_i16(sval_at, val);
            } else {
                let deltio = m.lit(b"DELTIO");
                let fmt = m.lit(b"\"%s\" is not a token name");
                readErrorReport(m, d, &[f, deltio, fmt, buf])?;
                if dlt_rderr(m, d, f, buf)? != 0 {
                    m.mem.stack_release(mark);
                    return Ok(1);
                }
            }
        }

        vpush_var(m, d, v)?;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atol_reads_like_the_c_library() {
        let mut m = Machine::new();
        for (text, want) in [
            (&b"42"[..], 42),
            (b"  -17x", -17),
            (b"+5", 5),
            (b"", 0),
            (b"99999999999", i32::MAX),
            (b"-99999999999", i32::MIN),
            (b"-2147483648", i32::MIN),
        ] {
            let s = m.lit(text);
            assert_eq!(atol(&m, s), want, "{:?}", text);
        }
    }

    #[test]
    fn lithex_leaves_the_answer_empty() {
        let mut m = Machine::new();
        let out = m.mem.alloc(8);
        m.mem.set_cstr(out, b"xyz");
        let s = m.lit(b"abc");
        lithex(&mut m, s, out, 8).unwrap();
        assert_eq!(m.mem.cstr(out), b"");
    }

    #[test]
    fn varloc_reaches_the_language_table_and_the_running_activation() {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let v = m.mem.alloc(vars::SIZE as usize + 0x100);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_i32(v + VARS_LANG_TABLE + 4 * 3, 0x1234);
        assert_eq!(varloc(&mut m, d, 0x80, 3, 0).unwrap(), 0x1234);

        let table = m.mem.alloc(16);
        m.mem.set_i32(table + 4, 0x5678);
        let act = m.mem.alloc(32);
        m.mem.set_i32(act, 7);
        m.mem.set_i32(act + 8, table);
        let back = m.mem.alloc(8);
        m.mem.set_i32(back + 4, act);
        m.mem.set_i32(v + vars::BACK, back);
        m.mem.set_i32(v + vars::RUNNING, 7);
        assert_eq!(varloc(&mut m, d, 0, 1, 0).unwrap(), 0x5678);

        let outer_act = m.mem.alloc(32);
        let outer = m.mem.alloc(8);
        m.mem.set_i32(outer + 4, outer_act);
        m.mem.set_i32(act + 4 * 7, outer);
        assert_eq!(vonstack(&mut m, d, 7).unwrap(), outer_act);
        assert_eq!(vonstack(&mut m, d, 99).unwrap(), 0);
    }
}
