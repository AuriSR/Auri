//! Translated from `src/eci/bridge/eci_deltainit2.c`.

use crate::bridge::layout::eloqc;
use crate::bridge::{createStreamArrays, initStreamArray, setUserDictInputStream};
use crate::delta::layout::{stack, state, vars};
use crate::delta::vback;
use crate::machine::{Machine, R};
use crate::mem::Ref;

const KIND_INDIRECT: i32 = -4;

const FIELD_LIST_END: i8 = -1;

const STREAM_NAMES: [&[u8]; 28] = [
    b"F0", b"F1", b"F2", b"F3", b"F4", b"F5", b"B1", b"B2", b"B3", b"B4", b"B5", b"FNP", b"FNZ", b"FTP", b"FTZ", b"TL", b"OQ", b"FL", b"DI", b"AV",
    b"AH", b"AF", b"A1F", b"A2F", b"A3F", b"A4F", b"A5F", b"AB",
];

const STREAM_COUNT: i16 = STREAM_NAMES.len() as i16;

/// `TOKEN_KIND(t)`
fn token_kind(m: &Machine, t: Ref) -> i32 {
    m.mem.i16(t) as i32
}

/// `TOKEN_VALUE(t)`
fn token_value(m: &Machine, t: Ref) -> i32 {
    m.mem.i16(t + 2) as i32
}

/// `EVV_AT(delta_stack *, d->stack)->nsq_fields`
fn nsq_fields(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(m.mem.i32(d + state::STACK) + stack::NSQ_FIELDS)
}

/// `EVV_AT(delta_vars *, d->vars)->nsq_marks`
fn nsq_marks(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(m.mem.i32(d + state::VARS) + vars::NSQ_MARKS)
}

/// C: `src/eci/bridge/eci_deltainit2.c`, `initStreamArrays`.
pub fn initStreamArrays(m: &mut Machine, d: Ref) -> R<i32> {
    let e = m.mem.i32(d + state::ELOQC);
    if m.mem.i32(e + eloqc::STREAMS) != 0 {
        return Ok(1);
    }
    m.mem.set_i32(e + eloqc::STREAMS, 1);

    createStreamArrays(m, d, STREAM_COUNT)?;
    let mut i: i16 = 0;
    while i < STREAM_COUNT {
        let name = m.lit(STREAM_NAMES[i as usize]);
        if initStreamArray(m, d, i, name)? == 0 {
            return Ok(0);
        }
        i += 1;
    }

    Ok(1)
}

