//! Translated from `src/eci/queue/eci_tvqueue.c`.

use crate::bridge::layout::{time_value_pair, time_value_queue as tvq};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `sizeof(TimeValuePair)`
const PAIR: i32 = time_value_pair::SIZE;

fn buf(m: &Machine, q: Ref) -> Ref {
    m.mem.i32(q + tvq::BUF)
}
fn room(m: &Machine, q: Ref) -> u16 {
    m.mem.u16(q + tvq::ROOM)
}
fn head(m: &Machine, q: Ref) -> u16 {
    m.mem.u16(q + tvq::HEAD)
}
fn tail(m: &Machine, q: Ref) -> u16 {
    m.mem.u16(q + tvq::TAIL)
}
fn want(m: &Machine, q: Ref) -> u16 {
    m.mem.u16(q + tvq::WANT)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_size`.
pub fn tvq_size(m: &mut Machine, q: Ref) -> R<u16> {
    if head(m, q) > tail(m, q) {
        let n = (room(m, q) as i32) - (head(m, q) as i32) + (tail(m, q) as i32);
        return Ok(n as u16);
    }
    Ok(((tail(m, q) as i32) - (head(m, q) as i32)) as u16)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_totalSize`.
pub fn tvq_totalSize(m: &mut Machine, q: Ref) -> R<u16> {
    Ok(room(m, q))
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_isEmpty`.
pub fn tvq_isEmpty(m: &mut Machine, q: Ref) -> R<i32> {
    Ok(if buf(m, q) == 0 || head(m, q) == tail(m, q) { 1 } else { 0 })
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_ctor`.
pub fn tvq_ctor(m: &mut Machine, q: Ref, n: u16) -> R<Ref> {
    m.mem.set_i32(q + tvq::BUF, 0);
    m.mem.set_u16(q + tvq::ROOM, n);
    m.mem.set_u16(q + tvq::HEAD, 0);
    m.mem.set_u16(q + tvq::TAIL, 0);
    m.mem.set_u16(q + tvq::WANT, n);
    let p = m.mem.alloc(n as usize * PAIR as usize);
    m.mem.set_i32(q + tvq::BUF, p);
    if buf(m, q) == 0 {
        m.mem.set_u16(q + tvq::ROOM, 0);
    }
    Ok(q)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_dtor`.
pub fn tvq_dtor(m: &mut Machine, q: Ref) -> R<()> {
    if buf(m, q) == 0 {
        return Ok(());
    }
    let b = buf(m, q);
    m.mem.free(b);
    m.mem.set_i32(q + tvq::BUF, 0);
    m.mem.set_u16(q + tvq::ROOM, 0);
    m.mem.set_u16(q + tvq::TAIL, 0);
    m.mem.set_u16(q + tvq::HEAD, 0);
    Ok(())
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_reset`.
pub fn tvq_reset(m: &mut Machine, q: Ref) -> R<i32> {
    if buf(m, q) != 0 {
        let b = buf(m, q);
        m.mem.free(b);
    }
    let p = m.mem.alloc(want(m, q) as usize * PAIR as usize);
    m.mem.set_i32(q + tvq::BUF, p);
    if buf(m, q) == 0 {
        return Ok(0);
    }
    let w = want(m, q);
    m.mem.set_u16(q + tvq::ROOM, w);
    m.mem.set_u16(q + tvq::TAIL, 0);
    m.mem.set_u16(q + tvq::HEAD, 0);
    Ok(1)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_expand` (static).
fn tvq_expand(m: &mut Machine, q: Ref) -> R<i32> {
    if buf(m, q) == 0 {
        return Ok(0);
    }
    let bigger = room(m, q).wrapping_mul(2);
    let old = buf(m, q);
    let p = m.mem.realloc(old, bigger as usize * PAIR as usize);
    if p == 0 {
        return Ok(0);
    }
    let r = room(m, q) as i32;
    m.mem.copy(p + PAIR * r, p, tail(m, q) as usize * PAIR as usize);
    m.mem.copy(p, p + PAIR * head(m, q) as i32, room(m, q) as usize * PAIR as usize);
    m.mem.set_i32(q + tvq::BUF, p);
    m.mem.set_u16(q + tvq::HEAD, 0);
    let r = room(m, q);
    m.mem.set_u16(q + tvq::TAIL, r);
    m.mem.set_u16(q + tvq::ROOM, bigger);
    Ok(1)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_shrinkIfNeeded` (static).
fn tvq_shrinkIfNeeded(m: &mut Machine, q: Ref) -> R<i32> {
    let used: i32;
    let mut moved = false;

    if tail(m, q) > head(m, q) {
        used = tail(m, q) as i32 - head(m, q) as i32;
        if room(m, q) > want(m, q) && used < room(m, q) as i32 / 2 {
            let b = buf(m, q);
            m.mem.copy(b, b + PAIR * head(m, q) as i32, used as usize * PAIR as usize);
            moved = true;
        }
    } else {
        used = room(m, q) as i32 - head(m, q) as i32 + tail(m, q) as i32;
        if room(m, q) > want(m, q) && used < room(m, q) as i32 / 2 {
            let b = buf(m, q);
            let rh = room(m, q) as i32 - head(m, q) as i32;
            m.mem.copy(b + PAIR * rh, b, tail(m, q) as usize * PAIR as usize);
            m.mem.copy(b, b + PAIR * head(m, q) as i32, (rh as u32 as usize) * PAIR as usize);
            moved = true;
        }
    }

    if moved {
        let smaller = room(m, q) / 2;
        let old = buf(m, q);
        let p = m.mem.realloc(old, smaller as usize * PAIR as usize);

        if p == 0 {
            return Ok(0);
        }
        m.mem.set_i32(q + tvq::BUF, p);
        m.mem.set_u16(q + tvq::HEAD, 0);
        m.mem.set_u16(q + tvq::TAIL, used as u16);
        m.mem.set_u16(q + tvq::ROOM, smaller);
    }
    Ok(1)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_push`.
pub fn tvq_push(m: &mut Machine, q: Ref, p: u32) -> R<i32> {
    if buf(m, q) == 0 {
        return Ok(0);
    }

    let at = buf(m, q) + PAIR * tail(m, q) as i32;
    m.mem.set_u32(at, p);
    let t = tail(m, q).wrapping_add(1);
    m.mem.set_u16(q + tvq::TAIL, t);
    if tail(m, q) == room(m, q) {
        m.mem.set_u16(q + tvq::TAIL, 0);
    }

    if tail(m, q) == head(m, q) && tvq_expand(m, q)? == 0 {
        if tail(m, q) == 0 {
            let r = room(m, q).wrapping_sub(1);
            m.mem.set_u16(q + tvq::TAIL, r);
        } else {
            let t = tail(m, q) - 1;
            m.mem.set_u16(q + tvq::TAIL, t);
        }
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_peekHead`.
pub fn tvq_peekHead(m: &mut Machine, q: Ref, out: Ref) -> R<i32> {
    let ok = if buf(m, q) != 0 && tvq_isEmpty(m, q)? == 0 { 1 } else { 0 };

    if ok != 0 {
        let v = m.mem.u32(buf(m, q) + PAIR * head(m, q) as i32);
        m.mem.set_u32(out, v);
    }
    Ok(ok)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_pop`.
pub fn tvq_pop(m: &mut Machine, q: Ref, out: Ref) -> R<i32> {
    let ok = tvq_peekHead(m, q, out)?;

    if ok == 0 {
        return Ok(ok);
    }
    let h = head(m, q).wrapping_add(1);
    m.mem.set_u16(q + tvq::HEAD, h);
    if head(m, q) == room(m, q) {
        m.mem.set_u16(q + tvq::HEAD, 0);
    }
    tvq_shrinkIfNeeded(m, q)
}

/// C: `src/eci/queue/eci_tvqueue.c`, `tvq_getElements`.
pub fn tvq_getElements(m: &mut Machine, q: Ref, n: Ref) -> R<Ref> {
    let have = tvq_size(m, q)? as i32;
    let out = m.mem.alloc(have as usize * PAIR as usize);

    if out == 0 {
        return Ok(0);
    }
    for i in 0..have {
        let Some(slot) = (head(m, q) as i32 + i).checked_rem(room(m, q) as i32) else {
            return Err(m.fault("tvq_getElements: no room"));
        };
        let v = m.mem.u32(buf(m, q) + PAIR * slot);
        m.mem.set_u32(out + PAIR * i, v);
    }
    m.mem.set_i32(n, have);
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(time: i16, value: i16) -> u32 {
        (time as u16 as u32) | ((value as u16 as u32) << 16)
    }

    #[test]
    fn push_pop_grow_and_shrink() {
        let mut m = Machine::new();
        let q = m.mem.alloc(tvq::SIZE as usize);
        tvq_ctor(&mut m, q, 4).unwrap();
        assert_eq!(tvq_isEmpty(&mut m, q).unwrap(), 1);
        assert_eq!(tvq_totalSize(&mut m, q).unwrap(), 4);

        for i in 0..4 {
            assert_eq!(tvq_push(&mut m, q, pair(i, -i)).unwrap(), 1);
        }
        assert_eq!(tvq_totalSize(&mut m, q).unwrap(), 8);
        assert_eq!(tvq_size(&mut m, q).unwrap(), 4);
        for i in 4..7 {
            tvq_push(&mut m, q, pair(i, -i)).unwrap();
        }
        assert_eq!(tvq_size(&mut m, q).unwrap(), 7);

        let out = m.mem.alloc(4);
        assert_eq!(tvq_peekHead(&mut m, q, out).unwrap(), 1);
        assert_eq!(m.mem.u32(out), pair(0, 0));
        for i in 0..5 {
            assert_eq!(tvq_pop(&mut m, q, out).unwrap(), 1);
            assert_eq!(m.mem.i16(out + time_value_pair::TIME), i);
            assert_eq!(m.mem.i16(out + time_value_pair::VALUE), -i);
        }
        assert_eq!(tvq_totalSize(&mut m, q).unwrap(), 4);
        assert_eq!(tvq_size(&mut m, q).unwrap(), 2);

        let n = m.mem.alloc(4);
        let all = tvq_getElements(&mut m, q, n).unwrap();
        assert_eq!(m.mem.i32(n), 2);
        assert_eq!(m.mem.u32(all), pair(5, -5));
        assert_eq!(m.mem.u32(all + 4), pair(6, -6));

        tvq_pop(&mut m, q, out).unwrap();
        tvq_pop(&mut m, q, out).unwrap();
        assert_eq!(tvq_pop(&mut m, q, out).unwrap(), 0);
        assert_eq!(tvq_isEmpty(&mut m, q).unwrap(), 1);

        assert_eq!(tvq_reset(&mut m, q).unwrap(), 1);
        tvq_dtor(&mut m, q).unwrap();
        assert_eq!(buf(&m, q), 0);
        assert_eq!(tvq_push(&mut m, q, pair(1, 1)).unwrap(), 0);
    }

    #[test]
    fn wrapped_contents_survive_growth() {
        let mut m = Machine::new();
        let q = m.mem.alloc(tvq::SIZE as usize);
        tvq_ctor(&mut m, q, 4).unwrap();
        let out = m.mem.alloc(4);
        tvq_push(&mut m, q, pair(1, 0)).unwrap();
        tvq_push(&mut m, q, pair(2, 0)).unwrap();
        tvq_pop(&mut m, q, out).unwrap();
        tvq_pop(&mut m, q, out).unwrap();
        for i in 10..14 {
            tvq_push(&mut m, q, pair(i, 0)).unwrap();
        }
        assert_eq!(tvq_totalSize(&mut m, q).unwrap(), 8);
        for i in 10..14 {
            tvq_pop(&mut m, q, out).unwrap();
            assert_eq!(m.mem.i16(out), i);
        }
    }
}
