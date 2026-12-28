//! Translated from `src/eci/bridge/eci_stmarray.c`.

use crate::bridge::layout::{delta_lang, stream_array, stream_array_list, time_value_pair};
use crate::bridge::*;
use crate::delta::layout::{delta_fixed_int, state, DG_FIXED};
use crate::delta::libc::{cpp_delete, cpp_new, ralStrIcmp, strcpy};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const ESCAPE: u32 = 0xffff;
/// `STREAM_BYTES`.
const STREAM_BYTES: i32 = stream_array::SIZE;
const STREAM_HEAD: i32 = stream_array::SIZE;
/// `QUEUE_ROOM`.
const QUEUE_ROOM: u16 = 0x12c;

fn pair(time: u16, value: i16) -> u32 {
    time as u32 | ((value as u16 as u32) << 16)
}

/// `GEN(d)`
fn gen_lang(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::DLANG)
}

/// `GEN_LIST(d)`.
fn gen_list(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(gen_lang(m, d) + delta_lang::LIST)
}

/// `&l->streams[i]`.
fn stream_at(m: &Machine, l: Ref, i: i32) -> Ref {
    m.mem.i32(l + stream_array_list::STREAMS).wrapping_add(STREAM_BYTES.wrapping_mul(i))
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sa_dtor`.
pub fn sa_dtor(m: &mut Machine, s: Ref) -> R<()> {
    if m.mem.i32(s + stream_array::NAME) != 0 {
        cpp_delete(m, m.mem.i32(s + stream_array::NAME))?;
        m.mem.set_i32(s + stream_array::NAME, 0);
    }
    tvq_dtor(m, s + stream_array::QUEUE)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sa_destroy`.
pub fn sa_destroy(m: &mut Machine, s: Ref, how: i32) -> R<Ref> {
    if how & 2 != 0 {
        let mut n = m.mem.i32(s.wrapping_sub(STREAM_HEAD));
        let stride = STREAM_BYTES;
        let mut at = s.wrapping_add(stride.wrapping_mul(n));

        loop {
            n = n.wrapping_sub(1);
            if n < 0 {
                break;
            }
            at = at.wrapping_sub(stride);
            sa_dtor(m, at)?;
        }

        if how & 1 != 0 {
            cpp_delete(m, s.wrapping_sub(STREAM_HEAD))?;
        }
        return Ok(s.wrapping_sub(STREAM_HEAD));
    }

    sa_dtor(m, s)?;
    if how & 1 != 0 {
        cpp_delete(m, s)?;
    }
    Ok(s)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sa_setName`.
pub fn sa_setName(m: &mut Machine, s: Ref, name: Ref) -> R<()> {
    if m.mem.i32(s + stream_array::NAME) != 0 {
        cpp_delete(m, m.mem.i32(s + stream_array::NAME))?;
    }

    let n = (m.mem.strlen(name) as u32).wrapping_add(1);
    let p = cpp_new(m, n)?;
    m.mem.set_i32(s + stream_array::NAME, p);
    strcpy(m, p, name)?;
    Ok(())
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sa_appendValue`.
pub fn sa_appendValue(m: &mut Machine, s: Ref, when: u32, value: i16) -> R<i32> {
    let mut ok;

    if when < m.mem.u32(s + stream_array::WRITTEN) {
        return Ok(0);
    }

    let gap = when.wrapping_sub(m.mem.u32(s + stream_array::WRITTEN));
    let q = s + stream_array::QUEUE;

    if gap < ESCAPE {
        ok = tvq_push(m, q, pair(gap as u16, value))?;
    } else {
        ok = tvq_push(m, q, pair(ESCAPE as u16, value))?;
        if ok != 0 {
            ok = tvq_push(m, q, pair((when >> 16) as u16, (when & 0xffff) as i16))?;
        }
    }

    m.mem.set_u32(s + stream_array::WRITTEN, when);
    Ok(ok)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sa_fetchNext`.
pub fn sa_fetchNext(m: &mut Machine, s: Ref, when: Ref, value: Ref) -> R<i32> {
    let q = s + stream_array::QUEUE;

    if tvq_isEmpty(m, q)? != 0 {
        return Ok(0);
    }

    let mark = m.mem.stack_mark();
    let p = m.mem.stack_alloc(time_value_pair::SIZE as usize);
    tvq_pop(m, q, p)?;
    m.mem.set_i32(value, m.mem.i16(p + time_value_pair::VALUE) as i32);

    // In C the time is signed: there a pause of 32,768 ms and more is negative, and sound where silence was asked for.
    if m.mem.u16(p + time_value_pair::TIME) as u32 == ESCAPE {
        if tvq_isEmpty(m, q)? != 0 {
            m.mem.stack_release(mark);
            return Ok(0);
        }
        tvq_pop(m, q, p)?;
        let w = ((m.mem.u16(p + time_value_pair::TIME) as u32) << 16) | m.mem.i16(p + time_value_pair::VALUE) as u16 as u32;
        m.mem.set_u32(when, w);
    } else {
        let w = (m.mem.u16(p + time_value_pair::TIME) as u32).wrapping_add(m.mem.u32(s + stream_array::READ));
        m.mem.set_u32(when, w);
    }

    m.mem.set_u32(s + stream_array::READ, m.mem.u32(when));
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sa_deleteSegment`.
pub fn sa_deleteSegment(_m: &mut Machine, _s: Ref, _d: Ref, _a: u32, _b: u32) -> R<()> {
    Ok(())
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_build`.
pub fn sal_build(m: &mut Machine, l: Ref, d: Ref, count: i16) -> R<i32> {
    let n = count as i32;
    let bytes = n.wrapping_mul(STREAM_BYTES).wrapping_add(STREAM_HEAD) as u32;
    let room = cpp_new(m, bytes)?;

    let _ = d;

    if room != 0 {
        let mut left = n;

        m.mem.set_i32(room, n);
        let mut at = room + STREAM_HEAD;
        loop {
            left = left.wrapping_sub(1);
            if left < 0 {
                break;
            }
            tvq_ctor(m, at + stream_array::QUEUE, QUEUE_ROOM)?;
            m.mem.set_i32(at + stream_array::NAME, 0);
            m.mem.set_u32(at + stream_array::WRITTEN, 0);
            at = at.wrapping_add(STREAM_BYTES);
        }
        m.mem.set_i32(l + stream_array_list::STREAMS, room + STREAM_HEAD);
    } else {
        m.mem.set_i32(l + stream_array_list::STREAMS, 0);
    }

    if m.mem.i32(l + stream_array_list::STREAMS) == 0 {
        return Ok(0);
    }

    m.mem.set_i16(l + stream_array_list::COUNT, count);
    Ok(1)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_dtor`.
pub fn sal_dtor(m: &mut Machine, l: Ref) -> R<()> {
    if m.mem.i32(l + stream_array_list::STREAMS) != 0 {
        sa_destroy(m, m.mem.i32(l + stream_array_list::STREAMS), 3)?;
        m.mem.set_i32(l + stream_array_list::STREAMS, 0);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_addName`.
pub fn sal_addName(m: &mut Machine, l: Ref, name: Ref) -> R<i32> {
    use stream_array_list::{COUNT, NAMED};

    if m.mem.i16(l + NAMED) >= m.mem.i16(l + COUNT) {
        return Ok(-1);
    }

    let s = stream_at(m, l, m.mem.i16(l + NAMED) as i32);
    let named = m.mem.i16(l + NAMED);
    m.mem.set_i16(l + NAMED, (named as i32 + 1) as i16);
    sa_setName(m, s, name)?;
    Ok(m.mem.i16(l + NAMED) as i32 - 1)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_findStream`.
pub fn sal_findStream(m: &mut Machine, l: Ref, name: Ref) -> R<i16> {
    let mut i: i16 = 0;

    while i < m.mem.i16(l + stream_array_list::COUNT) {
        let sn = m.mem.i32(stream_at(m, l, i as i32) + stream_array::NAME);
        if ralStrIcmp(m, 0, name, sn)? == 0 {
            return Ok(i);
        }
        i = i.wrapping_add(1);
    }
    Ok(-1)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_clear`.
pub fn sal_clear(m: &mut Machine, l: Ref, d: Ref, which: i16) -> R<()> {
    let s = stream_at(m, l, which as i32);

    tvq_reset(m, s + stream_array::QUEUE)?;
    let zero = m.mem.u32(gen_lang(m, d) + delta_lang::ZERO);
    m.mem.set_u32(s + stream_array::WRITTEN, zero);
    m.mem.set_u32(s + stream_array::READ, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_clearAll`.
pub fn sal_clearAll(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let mut i: i16 = 0;

    while i < m.mem.i16(l + stream_array_list::COUNT) {
        let s = stream_at(m, l, i as i32);

        tvq_reset(m, s + stream_array::QUEUE)?;
        let zero = m.mem.u32(gen_lang(m, d) + delta_lang::ZERO);
        m.mem.set_u32(s + stream_array::WRITTEN, zero);
        m.mem.set_u32(s + stream_array::READ, 0);
        i = i.wrapping_add(1);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_deleteSegment`.
pub fn sal_deleteSegment(m: &mut Machine, l: Ref, d: Ref, which: i16, a: u32, b: u32) -> R<()> {
    let s = stream_at(m, l, which as i32);
    sa_deleteSegment(m, s, d, a, b)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `sal_deleteAllSegments`.
pub fn sal_deleteAllSegments(m: &mut Machine, l: Ref, d: Ref, a: u32, b: u32) -> R<()> {
    let mut i: i16 = 0;

    while i < m.mem.i16(l + stream_array_list::COUNT) {
        let s = stream_at(m, l, i as i32);
        sa_deleteSegment(m, s, d, a, b)?;
        i = i.wrapping_add(1);
    }
    Ok(())
}

/// C: `src/eci/bridge/eci_stmarray.c`, `stmarray_new`.
pub fn stmarray_new(m: &mut Machine, d: Ref) -> R<i32> {
    if d == 0 || gen_lang(m, d) == 0 {
        return Ok(0);
    }

    let l = cpp_new(m, stream_array_list::SIZE as u32)?;
    if l != 0 {
        m.mem.set_i32(l + stream_array_list::STREAMS, 0);
        m.mem.set_i16(l + stream_array_list::COUNT, 0);
        m.mem.set_i16(l + stream_array_list::NAMED, 0);
    }
    let g = gen_lang(m, d);
    m.mem.set_i32(g + delta_lang::LIST, l);

    if gen_list(m, d) == 0 {
        return Ok(-2);
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `stmarray_delete`.
pub fn stmarray_delete(m: &mut Machine, d: Ref) -> R<i32> {
    if d == 0 || gen_lang(m, d) == 0 {
        return Ok(0);
    }

    if gen_list(m, d) != 0 {
        sal_dtor(m, gen_list(m, d))?;
        cpp_delete(m, gen_list(m, d))?;
    }
    let g = gen_lang(m, d);
    m.mem.set_i32(g + delta_lang::LIST, 0);
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `createStreamArrays`.
pub fn createStreamArrays(m: &mut Machine, d: Ref, count: i16) -> R<i32> {
    if count <= 0 {
        return Ok(0);
    }
    if m.mem.i32(gen_list(m, d) + stream_array_list::STREAMS) != 0 {
        return Ok(0);
    }
    if sal_build(m, gen_list(m, d), d, count)? == 0 {
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `initStreamArray`.
pub fn initStreamArray(m: &mut Machine, d: Ref, which: i16, name: Ref) -> R<i32> {
    Ok((sal_addName(m, gen_list(m, d), name)? == which as i32) as i32)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `streamArrayCount`.
pub fn streamArrayCount(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(m.mem.i16(gen_list(m, d) + stream_array_list::COUNT) as i32)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `arrayStreamFind`.
pub fn arrayStreamFind(m: &mut Machine, d: Ref, name: Ref) -> R<i32> {
    Ok(sal_findStream(m, gen_list(m, d), name)? as i32)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `arrayStreamLastOffset`.
pub fn arrayStreamLastOffset(m: &mut Machine, d: Ref, which: i16) -> R<i32> {
    let s = stream_at(m, gen_list(m, d), which as i32);
    Ok(m.mem.u32(s + stream_array::WRITTEN) as i32)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `arrayStreamFirstVal`.
pub fn arrayStreamFirstVal(m: &mut Machine, d: Ref, which: i16, when: Ref, value: Ref) -> R<i32> {
    let s = stream_at(m, gen_list(m, d), which as i32);
    sa_fetchNext(m, s, when, value)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `arrayStreamNextVal`.
pub fn arrayStreamNextVal(m: &mut Machine, d: Ref, which: i16, when: Ref, value: Ref) -> R<i32> {
    let s = stream_at(m, gen_list(m, d), which as i32);
    sa_fetchNext(m, s, when, value)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `resetStreamArrayC`.
pub fn resetStreamArrayC(m: &mut Machine, d: Ref) -> R<i32> {
    sal_clearAll(m, gen_list(m, d), d)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `resetStreamArrayStreamC`.
pub fn resetStreamArrayStreamC(m: &mut Machine, d: Ref, which: Ref) -> R<i32> {
    let w = m.mem.i16(which + 2);
    sal_clear(m, gen_list(m, d), d, w)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `deleteStreamArray`.
pub fn deleteStreamArray(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    let a1 = m.mem.u32(a + 4);
    let b1 = m.mem.u32(b + 4);
    sal_deleteAllSegments(m, gen_list(m, d), d, a1, b1)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `deleteStreamArrayStream`.
pub fn deleteStreamArrayStream(m: &mut Machine, d: Ref, which: Ref, a: Ref, b: Ref) -> R<i32> {
    let w = m.mem.i16(which + 2);
    let a1 = m.mem.u32(a + 4);
    let b1 = m.mem.u32(b + 4);
    sal_deleteSegment(m, gen_list(m, d), d, w, a1, b1)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `value_of_cell`.
fn value_of_cell(m: &Machine, cell: Ref) -> i32 {
    if m.mem.i16(cell) as i32 == DG_FIXED as i32 {
        delta_fixed_int(m.mem.i32(cell + 4))
    } else {
        m.mem.i32(cell + 4)
    }
}

/// C: `src/eci/bridge/eci_stmarray.c`, `addStreamArrayPtValC`.
pub fn addStreamArrayPtValC(m: &mut Machine, d: Ref, stream: Ref, when: Ref, value: Ref) -> R<i32> {
    let s = stream_at(m, gen_list(m, d), m.mem.i16(stream + 2) as i32);
    let t = value_of_cell(m, value) as u32;
    let v = m.mem.i16(when + 2);
    Ok((sa_appendValue(m, s, t, v)? == 0) as i32)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `addStreamArraySsValC`.
pub fn addStreamArraySsValC(m: &mut Machine, d: Ref, stream: Ref, when: Ref, first: Ref, second: Ref) -> R<i32> {
    let s = stream_at(m, gen_list(m, d), m.mem.i16(stream + 2) as i32);
    let t = value_of_cell(m, first) as u32;
    let v = m.mem.i16(when + 2);
    if sa_appendValue(m, s, t, v)? == 0 {
        return Ok(1);
    }

    let s = stream_at(m, gen_list(m, d), m.mem.i16(stream + 2) as i32);
    let t = value_of_cell(m, second) as u32;
    let v = m.mem.i16(when + 2);
    Ok((sa_appendValue(m, s, t, v)? == 0) as i32)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `printStreamArrays`.
pub fn printStreamArrays(_m: &mut Machine) -> R<i32> {
    Ok(0)
}

/// C: `src/eci/bridge/eci_stmarray.c`, `printAllStreamArrays`.
pub fn printAllStreamArrays(_m: &mut Machine) -> R<i32> {
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pairs_fold_like_the_struct_in_memory() {
        let mut m = Machine::new();
        let p = m.mem.alloc(4);
        m.mem.set_u32(p, pair(0x1234, -2));
        assert_eq!(m.mem.u16(p + time_value_pair::TIME), 0x1234);
        assert_eq!(m.mem.i16(p + time_value_pair::VALUE), -2);
    }

    #[test]
    fn cells_hold_a_whole_number() {
        let mut m = Machine::new();
        let c = m.mem.alloc(8);
        m.mem.set_i16(c, 0);
        m.mem.set_i32(c + 4, 77_777);
        assert_eq!(value_of_cell(&m, c), 77_777);
        m.mem.set_i16(c, DG_FIXED as i16);
        assert_eq!(value_of_cell(&m, c), 7);
    }
}
