//! Translated from `src/eci/util/eci_dynabuf.c`.

use crate::bridge::layout::dyna_buf;
use crate::machine::{Machine, R};
use crate::mem::Ref;

fn base_at(m: &Machine, b: Ref, i: u32) -> i8 {
    let base = m.mem.i32(b + dyna_buf::BASE);
    m.mem.i8(base.wrapping_add(i as i32))
}

/// `b->base[i] = c`
fn set_base_at(m: &mut Machine, b: Ref, i: u32, c: i8) {
    let base = m.mem.i32(b + dyna_buf::BASE);
    m.mem.set_i8(base.wrapping_add(i as i32), c);
}

fn used(m: &Machine, b: Ref) -> u32 {
    m.mem.u32(b + dyna_buf::USED)
}

fn set_used_field(m: &mut Machine, b: Ref, v: u32) {
    m.mem.set_u32(b + dyna_buf::USED, v);
}

fn at(m: &Machine, b: Ref) -> u32 {
    m.mem.u32(b + dyna_buf::AT)
}

fn set_at(m: &mut Machine, b: Ref, v: u32) {
    m.mem.set_u32(b + dyna_buf::AT, v);
}

/// C: `src/eci/util/eci_dynabuf.c`, `roundUp` (static).
fn roundUp(n: u32) -> u32 {
    if n == 0 {
        return 16;
    }
    ((n.wrapping_sub(1) >> 4).wrapping_add(1)) << 4
}

/// C: `src/eci/util/eci_dynabuf.c`, `resize` (static).
fn resize(m: &mut Machine, b: Ref, n: u32) -> R<i32> {
    if n == 0 {
        return Ok(0);
    }
    if m.mem.i32(b + dyna_buf::BASE) == 0 {
        let p = m.mem.alloc(n as usize);
        m.mem.set_i32(b + dyna_buf::BASE, p);
        if m.mem.i32(b + dyna_buf::BASE) == 0 {
            return Ok(0);
        }
    } else {
        let old = m.mem.i32(b + dyna_buf::BASE);
        let p = m.mem.realloc(old, n as usize);
        if p == 0 {
            return Ok(0);
        }
        m.mem.set_i32(b + dyna_buf::BASE, p);
    }
    m.mem.set_u32(b + dyna_buf::ROOM, n);
    Ok(1)
}

/// C: `src/eci/util/eci_dynabuf.c`, `setUsed` (static).
fn setUsed(m: &mut Machine, b: Ref, n: u32) -> R<i32> {
    if m.mem.u32(b + dyna_buf::ROOM) < n.wrapping_add(1) && resize(m, b, roundUp(n.wrapping_add(1)))? == 0 {
        return Ok(0);
    }
    set_used_field(m, b, n);
    Ok(1)
}

