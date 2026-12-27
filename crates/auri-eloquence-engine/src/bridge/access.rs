//! Translated from `src/eci/bridge/eci_access.c`.

use crate::bridge::layout::stream_list;
use crate::bridge::*;
use crate::delta::layout::{fielddesc, operand, owner, stack, state, stmt, vars};
use crate::delta::libc::{isdigit, strcmp, strcpy};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

mod stream_entry {
    /// `int8_t stm`
    pub const STM: i32 = 0x00;
    /// `int32_t nfields`
    pub const NFIELDS: i32 = 0x04;
    /// `uint8_t *fields`
    pub const FIELDS: i32 = 0x08;
    pub const SIZE: i32 = 0x0c;
}

const OWN_WORDS: i32 = 3;
const LINK_MASK: i32 = !3;
const IS_SYNC: i32 = 2;

const KIND_NAMED8: i32 = -1;
const KIND_NAMED_W: i32 = -2;
const KIND_LONG: i32 = -3;
const KIND_INT: i32 = -4;

const GAP_LONG: i32 = 0x8000_0001_u32 as i32;
const GAP_INT: i16 = 0x8001_u16 as i16;

const UNDEFINED: &[u8] = b"undefined";

const ERANGE: i32 = 34;

/// `NODE(n)[k]`
fn node_word(m: &Machine, n: i32, k: i32) -> i32 {
    m.mem.i32(n.wrapping_add(k.wrapping_mul(4)))
}

/// `EVV_AT(delta_vars *, d->vars)->fence_base`
fn fence_base(m: &Machine, d: Ref) -> i32 {
    let v = m.mem.i32(d + state::VARS);
    m.mem.i32(v + vars::FENCE_BASE)
}