/// C: `src/eci/bridge/eci_deltainit2.c`, `init_user_dicts`.
pub fn init_user_dicts(m: &mut Machine, d: Ref, a: Ref, b: Ref, c: Ref) -> R<i32> {
    let inp = m.lit(b"inp");
    setUserDictInputStream(m, d, inp)?;

    m.mem.set_i16(a + 2, 0);
    m.mem.set_i16(b + 2, 1);
    m.mem.set_i16(c + 2, 2);
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltainit2.c`, `clearnonseqIndex`.
pub fn clearnonseqIndex(m: &mut Machine, d: Ref) -> R<()> {
    let p = nsq_fields(m, d);
    m.mem.set_i8(p, FIELD_LIST_END);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltainit2.c`, `setnonseqIndex`.
pub fn setnonseqIndex(m: &mut Machine, d: Ref, field: i8) -> R<()> {
    let mut i: i32 = 0;

    while m.mem.i8(nsq_fields(m, d) + i) != FIELD_LIST_END {
        if m.mem.i8(nsq_fields(m, d) + i) == field {
            return Ok(());
        }
        i += 1;
    }

    let p = nsq_fields(m, d);
    m.mem.set_i8(p + i, field);
    let p = nsq_fields(m, d);
    m.mem.set_i8(p + i + 1, FIELD_LIST_END);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltainit2.c`, `setNonSequential`.
pub fn setNonSequential(m: &mut Machine, d: Ref, count_tok: Ref, va: &[i32]) -> R<i32> {
    let mut i: i32 = 0;
    while i < m.mem.u8(d + state::NSTMTS) as i32 {
        let p = nsq_marks(m, d);
        m.mem.set_i8(p + i, 0);
        i += 1;
    }
    clearnonseqIndex(m, d)?;

    let mut left = token_value(m, count_tok);
    if left <= 0 {
        return Ok(0);
    }

    let mut next = 0usize;
    let mut one = va.get(next).copied().unwrap_or(0);
    next += 1;

    while left != 0 && one != 0 {
        let stm = if token_kind(m, one) == KIND_INDIRECT { token_value(m, one) } else { token_kind(m, one) };

        if stm >= 0 && stm < m.mem.u8(d + state::NSTMTS) as i32 {
            let p = nsq_marks(m, d);
            m.mem.set_i8(p + stm, 1);
            setnonseqIndex(m, d, stm as i8)?;
        }

        one = va.get(next).copied().unwrap_or(0);
        next += 1;
        left -= 1;
    }

    Ok(0)
}

/// C: `src/eci/bridge/eci_deltainit2.c`, `backtrack_function`.
pub fn backtrack_function(m: &mut Machine, d: Ref, slot: Ref) -> R<i32> {
    if m.mem.i32(d + state::UNKNOWN_3C) != 0 {
        let rc = m.mem.i32(d + state::UNKNOWN_3C);
        m.mem.set_i32(d + state::UNKNOWN_3C, 0);
        return Ok(rc);
    }

    let depth = m.mem.i32(slot);
    let rc = vback(m, d, depth)?;
    m.mem.set_i32(slot, 0);
    Ok(rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn small(n: u8) -> (Machine, Ref) {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let s = m.mem.alloc(stack::SIZE as usize);
        let v = m.mem.alloc(vars::SIZE as usize);
        m.mem.set_i32(d + state::STACK, s);
        m.mem.set_i32(d + state::VARS, v);
        m.mem.set_u8(d + state::NSTMTS, n);
        let f = m.mem.alloc(n as usize + 1);
        let k = m.mem.alloc(n as usize);
        m.mem.set_i32(s + stack::NSQ_FIELDS, f);
        m.mem.set_i32(v + vars::NSQ_MARKS, k);
        (m, d)
    }

    #[test]
    fn nonseq_index_adds_once() {
        let (mut m, d) = small(6);
        clearnonseqIndex(&mut m, d).unwrap();
        setnonseqIndex(&mut m, d, 3).unwrap();
        setnonseqIndex(&mut m, d, 1).unwrap();
        setnonseqIndex(&mut m, d, 3).unwrap();
        let f = nsq_fields(&m, d);
        assert_eq!(m.mem.i8(f), 3);
        assert_eq!(m.mem.i8(f + 1), 1);
        assert_eq!(m.mem.i8(f + 2), -1);
    }

    #[test]
    fn set_non_sequential_marks() {
        let (mut m, d) = small(6);
        let count = m.mem.alloc(4);
        m.mem.set_i16(count + 2, 3);
        let direct = m.mem.alloc(4);
        m.mem.set_i16(direct, 2);
        let indirect = m.mem.alloc(4);
        m.mem.set_i16(indirect, -4);
        m.mem.set_i16(indirect + 2, 5);
        let out_of_range = m.mem.alloc(4);
        m.mem.set_i16(out_of_range, 9);
        assert_eq!(setNonSequential(&mut m, d, count, &[direct, indirect, out_of_range]).unwrap(), 0);
        let k = nsq_marks(&m, d);
        let marks: Vec<i8> = (0..6).map(|i| m.mem.i8(k + i)).collect();
        assert_eq!(marks, [0, 0, 1, 0, 0, 1]);
        let f = nsq_fields(&m, d);
        assert_eq!((m.mem.i8(f), m.mem.i8(f + 1), m.mem.i8(f + 2)), (2, 5, -1));
    }
}