/// `sprintf(out, "%d", v)`
fn sprintf_d(m: &mut Machine, out: Ref, v: i32) {
    let text = format!("{v}");
    m.mem.set_cstr(out, text.as_bytes());
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufNew`.
pub fn dynaBufNew(m: &mut Machine, size: u32) -> R<Ref> {
    let mut size = size;
    if size == 0 {
        size = 15;
    }
    let b = m.mem.alloc(dyna_buf::SIZE as usize);
    if b == 0 {
        return Ok(0);
    }
    m.mem.set_i32(b + dyna_buf::BASE, 0);
    if resize(m, b, roundUp(size.wrapping_add(1)))? == 0 {
        m.mem.free(b);
        return Ok(0);
    }
    set_base_at(m, b, 0, 0);
    set_used_field(m, b, 0);
    set_at(m, b, 0);
    Ok(b)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufDelete`.
pub fn dynaBufDelete(m: &mut Machine, b: Ref) -> R<i32> {
    if b != 0 {
        let base = m.mem.i32(b + dyna_buf::BASE);
        if base != 0 {
            m.mem.free(base);
        }
        m.mem.free(b);
    }
    Ok(0)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufReset`.
pub fn dynaBufReset(m: &mut Machine, b: Ref) -> R<Ref> {
    set_used_field(m, b, 0);
    set_base_at(m, b, 0, 0);
    set_at(m, b, 0);
    Ok(b)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufAddChar`.
pub fn dynaBufAddChar(m: &mut Machine, b: Ref, c: i8, insert: i32) -> R<i32> {
    if (insert != 0 || at(m, b) == used(m, b)) && setUsed(m, b, used(m, b).wrapping_add(1))? == 0 {
        return Ok(0);
    }

    if insert != 0 {
        let mut i = used(m, b);
        while i >= at(m, b).wrapping_add(1) {
            let ch = base_at(m, b, i.wrapping_sub(1));
            set_base_at(m, b, i, ch);
            i = i.wrapping_sub(1);
        }
    } else if at(m, b) == used(m, b).wrapping_sub(1) {
        let u = used(m, b);
        set_base_at(m, b, u, 0);
    }

    let a = at(m, b);
    set_base_at(m, b, a, c);
    set_at(m, b, a.wrapping_add(1));
    Ok(1)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufAddString`.
pub fn dynaBufAddString(m: &mut Machine, b: Ref, s: Ref, insert: i32) -> R<i32> {
    let mut s = s;
    let mut n = m.mem.strlen(s) as u32;

    if insert == 0 {
        let spare = used(m, b).wrapping_sub(at(m, b));
        n = n.saturating_sub(spare);
    }

    if n != 0 {
        if setUsed(m, b, used(m, b).wrapping_add(n))? == 0 {
            return Ok(0);
        }
        let u = used(m, b);
        set_base_at(m, b, u, 0);
        if insert != 0 {
            let mut i = used(m, b).wrapping_sub(1);
            while i >= at(m, b).wrapping_add(n) {
                let ch = base_at(m, b, i.wrapping_sub(n));
                set_base_at(m, b, i, ch);
                i = i.wrapping_sub(1);
            }
        }
    }

    while m.mem.i8(s) != 0 {
        let ch = m.mem.i8(s);
        let a = at(m, b);
        set_base_at(m, b, a, ch);
        set_at(m, b, a.wrapping_add(1));
        s = s.wrapping_add(1);
    }
    Ok(1)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufAddInt`.
pub fn dynaBufAddInt(m: &mut Machine, b: Ref, v: i32, insert: i32) -> R<i32> {
    let mark = m.mem.stack_mark();
    let spelt = m.mem.stack_alloc(16);
    sprintf_d(m, spelt, v);
    let r = dynaBufAddString(m, b, spelt, insert)?;
    m.mem.stack_release(mark);
    Ok(r)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufAddDynaBuf`.
pub fn dynaBufAddDynaBuf(m: &mut Machine, b: Ref, src: Ref, insert: i32) -> R<i32> {
    let n = if insert != 0 {
        used(m, src)
    } else {
        let spare = used(m, b).wrapping_sub(at(m, b));
        used(m, src).saturating_sub(spare)
    };

    if n != 0 {
        if setUsed(m, b, used(m, b).wrapping_add(n))? == 0 {
            return Ok(0);
        }
        if insert != 0 {
            let mut i = used(m, b);
            while i >= at(m, b).wrapping_add(n) {
                let ch = base_at(m, b, i.wrapping_sub(n));
                set_base_at(m, b, i, ch);
                i = i.wrapping_sub(1);
            }
        }
    }

    let mut i: u32 = 0;
    while i < used(m, src) {
        let ch = base_at(m, src, i);
        let a = at(m, b);
        set_base_at(m, b, a, ch);
        set_at(m, b, a.wrapping_add(1));
        i = i.wrapping_add(1);
    }
    let u = used(m, b);
    set_base_at(m, b, u, 0);
    Ok(1)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufDeleteChars`.
pub fn dynaBufDeleteChars(m: &mut Machine, b: Ref, n: u32) -> R<()> {
    if n >= used(m, b).wrapping_sub(at(m, b)) {
        let a = at(m, b);
        set_used_field(m, b, a);
        set_base_at(m, b, a, 0);
        return Ok(());
    }
    if n > 0 {
        let u = used(m, b).wrapping_sub(n);
        set_used_field(m, b, u);
        let mut i = at(m, b);
        while i <= used(m, b) {
            let ch = base_at(m, b, i.wrapping_add(n));
            set_base_at(m, b, i, ch);
            i = i.wrapping_add(1);
        }
    }
    Ok(())
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufLength`.
pub fn dynaBufLength(m: &mut Machine, b: Ref) -> R<u32> {
    Ok(used(m, b))
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufMoveRel`.
pub fn dynaBufMoveRel(m: &mut Machine, b: Ref, delta: i32) -> R<u32> {
    if delta < 0 {
        let back = delta.wrapping_neg() as u32;
        let a = at(m, b);
        set_at(m, b, a.saturating_sub(back));
    } else {
        let a = at(m, b).wrapping_add(delta as u32);
        set_at(m, b, a);
        if at(m, b) > used(m, b) {
            let u = used(m, b);
            set_at(m, b, u);
        }
    }
    Ok(at(m, b))
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufMoveAbs`.
pub fn dynaBufMoveAbs(m: &mut Machine, b: Ref, pos: i32) -> R<u32> {
    let a = if pos < 0 { used(m, b) } else { pos as u32 };
    set_at(m, b, a);
    Ok(at(m, b))
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufAtEnd`.
pub fn dynaBufAtEnd(m: &mut Machine, b: Ref) -> R<i32> {
    Ok((at(m, b) == used(m, b)) as i32)
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufChar`.
pub fn dynaBufChar(m: &mut Machine, b: Ref, i: i32) -> R<i8> {
    if i < 0 || (i as u32) > used(m, b) {
        return Ok(0);
    }
    Ok(base_at(m, b, i as u32))
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufCurrentChar`.
pub fn dynaBufCurrentChar(m: &mut Machine, b: Ref, advance: i32) -> R<i8> {
    if advance != 0 && at(m, b) < used(m, b) {
        let a = at(m, b);
        let c = base_at(m, b, a);
        set_at(m, b, a.wrapping_add(1));
        return Ok(c);
    }
    let a = at(m, b);
    Ok(base_at(m, b, a))
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufContents`.
pub fn dynaBufContents(m: &mut Machine, b: Ref) -> R<Ref> {
    Ok(m.mem.i32(b + dyna_buf::BASE))
}

/// C: `src/eci/util/eci_dynabuf.c`, `dynaBufExtract`.
pub fn dynaBufExtract(m: &mut Machine, b: Ref, from: i32, out: Ref, max: u32) -> R<Ref> {
    let mut from = from;
    let mut i: u32 = 0;

    if from < 0 || (from as u32) > used(m, b) {
        return Ok(0);
    }
    while i < max && (from as u32) < used(m, b) {
        let ch = base_at(m, b, from as u32);
        m.mem.set_i8(out.wrapping_add(i as i32), ch);
        from = from.wrapping_add(1);
        i = i.wrapping_add(1);
    }
    m.mem.set_i8(out.wrapping_add(i as i32), 0);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn contents(m: &mut Machine, b: Ref) -> Vec<u8> {
        let base = dynaBufContents(m, b).unwrap();
        m.mem.cstr(base).to_vec()
    }

    #[test]
    fn round_up_takes_sixteens() {
        assert_eq!(roundUp(0), 16);
        assert_eq!(roundUp(1), 16);
        assert_eq!(roundUp(16), 16);
        assert_eq!(roundUp(17), 32);
    }

    #[test]
    fn new_buffer_is_empty_with_room() {
        let mut m = Machine::new();
        let b = dynaBufNew(&mut m, 0).unwrap();
        assert_eq!(m.mem.u32(b + dyna_buf::ROOM), 16);
        assert_eq!(dynaBufLength(&mut m, b).unwrap(), 0);
        assert_eq!(dynaBufAtEnd(&mut m, b).unwrap(), 1);
        assert_eq!(contents(&mut m, b), b"");
    }

    #[test]
    fn add_chars_and_strings_grow_and_insert() {
        let mut m = Machine::new();
        let b = dynaBufNew(&mut m, 0).unwrap();
        let s = m.lit(b"hello world, this is longer than sixteen");
        assert_eq!(dynaBufAddString(&mut m, b, s, 0).unwrap(), 1);
        assert_eq!(contents(&mut m, b), b"hello world, this is longer than sixteen");
        assert!(m.mem.u32(b + dyna_buf::ROOM) > dynaBufLength(&mut m, b).unwrap());

        dynaBufReset(&mut m, b).unwrap();
        let abc = m.lit(b"abc");
        dynaBufAddString(&mut m, b, abc, 0).unwrap();
        dynaBufMoveAbs(&mut m, b, 1).unwrap();
        let xy = m.lit(b"XY");
        dynaBufAddString(&mut m, b, xy, 1).unwrap();
        assert_eq!(contents(&mut m, b), b"aXYbc");
        assert_eq!(at(&m, b), 3);

        dynaBufAddChar(&mut m, b, b'-' as i8, 1).unwrap();
        assert_eq!(contents(&mut m, b), b"aXY-bc");

        dynaBufMoveAbs(&mut m, b, 5).unwrap();
        let pq = m.lit(b"PQ");
        dynaBufAddString(&mut m, b, pq, 0).unwrap();
        assert_eq!(contents(&mut m, b), b"aXY-bPQ");

        dynaBufAddInt(&mut m, b, -42, 0).unwrap();
        assert_eq!(contents(&mut m, b), b"aXY-bPQ-42");
    }

    #[test]
    fn delete_move_and_extract() {
        let mut m = Machine::new();
        let b = dynaBufNew(&mut m, 0).unwrap();
        let s = m.lit(b"abcdef");
        dynaBufAddString(&mut m, b, s, 0).unwrap();
        dynaBufMoveAbs(&mut m, b, 1).unwrap();
        dynaBufDeleteChars(&mut m, b, 2).unwrap();
        assert_eq!(contents(&mut m, b), b"adef");
        assert_eq!(dynaBufMoveRel(&mut m, b, -5).unwrap(), 0);
        assert_eq!(dynaBufMoveRel(&mut m, b, 100).unwrap(), 4);
        assert_eq!(dynaBufMoveAbs(&mut m, b, -1).unwrap(), 4);
        assert_eq!(dynaBufChar(&mut m, b, 4).unwrap(), 0);
        assert_eq!(dynaBufChar(&mut m, b, 5).unwrap(), 0);
        assert_eq!(dynaBufChar(&mut m, b, 1).unwrap(), b'd' as i8);

        dynaBufMoveAbs(&mut m, b, 0).unwrap();
        assert_eq!(dynaBufCurrentChar(&mut m, b, 1).unwrap(), b'a' as i8);
        assert_eq!(dynaBufCurrentChar(&mut m, b, 0).unwrap(), b'd' as i8);

        let out = m.mem.alloc(16);
        assert_eq!(dynaBufExtract(&mut m, b, 1, out, 2).unwrap(), out);
        assert_eq!(m.mem.cstr(out), b"de");
        assert_eq!(dynaBufExtract(&mut m, b, 9, out, 2).unwrap(), 0);

        dynaBufMoveAbs(&mut m, b, 2).unwrap();
        dynaBufDeleteChars(&mut m, b, 10).unwrap();
        assert_eq!(contents(&mut m, b), b"ad");
        assert_eq!(dynaBufDelete(&mut m, b).unwrap(), 0);
    }

    #[test]
    fn add_dynabuf_inserts_and_overwrites() {
        let mut m = Machine::new();
        let b = dynaBufNew(&mut m, 0).unwrap();
        let src = dynaBufNew(&mut m, 0).unwrap();
        let s1 = m.lit(b"1234");
        let s2 = m.lit(b"ab");
        dynaBufAddString(&mut m, b, s1, 0).unwrap();
        dynaBufAddString(&mut m, src, s2, 0).unwrap();
        dynaBufMoveAbs(&mut m, b, 2).unwrap();
        dynaBufAddDynaBuf(&mut m, b, src, 1).unwrap();
        assert_eq!(contents(&mut m, b), b"12ab34");
        dynaBufMoveAbs(&mut m, b, 5).unwrap();
        dynaBufAddDynaBuf(&mut m, b, src, 0).unwrap();
        assert_eq!(contents(&mut m, b), b"12ab3ab");
    }
}