/// `EVV_AT(delta_stack *, d->stack)`
fn dstack(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `&vstmtbl[f]`
fn stmt_at(m: &mut Machine, f: i32) -> R<Ref> {
    Ok(vstmtbl(m)?.wrapping_add(f.wrapping_mul(stmt::SIZE)))
}

/// `FD(f, i)`: `&vstmtbl[f].fields[i]`
fn fd(m: &mut Machine, f: i32, i: i32) -> R<Ref> {
    let e = stmt_at(m, f)?;
    let fields = m.mem.i32(e + stmt::FIELDS);
    Ok(fields.wrapping_add(i.wrapping_mul(fielddesc::SIZE)))
}

/// `FD(f, i)->kind`
fn fd_kind(m: &mut Machine, f: i32, i: i32) -> R<i32> {
    let p = fd(m, f, i)?;
    Ok(i32::from(m.mem.i16(p + fielddesc::KIND)))
}

/// `FD(f, i)->nvalues`
fn fd_nvalues(m: &mut Machine, f: i32, i: i32) -> R<i32> {
    let p = fd(m, f, i)?;
    Ok(i32::from(m.mem.i16(p + fielddesc::NVALUES)))
}

/// `FD(f, i)->values`
fn fd_names(m: &mut Machine, f: i32, i: i32) -> R<Ref> {
    let p = fd(m, f, i)?;
    Ok(m.mem.i32(p + fielddesc::VALUES))
}

/// `names[j]`
fn name_at(m: &Machine, names: Ref, j: i32) -> Ref {
    m.mem.i32(names.wrapping_add(j.wrapping_mul(4)))
}

/// `READ(f, i, tok)`: `vstmtbl[f].get[i]((char *)tok + 8)`
fn read_field(m: &mut Machine, f: i32, i: i32, tok: Ref) -> R<Ref> {
    let e = stmt_at(m, f)?;
    stmt_get(m, e, i, tok.wrapping_add(8))
}

/// `strcmp(a, "text")`
fn strcmp_lit(m: &mut Machine, a: Ref, text: &[u8]) -> R<i32> {
    let b = m.lit(text);
    strcmp(m, a, b)
}

/// `OWNER_MOVED(d) = 1`
fn owner_moved(m: &mut Machine, d: Ref) {
    let o = m.mem.i32(d + state::OWNER);
    m.mem.set_i32(o + owner::CHANGED, 1);
}

/// C: `src/eci/bridge/eci_access.c`, `num_streams`.
pub fn num_streams(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(i32::from(m.mem.u8(d + state::NSTMTS)))
}

/// C: `src/eci/bridge/eci_access.c`, `stream_name`.
pub fn stream_name(m: &mut Machine, f: i8) -> R<Ref> {
    let e = stmt_at(m, i32::from(f))?;
    Ok(m.mem.i32(e + stmt::NAME))
}

/// C: `src/eci/bridge/eci_access.c`, `field_name`.
pub fn field_name(m: &mut Machine, f: i8, i: i32) -> R<Ref> {
    let p = fd(m, i32::from(f), i)?;
    Ok(m.mem.i32(p + fielddesc::NAME))
}

/// C: `src/eci/bridge/eci_access.c`, `single_letter_stream`.
pub fn single_letter_stream(m: &mut Machine, f: i8) -> R<i32> {
    let e = stmt_at(m, i32::from(f))?;
    Ok(m.mem.i32(e + stmt::WHOLE_TOKEN))
}

/// C: `src/eci/bridge/eci_access.c`, `time_stream`.
pub fn time_stream(m: &mut Machine, f: i8) -> R<i32> {
    let e = stmt_at(m, i32::from(f))?;
    Ok(i32::from(m.mem.u8(e + stmt::WALKABLE) as i8))
}

/// C: `src/eci/bridge/eci_access.c`, `enum_field`.
pub fn enum_field(m: &mut Machine, f: i8, i: i32) -> R<i32> {
    let kind = fd_kind(m, i32::from(f), i)?;

    if kind < KIND_NAMED_W {
        return Ok(0);
    }
    if kind < 0 {
        return Ok(1);
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_access.c`, `left_delta`.
pub fn left_delta(m: &mut Machine, d: Ref) -> R<i32> {
    let s = dstack(m, d);
    Ok(m.mem.i32(s + stack::SPINE_L))
}

/// C: `src/eci/bridge/eci_access.c`, `right_delta`.
pub fn right_delta(m: &mut Machine, d: Ref) -> R<i32> {
    let s = dstack(m, d);
    Ok(m.mem.i32(s + stack::SPINE_R))
}

/// C: `src/eci/bridge/eci_access.c`, `syncmark_equ`.
pub fn syncmark_equ(m: &mut Machine, l: i32, r: i32) -> R<i32> {
    let _ = m;
    Ok(i32::from(l == r))
}

/// C: `src/eci/bridge/eci_access.c`, `syncmark_order`.
pub fn syncmark_order(m: &mut Machine, d: Ref, l: i32, r: i32) -> R<i32> {
    visleft(m, d, l, r)
}

/// C: `src/eci/bridge/eci_access.c`, `prev_token`.
pub fn prev_token(m: &mut Machine, f: i8, at: i32) -> R<i32> {
    Ok(node_word(m, at, OWN_WORDS + i32::from(f)) & LINK_MASK)
}

/// C: `src/eci/bridge/eci_access.c`, `next_token`.
pub fn next_token(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let base = fence_base(m, d);
    Ok(node_word(m, at, base.wrapping_add(i32::from(f))) & LINK_MASK)
}

/// C: `src/eci/bridge/eci_access.c`, `is_token_prev`.
pub fn is_token_prev(m: &mut Machine, f: i8, at: i32) -> R<i32> {
    let p = node_word(m, at, OWN_WORDS + i32::from(f)) & LINK_MASK;

    if p != 0 && (node_word(m, p, 0) & IS_SYNC) != 0 {
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `is_token_next`.
pub fn is_token_next(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let base = fence_base(m, d);
    let p = node_word(m, at, base.wrapping_add(i32::from(f))) & LINK_MASK;

    if p != 0 && (node_word(m, p, 0) & IS_SYNC) != 0 {
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `sync_to_left`.
pub fn sync_to_left(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let _ = d;
    VLSYNC(m, at, f)
}

/// C: `src/eci/bridge/eci_access.c`, `sync_to_right`.
pub fn sync_to_right(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    VRSYNC(m, d, at, f)
}

/// C: `src/eci/bridge/eci_access.c`, `num_fields_in_stream`.
pub fn num_fields_in_stream(m: &mut Machine, st: i8) -> R<i32> {
    let e = stmt_at(m, i32::from(st))?;
    Ok(m.mem.i32(e + stmt::NFIELDS))
}

/// C: `src/eci/bridge/eci_access.c`, `left_context`.
pub fn left_context(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let base = fence_base(m, d);
    if (node_word(m, at, base.wrapping_add(i32::from(f))) & 1) != 0 {
        return Ok(at);
    }
    sync_to_left(m, d, f, at)
}

/// C: `src/eci/bridge/eci_access.c`, `right_context`.
pub fn right_context(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let base = fence_base(m, d);
    if (node_word(m, at, base.wrapping_add(i32::from(f))) & 1) != 0 {
        return Ok(at);
    }
    sync_to_right(m, d, f, at)
}

/// C: `src/eci/bridge/eci_access.c`, `allow_ctxt`.
fn allow_ctxt(m: &mut Machine, d: Ref, at: i32, f: i8, stop: i32) -> R<i32> {
    let base = fence_base(m, d);
    let mut at = at;
    let fi = i32::from(f);

    if at == stop {
        return Ok(1);
    }
    if (node_word(m, at, base.wrapping_add(fi)) & 1) == 0 {
        return Ok(1);
    }

    loop {
        if at == stop {
            return Ok(1);
        }

        let next = node_word(m, at, base.wrapping_add(fi)) & LINK_MASK;
        if next == 0 {
            return Ok(0);
        }
        if (node_word(m, next, 0) & IS_SYNC) == 0 {
            return Ok(0);
        }

        at = next;
    }
}

/// C: `src/eci/bridge/eci_access.c`, `allow_left_ctxt`.
pub fn allow_left_ctxt(m: &mut Machine, d: Ref, at: i32, f: i8, stop: i32) -> R<i32> {
    allow_ctxt(m, d, at, f, stop)
}

/// C: `src/eci/bridge/eci_access.c`, `allow_right_ctxt`.
pub fn allow_right_ctxt(m: &mut Machine, d: Ref, at: i32, f: i8, stop: i32) -> R<i32> {
    allow_ctxt(m, d, at, f, stop)
}

/// C: `src/eci/bridge/eci_access.c`, `init_stream`.
pub fn init_stream(m: &mut Machine, d: Ref, f: i8) -> R<i32> {
    Ok(i32::from(vinit_stm(m, d, f)? != 0))
}

/// C: `src/eci/bridge/eci_access.c`, `divide_time`.
pub fn divide_time(m: &mut Machine, d: Ref, f: u8, t: i32, off: i16) -> R<i32> {
    Ok(i32::from(vsplit_time(m, d, f, t, i32::from(off))? != 0))
}

/// C: `src/eci/bridge/eci_access.c`, `project_sync`.
pub fn project_sync(m: &mut Machine, d: Ref, l: i32, f: i8, r: i32, back: i32) -> R<i32> {
    if l == 0 || r == 0 {
        return Ok(0);
    }

    if back != 0 {
        if vproj_l(m, d, l, r, f as u8)? == 0 {
            return Ok(0);
        }
    } else if vproj_r(m, d, l, r, f as u8)? == 0 {
        return Ok(0);
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `safe_mergable`.
fn safe_mergable(m: &mut Machine, d: Ref, l: i32, r: i32) -> R<i32> {
    let s = dstack(m, d);
    let base = fence_base(m, d);

    if l == r {
        return Ok(1);
    }

    let spine_l = m.mem.i32(s + stack::SPINE_L);
    let spine_r = m.mem.i32(s + stack::SPINE_R);
    if l == spine_l && r == spine_r {
        return Ok(0);
    }
    let spine_l = m.mem.i32(s + stack::SPINE_L);
    let spine_r = m.mem.i32(s + stack::SPINE_R);
    if l == spine_r && r == spine_l {
        return Ok(0);
    }

    let mut i = 0i32;
    while i < i32::from(m.mem.u8(d + state::NSTMTS)) {
        let lb = base.wrapping_add(i);
        let lo = OWN_WORDS + i;

        if (node_word(m, l, lb) & 1) != 0 && (node_word(m, r, lb) & 1) != 0 {
            if (node_word(m, l, lo) & LINK_MASK) == r {
                i += 1;
                continue;
            }
            if (node_word(m, l, lb) & LINK_MASK) == r {
                i += 1;
                continue;
            }
            return Ok(0);
        }

        if (node_word(m, l, lb) & 1) != 0 {
            let a = node_word(m, r, lo) & LINK_MASK;
            let b = node_word(m, r, lb) & LINK_MASK;

            if l != a && visleft(m, d, a, l)? == 0 {
                return Ok(0);
            }
            if l != b && visright(m, d, b, l)? == 0 {
                return Ok(0);
            }
            i += 1;
            continue;
        }

        if (node_word(m, r, lb) & 1) != 0 {
            let a = node_word(m, l, lo) & LINK_MASK;
            let b = node_word(m, l, lb) & LINK_MASK;

            if r != a && visleft(m, d, a, r)? == 0 {
                return Ok(0);
            }
            if r != b && visright(m, d, b, r)? == 0 {
                return Ok(0);
            }
            i += 1;
            continue;
        }

        let x = node_word(m, l, lb) & LINK_MASK;
        let y = node_word(m, r, lo) & LINK_MASK;
        if visleft(m, d, x, y)? != 0 {
            return Ok(0);
        }
        let x = node_word(m, l, lo) & LINK_MASK;
        let y = node_word(m, r, lb) & LINK_MASK;
        if visright(m, d, x, y)? != 0 {
            return Ok(0);
        }
        i += 1;
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `merge_sync`.
pub fn merge_sync(m: &mut Machine, d: Ref, l: i32, f: i8, r: i32) -> R<i32> {
    let base = fence_base(m, d);
    if (node_word(m, r, base.wrapping_add(i32::from(f))) & 1) == 0 {
        return Ok(0);
    }

    if project_sync(m, d, l, f, r, 0)? == 0 {
        return Ok(0);
    }

    if safe_mergable(m, d, l, r)? == 0 {
        return Ok(0);
    }

    if vmerge(m, d, r, l)? == 0 {
        return Ok(0);
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `sync_in_stm`.
pub fn sync_in_stm(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let base = fence_base(m, d);
    Ok(i32::from((node_word(m, at, base.wrapping_add(i32::from(f))) & 1) != 0))
}

/// C: `src/eci/bridge/eci_access.c`, `del_sync`.
pub fn del_sync(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    Ok(i32::from(vdel_1pt(m, d, f as u8, at, 0)? != 0))
}

/// C: `src/eci/bridge/eci_access.c`, `del_two_point`.
pub fn del_two_point(m: &mut Machine, d: Ref, f: i8, l: i32, r: i32) -> R<i32> {
    vdel_2pt(m, d, f as u8, l, r)?;
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `ins_sync`.
pub fn ins_sync(m: &mut Machine, d: Ref, f: i8, at: i32, left: i32) -> R<i32> {
    if left != 0 {
        let l = node_word(m, at, OWN_WORDS + i32::from(f)) & LINK_MASK;
        vins_sync(m, d, f as u8, l, at)?;
        return sync_to_left(m, d, f, at);
    }

    let base = fence_base(m, d);
    let r = node_word(m, at, base.wrapping_add(i32::from(f))) & LINK_MASK;
    vins_sync(m, d, f as u8, at, r)?;
    sync_to_right(m, d, f, at)
}

/// C: `src/eci/bridge/eci_access.c`, `time_field_value`.
pub fn time_field_value(m: &mut Machine, f: i8, tok: Ref) -> R<i32> {
    let fi = i32::from(f);
    let e = stmt_at(m, fi)?;
    if m.mem.u8(e + stmt::WALKABLE) as i8 == 0 {
        return Ok(-1);
    }

    let kind = fd_kind(m, fi, 0)?;
    if kind == KIND_LONG {
        let p = read_field(m, fi, 0, tok)?;
        return Ok(m.mem.i32(p));
    }
    if kind == KIND_INT {
        let p = read_field(m, fi, 0, tok)?;
        return Ok(i32::from(m.mem.i16(p)));
    }
    Ok(-1)
}

fn field_value_buf(m: &mut Machine) -> Ref {
    if m.g.bridge.field_value_buf == 0 {
        m.g.bridge.field_value_buf = m.mem.calloc(1, 0x54);
    }
    m.g.bridge.field_value_buf
}

fn field_value_named(m: &mut Machine, buf: Ref, name: Ref) -> R<()> {
    strcpy(m, buf, name)?;
    if strcmp_lit(m, buf, UNDEFINED)? == 0 {
        let t = m.lit(b"---");
        strcpy(m, buf, t)?;
    } else if strcmp_lit(m, buf, b" ")? == 0 {
        let t = m.lit(b"' '");
        strcpy(m, buf, t)?;
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_access.c`, `field_value`.
pub fn field_value(m: &mut Machine, f: i8, tok: Ref, fld: i32) -> R<Ref> {
    let buf = field_value_buf(m);
    let fi = i32::from(f);

    let fdp = fd(m, fi, fld)?;
    let names = m.mem.i32(fdp + fielddesc::VALUES);

    match i32::from(m.mem.i16(fdp + fielddesc::KIND)) {
        KIND_NAMED8 => {
            let p = read_field(m, fi, fld, tok)?;
            let idx = i32::from(m.mem.u8(p));
            let name = name_at(m, names, idx);
            field_value_named(m, buf, name)?;
        }

        KIND_NAMED_W => {
            let p = read_field(m, fi, fld, tok)?;
            let idx = m.mem.i32(p);
            let name = name_at(m, names, idx);
            field_value_named(m, buf, name)?;
        }

        KIND_LONG => {
            let p = read_field(m, fi, fld, tok)?;
            let v = m.mem.i32(p);

            if m.mem.i8(fdp + fielddesc::FLAG) != 0 && v == GAP_LONG {
                let t = m.lit(b"GAP");
                strcpy(m, buf, t)?;
            } else {
                let format = m.mem.i32(fdp + fielddesc::FORMAT);
                sprintf_int(m, buf, format, v)?;
            }
        }

        KIND_INT => {
            let p = read_field(m, fi, fld, tok)?;
            let v = m.mem.i16(p);

            if m.mem.i8(fdp + fielddesc::FLAG) != 0 && v == GAP_INT {
                let t = m.lit(b"GAP");
                strcpy(m, buf, t)?;
            } else {
                let format = m.mem.i32(fdp + fielddesc::FORMAT);
                sprintf_int(m, buf, format, i32::from(v))?;
            }
        }

        _ => {
            let t = m.lit(b"???");
            strcpy(m, buf, t)?;
        }
    }

    Ok(buf)
}

/// `sprintf(buf, format, v)`
fn sprintf_int(m: &mut Machine, buf: Ref, format: Ref, v: i32) -> R<()> {
    let fmt = m.mem.cstr(format).to_vec();
    match c_format_int(&fmt, v) {
        Some(text) => {
            m.mem.set_cstr(buf, &text);
            Ok(())
        }
        None => Err(m.fault(format!("field_value: a format not supported: {:?}", String::from_utf8_lossy(&fmt)))),
    }
}

fn c_format_int(fmt: &[u8], v: i32) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut used = false;
    let mut i = 0usize;

    while i < fmt.len() {
        let c = fmt[i];
        i += 1;
        if c != b'%' {
            out.push(c);
            continue;
        }
        if fmt.get(i) == Some(&b'%') {
            out.push(b'%');
            i += 1;
            continue;
        }

        let (mut left, mut plus, mut space, mut alt, mut zero) = (false, false, false, false, false);
        while let Some(&f) = fmt.get(i) {
            match f {
                b'-' => left = true,
                b'+' => plus = true,
                b' ' => space = true,
                b'#' => alt = true,
                b'0' => zero = true,
                _ => break,
            }
            i += 1;
        }
        let mut width = 0usize;
        while let Some(&dg) = fmt.get(i).filter(|b| b.is_ascii_digit()) {
            width = width.saturating_mul(10).saturating_add(usize::from(dg - b'0'));
            i += 1;
        }
        let mut precision: Option<usize> = None;
        if fmt.get(i) == Some(&b'.') {
            i += 1;
            let mut p = 0usize;
            while let Some(&dg) = fmt.get(i).filter(|b| b.is_ascii_digit()) {
                p = p.saturating_mul(10).saturating_add(usize::from(dg - b'0'));
                i += 1;
            }
            precision = Some(p);
        }
        let mut length = 0i32;
        while let Some(&lm) = fmt.get(i) {
            match lm {
                b'h' => length -= 1,
                b'l' => length += 1,
                _ => break,
            }
            i += 1;
        }
        let conv = *fmt.get(i)?;
        i += 1;
        if used || length > 1 {
            return None;
        }
        used = true;

        let (signed, unsigned): (i64, u64) = match length {
            -2 => (i64::from(v as i8), u64::from(v as u8)),
            -1 => (i64::from(v as i16), u64::from(v as u16)),
            _ => (i64::from(v), u64::from(v as u32)),
        };

        let mut sign: &[u8] = b"";
        let mut prefix: &[u8] = b"";
        let mut digits: Vec<u8> = match conv {
            b'd' | b'i' => {
                if signed < 0 {
                    sign = b"-";
                } else if plus {
                    sign = b"+";
                } else if space {
                    sign = b" ";
                }
                signed.unsigned_abs().to_string().into_bytes()
            }
            b'u' => unsigned.to_string().into_bytes(),
            b'x' => {
                if alt && unsigned != 0 {
                    prefix = b"0x";
                }
                format!("{unsigned:x}").into_bytes()
            }
            b'X' => {
                if alt && unsigned != 0 {
                    prefix = b"0X";
                }
                format!("{unsigned:X}").into_bytes()
            }
            b'o' => format!("{unsigned:o}").into_bytes(),
            b'c' => {
                let mut body = vec![v as u8];
                while body.len() < width {
                    if left {
                        body.push(b' ');
                    } else {
                        body.insert(0, b' ');
                    }
                }
                out.extend_from_slice(&body);
                continue;
            }
            _ => return None,
        };

        if let Some(p) = precision {
            if p == 0 && unsigned == 0 && signed == 0 {
                digits.clear();
            }
            while digits.len() < p {
                digits.insert(0, b'0');
            }
        }
        if conv == b'o' && alt && digits.first() != Some(&b'0') {
            digits.insert(0, b'0');
        }

        let body_len = sign.len() + prefix.len() + digits.len();
        let pad = width.saturating_sub(body_len);
        if left {
            out.extend_from_slice(sign);
            out.extend_from_slice(prefix);
            out.extend_from_slice(&digits);
            out.extend(std::iter::repeat_n(b' ', pad));
        } else if zero && precision.is_none() {
            out.extend_from_slice(sign);
            out.extend_from_slice(prefix);
            out.extend(std::iter::repeat_n(b'0', pad));
            out.extend_from_slice(&digits);
        } else {
            out.extend(std::iter::repeat_n(b' ', pad));
            out.extend_from_slice(sign);
            out.extend_from_slice(prefix);
            out.extend_from_slice(&digits);
        }
    }

    Some(out)
}

/// C: `src/eci/bridge/eci_access.c`, `allchrs`.
fn allchrs(m: &Machine, s: Ref, c: i8) -> i32 {
    let mut s = s;
    while m.mem.i8(s) != 0 {
        if m.mem.i8(s) != c {
            return 0;
        }
        s = s.wrapping_add(1);
    }
    1
}

/// C: `src/eci/bridge/eci_access.c`, `strprefix`.
fn strprefix(m: &Machine, s: Ref, pre: Ref) -> i32 {
    let mut i = 0i32;
    while m.mem.i8(pre.wrapping_add(i)) != 0 {
        if m.mem.i8(s.wrapping_add(i)) != m.mem.i8(pre.wrapping_add(i)) {
            return 0;
        }
        i += 1;
    }
    1
}

fn c_strtol(text: &[u8]) -> (i32, usize, bool) {
    let at = |i: usize| text.get(i).copied().unwrap_or(0);
    let mut i = 0usize;
    while matches!(at(i), b' ' | b'\t' | b'\n' | 0x0b | 0x0c | b'\r') {
        i += 1;
    }
    let mut negative = false;
    if at(i) == b'+' || at(i) == b'-' {
        negative = at(i) == b'-';
        i += 1;
    }
    let mut base = 10u32;
    if at(i) == b'0' {
        if (at(i + 1) == b'x' || at(i + 1) == b'X') && (at(i + 2) as char).is_ascii_hexdigit() {
            base = 16;
            i += 2;
        } else {
            base = 8;
        }
    }

    let start = i;
    let mut value: u64 = 0;
    let mut overflow = false;
    while let Some(dg) = (at(i) as char).to_digit(base) {
        value = value * u64::from(base) + u64::from(dg);
        if value > 0x8000_0000 {
            overflow = true;
            value = 0x8000_0000;
        }
        i += 1;
    }
    if i == start {
        return (0, 0, false);
    }

    let limit = if negative { 0x8000_0000 } else { 0x7fff_ffff };
    if overflow || value > limit {
        let v = if negative { i32::MIN } else { i32::MAX };
        return (v, i, true);
    }
    let v = if negative { (value as i64).wrapping_neg() as i32 } else { value as i32 };
    (v, i, false)
}

/// C: `src/eci/bridge/eci_access.c`, `legal_long`.
fn legal_long(m: &mut Machine, s: Ref, out: Ref) -> i32 {
    let text = m.mem.cstr(s).to_vec();
    let (v, end, erange) = c_strtol(&text);
    if m.mem.u8(s.wrapping_add(end as i32)) != 0 {
        return 0;
    }
    let errno = if erange { ERANGE } else { 0x23 };
    if errno == ERANGE {
        return 0;
    }
    if out != 0 {
        m.mem.set_i32(out, v);
    }
    1
}

/// C: `src/eci/bridge/eci_access.c`, `legal_int`.
fn legal_int(m: &mut Machine, s: Ref, out: Ref) -> i32 {
    let text = m.mem.cstr(s).to_vec();
    let (v, end, erange) = c_strtol(&text);
    if m.mem.u8(s.wrapping_add(end as i32)) != 0 {
        return 0;
    }
    let errno = if erange { ERANGE } else { 0x23 };
    if errno == ERANGE {
        return 0;
    }
    if out != 0 {
        m.mem.set_i32(out, v);
    }
    1
}

/// C: `src/eci/bridge/eci_access.c`, `next_fieldval`.
pub fn next_fieldval(m: &mut Machine, d: Ref) -> R<Ref> {
    let s = dstack(m, d);
    let stm = i32::from(m.mem.i8(s + stack::VALS_STM));
    let fld = m.mem.i32(s + stack::VALS_FLD);
    let fdp = fd(m, stm, fld)?;
    let names = m.mem.i32(fdp + fielddesc::VALUES);
    let want = m.mem.i32(s + stack::VALS_STR);

    let at = m.mem.i32(s + stack::VALS_AT).wrapping_add(1);
    m.mem.set_i32(s + stack::VALS_AT, at);

    let nvalues = i32::from(m.mem.i16(fdp + fielddesc::NVALUES));
    if at < nvalues && (want == 0 || m.mem.i8(want) == 0) {
        return Ok(name_at(m, names, at));
    }

    loop {
        let at = m.mem.i32(s + stack::VALS_AT);
        if at >= i32::from(m.mem.i16(fdp + fielddesc::NVALUES)) {
            return Ok(0);
        }

        let name = name_at(m, names, at);
        if strprefix(m, name, want) != 0 {
            return Ok(name);
        }

        if m.mem.i32(s + stack::VALS_DASHES) != 0 && strcmp_lit(m, name, UNDEFINED)? == 0 {
            return Ok(name);
        }

        m.mem.set_i32(s + stack::VALS_AT, at.wrapping_add(1));
    }
}

/// C: `src/eci/bridge/eci_access.c`, `first_fieldval`.
pub fn first_fieldval(m: &mut Machine, d: Ref, stm: i8, fld: i32, want: Ref) -> R<Ref> {
    let s = dstack(m, d);

    m.mem.set_i8(s + stack::VALS_STM, stm);
    m.mem.set_i32(s + stack::VALS_FLD, fld);
    m.mem.set_i32(s + stack::VALS_STR, want);
    m.mem.set_i32(s + stack::VALS_AT, -1);
    let dashes = if want != 0 { allchrs(m, want, b'-' as i8) } else { 0 };
    m.mem.set_i32(s + stack::VALS_DASHES, dashes);

    next_fieldval(m, d)
}

fn value_cells(m: &mut Machine, unique: bool) -> Ref {
    let g = &mut m.g.bridge;
    let slot = if unique { &mut g.unique_value_cells } else { &mut g.non_unique_value_cells };
    if *slot == 0 {
        *slot = m.mem.calloc(1, 16);
    }
    *slot
}

const CELL_LFOUND: i32 = 0;
const CELL_SFOUND: i32 = 2;
const CELL_LVAL: i32 = 4;
const CELL_IVAL: i32 = 8;

/// C: `src/eci/bridge/eci_access.c`, `non_unique_value`.
pub fn non_unique_value(m: &mut Machine, d: Ref, f: i8, fld: i32, s: Ref, out_name: Ref, out_value: Ref) -> R<i32> {
    let cells = value_cells(m, false);
    let fi = i32::from(f);

    if m.mem.i8(s) == 0 {
        return Ok(0);
    }

    let kind = fd_kind(m, fi, fld)?;

    if kind == KIND_INT {
        if legal_int(m, s, cells + CELL_IVAL) == 0 {
            return Ok(0);
        }
        m.mem.set_i32(out_name, s);
        m.mem.set_i32(out_value, cells + CELL_IVAL);
        return Ok(1);
    }
    if kind == KIND_LONG {
        if legal_long(m, s, cells + CELL_LVAL) == 0 {
            return Ok(0);
        }
        m.mem.set_i32(out_name, s);
        m.mem.set_i32(out_value, cells + CELL_LVAL);
        return Ok(1);
    }
    if !(KIND_LONG..0).contains(&kind) {
        return Ok(0);
    }

    let names = fd_names(m, fi, fld)?;
    let count = fd_nvalues(m, fi, fld)?;
    m.mem.set_i16(cells + CELL_LFOUND, -1);

    if allchrs(m, s, b'-' as i8) != 0 {
        let undefined = m.lit(UNDEFINED);
        let mut j: i16 = 0;
        while i32::from(j) < count {
            let name = name_at(m, names, i32::from(j));
            if strcmp(m, name, undefined)? == 0 {
                m.mem.set_i16(cells + CELL_LFOUND, j);
                break;
            }
            j = j.wrapping_add(1);
        }
    }

    if m.mem.i16(cells + CELL_LFOUND) == -1 {
        let mut j: i16 = 0;
        while i32::from(j) < count {
            let name = name_at(m, names, i32::from(j));
            if strprefix(m, name, s) != 0 {
                m.mem.set_i16(cells + CELL_LFOUND, j);
                break;
            }
            j = j.wrapping_add(1);
        }
    }

    let lfound = m.mem.i16(cells + CELL_LFOUND);
    if lfound == -1 {
        return Ok(0);
    }

    let name = name_at(m, names, i32::from(lfound));
    m.mem.set_i32(out_name, name);
    if strcmp_lit(m, name, UNDEFINED)? == 0 {
        let st = dstack(m, d);
        let text = m.mem.i32(st + stack::UNDEFINED_TEXT);
        m.mem.set_i32(out_name, text);
    }

    if fd_kind(m, fi, fld)? == KIND_NAMED8 {
        m.mem.set_i8(cells + CELL_SFOUND, lfound as i8);
        m.mem.set_i32(out_value, cells + CELL_SFOUND);
    } else {
        m.mem.set_i32(out_value, cells + CELL_LFOUND);
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `unique_value`.
pub fn unique_value(m: &mut Machine, d: Ref, f: i8, fld: i32, s: Ref, out_name: Ref, out_value: Ref) -> R<i32> {
    let cells = value_cells(m, true);
    let fi = i32::from(f);

    if m.mem.i8(s) == 0 {
        return Ok(0);
    }

    let kind = fd_kind(m, fi, fld)?;

    if kind == KIND_INT {
        if legal_int(m, s, cells + CELL_IVAL) == 0 {
            return Ok(0);
        }
        m.mem.set_i32(out_name, s);
        m.mem.set_i32(out_value, cells + CELL_IVAL);
        return Ok(1);
    }
    if kind == KIND_LONG {
        if legal_long(m, s, cells + CELL_LVAL) == 0 {
            return Ok(0);
        }
        m.mem.set_i32(out_name, s);
        m.mem.set_i32(out_value, cells + CELL_LVAL);
        return Ok(1);
    }
    if !(KIND_LONG..0).contains(&kind) {
        return Ok(0);
    }

    let names = fd_names(m, fi, fld)?;
    let count = fd_nvalues(m, fi, fld)?;
    m.mem.set_i16(cells + CELL_LFOUND, -1);

    if allchrs(m, s, b'-' as i8) != 0 {
        let undefined = m.lit(UNDEFINED);
        let mut j: i16 = 0;
        while i32::from(j) < count {
            let name = name_at(m, names, i32::from(j));
            if strcmp(m, name, undefined)? == 0 {
                if m.mem.i16(cells + CELL_LFOUND) != -1 {
                    return Ok(0);
                }
                m.mem.set_i16(cells + CELL_LFOUND, j);
            }
            j = j.wrapping_add(1);
        }
    }

    let mut j: i16 = 0;
    while i32::from(j) < count {
        let name = name_at(m, names, i32::from(j));
        if strprefix(m, name, s) != 0 {
            if m.mem.i16(cells + CELL_LFOUND) != -1 {
                return Ok(0);
            }
            m.mem.set_i16(cells + CELL_LFOUND, j);
        }
        j = j.wrapping_add(1);
    }

    let lfound = m.mem.i16(cells + CELL_LFOUND);
    if lfound == -1 {
        return Ok(0);
    }

    let name = name_at(m, names, i32::from(lfound));
    m.mem.set_i32(out_name, name);
    if strcmp_lit(m, name, UNDEFINED)? == 0 {
        let st = dstack(m, d);
        let text = m.mem.i32(st + stack::UNDEFINED_TEXT);
        m.mem.set_i32(out_name, text);
    }

    if fd_kind(m, fi, fld)? == KIND_NAMED8 {
        m.mem.set_i8(cells + CELL_SFOUND, lfound as i8);
        m.mem.set_i32(out_value, cells + CELL_SFOUND);
    } else {
        m.mem.set_i32(out_value, cells + CELL_LFOUND);
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `valid_prefix`.
pub fn valid_prefix(m: &mut Machine, f: i8, fld: i32, s: Ref) -> R<i32> {
    let fi = i32::from(f);
    let kind = fd_kind(m, fi, fld)?;
    let mut ok = 0;

    if kind == KIND_INT {
        return Ok(legal_int(m, s, 0));
    }
    if kind == KIND_LONG {
        return Ok(legal_long(m, s, 0));
    }
    if !(KIND_LONG..0).contains(&kind) {
        return Ok(0);
    }

    let names = fd_names(m, fi, fld)?;
    let count = fd_nvalues(m, fi, fld)?;

    if allchrs(m, s, b'-' as i8) != 0 {
        let undefined = m.lit(UNDEFINED);
        let mut j = 0i32;
        while j < count {
            let name = name_at(m, names, j);
            if strcmp(m, name, undefined)? == 0 {
                ok = 1;
                break;
            }
            j += 1;
        }
    }

    let mut j = 0i32;
    while j < count {
        let name = name_at(m, names, j);
        if strprefix(m, name, s) != 0 {
            ok = 1;
            break;
        }
        j += 1;
    }

    Ok(ok)
}

/// C: `src/eci/bridge/eci_access.c`, `valid_prefix_char`.
pub fn valid_prefix_char(m: &mut Machine, f: i8, fld: i32, c: i8) -> R<i32> {
    let fi = i32::from(f);
    let kind = fd_kind(m, fi, fld)?;

    if kind < KIND_INT {
        return Ok(0);
    }
    if kind <= KIND_LONG {
        return Ok(i32::from(c == b'-' as i8 || isdigit(i32::from(c as u8))));
    }
    if kind >= 0 {
        return Ok(0);
    }

    let names = fd_names(m, fi, fld)?;
    let count = fd_nvalues(m, fi, fld)?;

    if c == b'-' as i8 {
        let undefined = m.lit(UNDEFINED);
        let mut j = 0i32;
        while j < count {
            let name = name_at(m, names, j);
            if strcmp(m, name, undefined)? == 0 {
                return Ok(1);
            }
            j += 1;
        }
    }

    let mut j = 0i32;
    while j < count {
        let name = name_at(m, names, j);
        if m.mem.i8(name) == c {
            return Ok(1);
        }
        j += 1;
    }

    Ok(0)
}

/// C: `src/eci/bridge/eci_access.c`, `ins_tok_named`.
pub fn ins_tok_named(m: &mut Machine, d: Ref, f: i8, value: Ref, name: Ref, at: i32) -> R<i32> {
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);

    m.mem.set_i32(v + operand::PTR, value);
    let kind = fd_kind(m, i32::from(f), 0)?;
    m.mem.set_i16(v + operand::KIND, kind as i16);
    let gap = strcmp_lit(m, name, b"GAP")? == 0;
    m.mem.set_i8(v + operand::FLAG, i8::from(gap));

    let l = sync_to_left(m, d, f, at)?;
    let r = i32::from(vins_tok(m, d, f as u8, l, at, v)? != 0);
    m.mem.stack_release(mark);
    Ok(r)
}

/// C: `src/eci/bridge/eci_access.c`, `set_fld_value`.
pub fn set_fld_value(m: &mut Machine, d: Ref, f: i8, fld: i32, value: Ref, unused: i32, at: i32) -> R<i32> {
    let _ = unused;
    let l = sync_to_left(m, d, f, at)?;
    vmark(m, d, f as u8, fld as u8, l, at, value)?;
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `extract_string`.
pub fn extract_string(m: &mut Machine, d: Ref, f: i8, l: i32, r: i32, out: Ref, max: i32) -> R<Ref> {
    let mut p = out;
    let mut l = l;
    let mut max = max;

    if syncmark_order(m, d, l, r)? == 0 {
        return Ok(0);
    }

    max = max.wrapping_sub(1);
    while syncmark_equ(m, l, r)? == 0 && max != 0 {
        if is_token_next(m, d, f, l)? != 0 {
            let tok = next_token(m, d, f, l)?;
            let mut v = field_value(m, f, tok, 0)?;

            while m.mem.i8(v) != 0 && max != 0 {
                let c = m.mem.u8(v);
                m.mem.set_u8(p, c);
                p = p.wrapping_add(1);
                v = v.wrapping_add(1);
                max = max.wrapping_sub(1);
            }
        }
        l = sync_to_right(m, d, f, l)?;
    }

    m.mem.set_u8(p, 0);
    Ok(out)
}

/// C: `src/eci/bridge/eci_access.c`, `insert_string`.
pub fn insert_string(m: &mut Machine, d: Ref, f: i8, at: i32, s: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let one = m.mem.stack_alloc(2);
    let idx = m.mem.stack_alloc(4);
    let fld = 0i32;
    let fi = i32::from(f);
    let mut s = s;

    m.mem.set_u8(one, 0);
    m.mem.set_u8(one + 1, 0);

    if enum_field(m, f, fld)? == 0 && single_letter_stream(m, f)? == 0 {
        m.mem.stack_release(mark);
        return Ok(0);
    }

    if is_token_prev(m, f, at)? != 0 {
        ins_sync(m, d, f, at, 1)?;
    }

    while m.mem.i8(s) != 0 {
        let names = fd_names(m, fi, fld)?;
        let count = fd_nvalues(m, fi, fld)?;
        let mut j = 0i32;

        let c = m.mem.u8(s);
        m.mem.set_u8(one, c);

        while j < count {
            let name = name_at(m, names, j);
            if strcmp(m, name, one)? == 0 {
                break;
            }
            j += 1;
        }
        if j >= count {
            m.mem.stack_release(mark);
            return Ok(0);
        }

        if fd_kind(m, fi, fld)? == KIND_NAMED8 {
            m.mem.set_i8(idx, j as i8);

            if ins_tok_named(m, d, f, idx, one, at)? == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }
        } else {
            m.mem.set_i16(idx, j as i16);

            if ins_tok_named(m, d, f, idx, one, at)? == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }
        }

        if m.mem.i8(s + 1) != 0 {
            ins_sync(m, d, f, at, 1)?;
        }
        s = s.wrapping_add(1);
    }

    owner_moved(m, d);
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `can_del_sync`.
pub fn can_del_sync(m: &mut Machine, d: Ref, f: i8, at: i32) -> R<i32> {
    let fi = i32::from(f);
    let s = dstack(m, d);

    if at == m.mem.i32(s + stack::SPINE_L) || at == m.mem.i32(s + stack::SPINE_R) {
        return Ok(0);
    }

    if is_token_next(m, d, f, at)? == 0 || is_token_prev(m, f, at)? == 0 {
        return Ok(1);
    }

    let prev = prev_token(m, f, at)?;
    let next = next_token(m, d, f, at)?;

    let e = stmt_at(m, fi)?;
    if m.mem.u8(e + stmt::WALKABLE) as i8 == 0 {
        let v = field_value(m, f, prev, 0)?;
        if strcmp_lit(m, v, b"GAP")? != 0 {
            return Ok(0);
        }
        let v = field_value(m, f, next, 0)?;
        if strcmp_lit(m, v, b"GAP")? != 0 {
            return Ok(0);
        }
    }

    let mut i = 1i32;
    loop {
        let e = stmt_at(m, fi)?;
        if i >= m.mem.i32(e + stmt::NFIELDS) {
            break;
        }
        let a = prev;
        let b = next;

        match fd_kind(m, fi, 0)? {
            KIND_NAMED8 => {
                let pa = read_field(m, fi, i, a)?;
                let va = m.mem.u8(pa);
                let pb = read_field(m, fi, i, b)?;
                if va != m.mem.u8(pb) {
                    return Ok(0);
                }
            }
            KIND_NAMED_W | KIND_LONG => {
                let pa = read_field(m, fi, i, a)?;
                let va = m.mem.i32(pa);
                let pb = read_field(m, fi, i, b)?;
                if va != m.mem.i32(pb) {
                    return Ok(0);
                }
            }
            KIND_INT => {
                let pa = read_field(m, fi, i, a)?;
                let va = m.mem.i16(pa);
                let pb = read_field(m, fi, i, b)?;
                if va != m.mem.i16(pb) {
                    return Ok(0);
                }
            }
            _ => return Ok(0),
        }
        i += 1;
    }

    Ok(1)
}

/// `&list->e[i]`
fn entry_at(m: &Machine, list: Ref, i: i32) -> Ref {
    let e = m.mem.i32(list + stream_list::E);
    e.wrapping_add(i.wrapping_mul(stream_entry::SIZE))
}

/// C: `src/eci/bridge/eci_access.c`, `num_fields`.
pub fn num_fields(m: &mut Machine, list: Ref) -> R<i32> {
    let mut n = 0i32;
    let mut i = 0i32;

    while i < m.mem.i32(list + stream_list::N) {
        let e = entry_at(m, list, i);
        n = n.wrapping_add(m.mem.i32(e + stream_entry::NFIELDS));
        i += 1;
    }
    Ok(n)
}

/// C: `src/eci/bridge/eci_access.c`, `fields_listed`.
fn fields_listed(m: &Machine, spec: Ref, at: i32) -> i32 {
    let n = i32::from(m.mem.u8(spec.wrapping_add(at)));
    let mut k = 1i32;
    let at = at + 1;

    for i in 0..n {
        if m.mem.u8(spec.wrapping_add(at + i)) != 0 {
            k += 1;
        }
    }
    k
}

/// C: `src/eci/bridge/eci_access.c`, `free_stream_list`.
pub fn free_stream_list(m: &mut Machine, list: Ref) -> R<()> {
    let mut i = 0i32;

    while i < m.mem.i32(list + stream_list::N) {
        let e = entry_at(m, list, i);
        let fields = m.mem.i32(e + stream_entry::FIELDS);
        m.mem.free(fields);
        i += 1;
    }
    let e = m.mem.i32(list + stream_list::E);
    m.mem.free(e);
    m.mem.set_i32(list + stream_list::E, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_access.c`, `fill_stream_list`.
pub fn fill_stream_list(m: &mut Machine, d: Ref, list: Ref, spec: Ref) -> R<i32> {
    if m.mem.u8(spec) == 0 {
        let n = i32::from(m.mem.u8(d + state::NSTMTS));
        m.mem.set_i32(list + stream_list::N, n);
        let e = m.mem.calloc(n as usize, stream_entry::SIZE as usize);
        m.mem.set_i32(list + stream_list::E, e);
        if e == 0 {
            return Ok(0);
        }

        let mut i = 0i32;
        while i < m.mem.i32(list + stream_list::N) {
            let ent = entry_at(m, list, i);
            m.mem.set_i8(ent + stream_entry::STM, i as i8);
            let st = stmt_at(m, i)?;
            let nf = m.mem.i32(st + stmt::NFIELDS);
            m.mem.set_i32(ent + stream_entry::NFIELDS, nf);
            let fields = m.mem.calloc(nf as usize, 4);
            m.mem.set_i32(ent + stream_entry::FIELDS, fields);
            if fields == 0 {
                break;
            }
            let mut j = 0i32;
            while j < m.mem.i32(ent + stream_entry::NFIELDS) {
                m.mem.set_u8(fields.wrapping_add(j), j as u8);
                j += 1;
            }
            i += 1;
        }
    } else {
        let mut k = 0i32;

        let n = i32::from(m.mem.u8(spec.wrapping_add(k)));
        m.mem.set_i32(list + stream_list::N, n);
        k += 1;
        let e = m.mem.calloc(n as usize, stream_entry::SIZE as usize);
        m.mem.set_i32(list + stream_list::E, e);
        if e == 0 {
            return Ok(0);
        }

        let mut i = 0i32;
        while i < m.mem.i32(list + stream_list::N) {
            let ent = entry_at(m, list, i);

            let stm = m.mem.u8(spec.wrapping_add(k)) as i8;
            m.mem.set_i8(ent + stream_entry::STM, stm);
            k += 1;

            let mut left = i32::from(m.mem.u8(spec.wrapping_add(k)));
            let mark = k;
            let nf = fields_listed(m, spec, mark);
            m.mem.set_i32(ent + stream_entry::NFIELDS, nf);
            k += 1;

            let fields = m.mem.calloc(nf as usize, 4);
            m.mem.set_i32(ent + stream_entry::FIELDS, fields);
            if fields == 0 {
                break;
            }

            m.mem.set_u8(fields, 0);
            let mut mm = 1i32;
            while left > 0 {
                let b = m.mem.u8(spec.wrapping_add(k));
                if b != 0 {
                    m.mem.set_u8(fields.wrapping_add(mm), b);
                    mm += 1;
                }
                left -= 1;
                k += 1;
            }
            i += 1;
        }
    }

    let n = m.mem.i32(list + stream_list::N);
    let last = entry_at(m, list, n.wrapping_sub(1));
    if m.mem.i32(last + stream_entry::FIELDS) == 0 {
        free_stream_list(m, list)?;
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `first_field`.
pub fn first_field(m: &mut Machine, d: Ref, list: Ref, out_stm: Ref, out_fld: Ref) -> R<i32> {
    let s = dstack(m, d);

    m.mem.set_i32(s + stack::LIST_VAL, 0);
    m.mem.set_i32(s + stack::LIST_FLD, 0);

    let lf = m.mem.i32(s + stack::LIST_FLD);
    if lf >= m.mem.i32(list + stream_list::N) {
        return Ok(0);
    }
    let lv = m.mem.i32(s + stack::LIST_VAL);
    let ent = entry_at(m, list, lf);
    if lv >= m.mem.i32(ent + stream_entry::NFIELDS) {
        return Ok(0);
    }

    m.mem.set_i8(out_stm, m.mem.i8(ent + stream_entry::STM));
    let fields = m.mem.i32(ent + stream_entry::FIELDS);
    m.mem.set_i32(out_fld, i32::from(m.mem.u8(fields.wrapping_add(lv))));
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `next_field`.
pub fn next_field(m: &mut Machine, d: Ref, list: Ref, out_stm: Ref, out_fld: Ref) -> R<i32> {
    let s = dstack(m, d);

    let lv = m.mem.i32(s + stack::LIST_VAL).wrapping_add(1);
    m.mem.set_i32(s + stack::LIST_VAL, lv);
    let lf = m.mem.i32(s + stack::LIST_FLD);
    let ent = entry_at(m, list, lf);
    if lv >= m.mem.i32(ent + stream_entry::NFIELDS) {
        let lf = lf.wrapping_add(1);
        m.mem.set_i32(s + stack::LIST_FLD, lf);
        if lf >= m.mem.i32(list + stream_list::N) {
            return Ok(0);
        }
        m.mem.set_i32(s + stack::LIST_VAL, 0);
    }

    let lf = m.mem.i32(s + stack::LIST_FLD);
    let lv = m.mem.i32(s + stack::LIST_VAL);
    let ent = entry_at(m, list, lf);
    m.mem.set_i8(out_stm, m.mem.i8(ent + stream_entry::STM));
    let fields = m.mem.i32(ent + stream_entry::FIELDS);
    m.mem.set_i32(out_fld, i32::from(m.mem.u8(fields.wrapping_add(lv))));
    Ok(1)
}

/// C: `src/eci/bridge/eci_access.c`, `pvlist_size`.
pub fn pvlist_size(m: &mut Machine, p: Ref) -> R<i32> {
    if p == 0 {
        return Ok(0);
    }
    let hi = i32::from(m.mem.u8(p));
    let lo = i32::from(m.mem.u8(p + 1));
    Ok(((hi << 8) | lo) / 2)
}

/// C: `src/eci/bridge/eci_access.c`, `pvlist_name`.
pub fn pvlist_name(m: &mut Machine, d: Ref, p: Ref, i: i32) -> R<Ref> {
    let hi = m.mem.u8(p.wrapping_add(2 + i * 2));
    let lo = m.mem.u8(p.wrapping_add(3 + i * 2));
    let vd = vardesc(m, d, hi, lo, 0)?;

    if vd == 0 {
        return Ok(m.lit(b""));
    }
    Ok(m.mem.i32(vd))
}

/// C: `src/eci/bridge/eci_access.c`, `pvlist_val`.
pub fn pvlist_val(m: &mut Machine, d: Ref, p: Ref, i: i32) -> R<i32> {
    let hi = m.mem.u8(p.wrapping_add(2 + i * 2));
    let lo = m.mem.u8(p.wrapping_add(3 + i * 2));
    let at = varloc(m, d, hi, lo, 0)?;
    Ok(m.mem.i32(at))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn printf_formats_one_integer_like_c() {
        let f = |fmt: &[u8], v: i32| c_format_int(fmt, v).unwrap();
        assert_eq!(f(b"%d", -42), b"-42");
        assert_eq!(f(b"%ld", 7), b"7");
        assert_eq!(f(b"%d ", 3), b"3 ");
        assert_eq!(f(b"%5d|", 12), b"   12|");
        assert_eq!(f(b"%-5d|", 12), b"12   |");
        assert_eq!(f(b"%05d", -12), b"-0012");
        assert_eq!(f(b"%+d", 5), b"+5");
        assert_eq!(f(b"%.3d", 5), b"005");
        assert_eq!(f(b"%x %%", 255), b"ff %");
        assert_eq!(f(b"%#X", 255), b"0XFF");
        assert_eq!(f(b"%u", -1), b"4294967295");
        assert_eq!(f(b"%hd", 0x1_8001), b"-32767");
        assert_eq!(f(b"%d", i32::MIN), b"-2147483648");
        assert!(c_format_int(b"%d %d", 1).is_none());
        assert!(c_format_int(b"%s", 1).is_none());
    }

    #[test]
    fn strtol_reads_like_c_with_base_zero() {
        assert_eq!(c_strtol(b"123"), (123, 3, false));
        assert_eq!(c_strtol(b"  -0x1f!"), (-31, 7, false));
        assert_eq!(c_strtol(b"017"), (15, 3, false));
        assert_eq!(c_strtol(b"089"), (0, 1, false));
        assert_eq!(c_strtol(b"0x"), (0, 1, false));
        assert_eq!(c_strtol(b""), (0, 0, false));
        assert_eq!(c_strtol(b"abc"), (0, 0, false));
        assert_eq!(c_strtol(b"-"), (0, 0, false));
        assert_eq!(c_strtol(b"2147483647"), (i32::MAX, 10, false));
        assert_eq!(c_strtol(b"2147483648"), (i32::MAX, 10, true));
        assert_eq!(c_strtol(b"-2147483648"), (i32::MIN, 11, false));
        assert_eq!(c_strtol(b"-99999999999"), (i32::MIN, 12, true));
    }

    #[test]
    fn legal_numbers_need_the_whole_string() {
        let mut m = Machine::new();
        let out = m.mem.alloc(4);
        let s = m.mem.strdup(b"-12");
        assert_eq!(legal_int(&mut m, s, out), 1);
        assert_eq!(m.mem.i32(out), -12);
        let s = m.mem.strdup(b"12x");
        assert_eq!(legal_long(&mut m, s, out), 0);
        let s = m.mem.strdup(b"99999999999");
        assert_eq!(legal_long(&mut m, s, 0), 0);
        let s = m.mem.strdup(b"");
        assert_eq!(legal_int(&mut m, s, 0), 1);
    }

    #[test]
    fn prefix_and_same_character_helpers() {
        let mut m = Machine::new();
        let a = m.mem.strdup(b"---");
        let b = m.mem.strdup(b"-a");
        let e = m.mem.strdup(b"");
        assert_eq!(allchrs(&m, a, b'-' as i8), 1);
        assert_eq!(allchrs(&m, b, b'-' as i8), 0);
        assert_eq!(allchrs(&m, e, b'-' as i8), 1);
        let s = m.mem.strdup(b"undefined");
        let p = m.mem.strdup(b"und");
        assert_eq!(strprefix(&m, s, p), 1);
        assert_eq!(strprefix(&m, p, s), 0);
        assert_eq!(strprefix(&m, s, e), 1);
    }

    #[test]
    fn variable_list_size_is_big_endian_pairs() {
        let mut m = Machine::new();
        let p = m.mem.alloc(4);
        m.mem.write(p, &[0x01, 0x02]);
        assert_eq!(pvlist_size(&mut m, p).unwrap(), 0x0102 / 2);
        assert_eq!(pvlist_size(&mut m, 0).unwrap(), 0);
    }

    #[test]
    fn stream_lists_from_a_specification() {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let list = m.mem.alloc(stream_list::SIZE as usize);
        let spec = m.mem.alloc(16);
        m.mem.write(spec, &[2, 3, 4, 0, 2, 0, 5, 1, 0]);
        assert_eq!(fill_stream_list(&mut m, d, list, spec).unwrap(), 1);
        assert_eq!(m.mem.i32(list + stream_list::N), 2);
        assert_eq!(num_fields(&mut m, list).unwrap(), 3 + 1);
        let e0 = entry_at(&m, list, 0);
        assert_eq!(m.mem.i8(e0 + stream_entry::STM), 3);
        let f0 = m.mem.i32(e0 + stream_entry::FIELDS);
        assert_eq!(m.mem.slice(f0, 3), &[0, 2, 5]);

        let s = m.mem.alloc(stack::SIZE as usize);
        m.mem.set_i32(d + state::STACK, s);
        let out_stm = m.mem.alloc(4);
        let out_fld = m.mem.alloc(4);
        let mut seen = Vec::new();
        let mut ok = first_field(&mut m, d, list, out_stm, out_fld).unwrap();
        while ok != 0 {
            seen.push((m.mem.i8(out_stm), m.mem.i32(out_fld)));
            ok = next_field(&mut m, d, list, out_stm, out_fld).unwrap();
        }
        assert_eq!(seen, vec![(3, 0), (3, 2), (3, 5), (1, 0)]);

        free_stream_list(&mut m, list).unwrap();
        assert_eq!(m.mem.i32(list + stream_list::E), 0);
    }
}
