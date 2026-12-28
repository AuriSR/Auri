//! Translated from `src/delta/delta_heap.c`.

use crate::delta::layout::{mark, node, seg, stack, state, stmt, vars, DELTA_MARKS};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

const SEG_HEADER: i32 = 0x18;

/// `d->stack`
fn stk(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::STACK)
}

/// `&s->marks[i]`
fn mk(s: Ref, i: i32) -> Ref {
    s + stack::MARKS + mark::SIZE * i
}

/// C: `src/delta/delta_heap.c`, `allocDynaSegment` (static).
fn allocDynaSegment(m: &mut Machine, d: Ref, size: i32) -> R<Ref> {
    let s = stk(m, d);

    if m.mem.i32(s + stack::FREE_SEGS) != 0 {
        let r = m.mem.i32(s + stack::FREE_SEGS);
        let sg = r;
        m.mem.set_i32(sg + seg::LIVE, 0);
        m.mem.set_i32(s + stack::FREE_SEGS, m.mem.i32(sg + seg::NEXT));
        let fc = m.mem.i32(s + stack::FREE_COUNT);
        m.mem.set_i32(s + stack::FREE_COUNT, fc.wrapping_sub(1));

        m.mem.set_i32(sg + seg::USED, m.mem.i32(sg + seg::END) & 3);
        if (m.mem.i32(sg + seg::END) & 7) == 0 {
            let u = m.mem.i32(sg + seg::USED);
            m.mem.set_i32(sg + seg::USED, u.wrapping_add(4));
        }

        m.mem.set_i32(sg + seg::NEXT, 0);
        m.mem.set_i32(sg + seg::PREV, 0);
        return Ok(r);
    }

    let sg = delta_sys_alloc(m, SEG_HEADER as u32)?;
    if sg == 0 {
        return Ok(0);
    }

    m.mem.set_i32(sg + seg::NEXT, 0);
    m.mem.set_i32(sg + seg::PREV, 0);
    m.mem.set_i32(sg + seg::LIVE, 0);

    let block = delta_sys_alloc(m, size as u32)?;
    m.mem.set_i32(sg + seg::BLOCK, block);
    if m.mem.i32(sg + seg::BLOCK) == 0 {
        delta_sys_free(m, sg)?;
        return Ok(0);
    }

    let end = m.mem.i32(sg + seg::BLOCK).wrapping_add(size).wrapping_sub(1);
    m.mem.set_i32(sg + seg::END, end);
    m.mem.set_i32(sg + seg::USED, end & 3);
    if (end & 7) == 0 {
        let u = m.mem.i32(sg + seg::USED);
        m.mem.set_i32(sg + seg::USED, u.wrapping_add(4));
    }

    Ok(sg)
}

/// C: `src/delta/delta_heap.c`, `freeDynaMem` (static).
fn freeDynaMem(m: &mut Machine, mut r: Ref) -> R<()> {
    while r != 0 {
        let next = m.mem.i32(r + seg::NEXT);

        let block = m.mem.i32(r + seg::BLOCK);
        delta_sys_free(m, block)?;
        delta_sys_free(m, r)?;
        r = next;
    }
    Ok(())
}

/// C: `src/delta/delta_heap.c`, `allocDynaMem` (static).
fn allocDynaMem(m: &mut Machine, d: Ref, r: Ref, mut size: i32) -> R<Ref> {
    let sg = r;
    let slack = size & 7;

    if size <= 0 {
        return Ok(m.mem.i32(sg + seg::END).wrapping_sub(m.mem.i32(sg + seg::USED)));
    }

    if slack != 0 {
        size = size.wrapping_add(8 - slack);
    }

    let u = m.mem.i32(sg + seg::USED);
    m.mem.set_i32(sg + seg::USED, u.wrapping_add(size));

    if m.mem.i32(sg + seg::USED) < m.mem.i32(stk(m, d) + stack::SEG_SIZE) {
        return Ok(m.mem.i32(sg + seg::END).wrapping_sub(m.mem.i32(sg + seg::USED)));
    }

    let u = m.mem.i32(sg + seg::USED);
    m.mem.set_i32(sg + seg::USED, u.wrapping_sub(size));
    let seg_size = m.mem.i32(stk(m, d) + stack::SEG_SIZE);
    let next = allocDynaSegment(m, d, seg_size)?;
    m.mem.set_i32(sg + seg::NEXT, next);
    if m.mem.i32(sg + seg::NEXT) == 0 {
        return Ok(0);
    }

    let next = m.mem.i32(sg + seg::NEXT);
    m.mem.set_i32(next + seg::PREV, r);
    let u = m.mem.i32(next + seg::USED);
    m.mem.set_i32(next + seg::USED, u.wrapping_add(size));

    if m.mem.i32(next + seg::USED) > m.mem.i32(stk(m, d) + stack::SEG_SIZE) {
        return Ok(0);
    }

    Ok(m.mem.i32(next + seg::END).wrapping_sub(m.mem.i32(next + seg::USED)))
}

/// C: `src/delta/delta_heap.c`, `initializeDeltaHeap`.
pub fn initializeDeltaHeap(m: &mut Machine, d: Ref, size: i32) -> R<i32> {
    let s = stk(m, d);

    let first = allocDynaSegment(m, d, size)?;
    m.mem.set_i32(s + stack::HEAP_FIRST, first);
    m.mem.set_i32(s + stack::HEAP_CUR, first);
    m.mem.set_i32(s + stack::SEG_SIZE, size);

    for i in 0..DELTA_MARKS {
        m.mem.set_i32(mk(s, i) + mark::UNUSED, 1);
    }

    Ok(i32::from(m.mem.i32(s + stack::HEAP_FIRST) != 0))
}

/// C: `src/delta/delta_heap.c`, `resetDeltaHeap`.
pub fn resetDeltaHeap(m: &mut Machine, d: Ref) -> R<()> {
    let first = m.mem.i32(stk(m, d) + stack::HEAP_FIRST);
    freeDynaMem(m, first)?;
    let seg_size = m.mem.i32(stk(m, d) + stack::SEG_SIZE);
    initializeDeltaHeap(m, d, seg_size)?;
    Ok(())
}

/// C: `src/delta/delta_heap.c`, `allocDeltaHeapObject`.
pub fn allocDeltaHeapObject(m: &mut Machine, d: Ref, size: i32) -> R<Ref> {
    let s = stk(m, d);
    let cur = m.mem.i32(s + stack::HEAP_CUR);
    let p = allocDynaMem(m, d, cur, size.wrapping_add(4))?;

    if p == 0 {
        return Ok(0);
    }

    let cur = m.mem.i32(s + stack::HEAP_CUR);
    if m.mem.i32(cur + seg::NEXT) != 0 {
        m.mem.set_i32(s + stack::HEAP_CUR, m.mem.i32(cur + seg::NEXT));
    }

    let cur = m.mem.i32(s + stack::HEAP_CUR);
    m.mem.set_i32(p, cur);
    let live = m.mem.i32(cur + seg::LIVE);
    m.mem.set_i32(cur + seg::LIVE, live.wrapping_add(1));
    Ok(p + 4)
}

/// C: `src/delta/delta_heap.c`, `freeDeltaHeapObject`.
pub fn freeDeltaHeapObject(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    let s = stk(m, d);
    let head = p - 4;
    let r = m.mem.i32(head);
    let sg = r;

    let live = m.mem.i32(sg + seg::LIVE);
    m.mem.set_i32(sg + seg::LIVE, live.wrapping_sub(1));
    if m.mem.i32(sg + seg::LIVE) != 0 {
        return Ok(());
    }

    if r == m.mem.i32(s + stack::HEAP_CUR) {
        m.mem.set_i32(sg + seg::USED, m.mem.i32(sg + seg::END) & 3);
        return Ok(());
    }

    if m.mem.i32(s + stack::FREE_COUNT) < DELTA_MARKS {
        let prev = m.mem.i32(sg + seg::PREV);
        m.mem.set_i32(prev + seg::NEXT, m.mem.i32(sg + seg::NEXT));
        let next = m.mem.i32(sg + seg::NEXT);
        if next != 0 {
            m.mem.set_i32(next + seg::PREV, m.mem.i32(sg + seg::PREV));
        }

        m.mem.set_i32(sg + seg::NEXT, m.mem.i32(s + stack::FREE_SEGS));
        m.mem.set_i32(s + stack::FREE_SEGS, r);
        let fc = m.mem.i32(s + stack::FREE_COUNT);
        m.mem.set_i32(s + stack::FREE_COUNT, fc.wrapping_add(1));
        return Ok(());
    }

    let prev = m.mem.i32(sg + seg::PREV);
    m.mem.set_i32(prev + seg::NEXT, m.mem.i32(sg + seg::NEXT));
    let next = m.mem.i32(sg + seg::NEXT);
    if next != 0 {
        m.mem.set_i32(next + seg::PREV, m.mem.i32(sg + seg::PREV));
    }

    let block = m.mem.i32(sg + seg::BLOCK);
    delta_sys_free(m, block)?;
    delta_sys_free(m, sg)?;
    Ok(())
}

/// C: `src/delta/delta_heap.c`, `deltaHeapCleanup`.
pub fn deltaHeapCleanup(m: &mut Machine, d: Ref) -> R<()> {
    let s = stk(m, d);

    if m.mem.i32(s + stack::FREE_SEGS) != 0 {
        let r = m.mem.i32(s + stack::FREE_SEGS);
        freeDynaMem(m, r)?;
    }
    if m.mem.i32(s + stack::HEAP_FIRST) != 0 {
        let r = m.mem.i32(s + stack::HEAP_FIRST);
        freeDynaMem(m, r)?;
    }
    if m.mem.i32(s + stack::SEG) != 0 {
        let r = m.mem.i32(s + stack::SEG);
        freeDynaMem(m, r)?;
    }

    m.mem.set_i32(s + stack::SEG, 0);
    m.mem.set_i32(s + stack::HEAP_CUR, 0);
    m.mem.set_i32(s + stack::HEAP_FIRST, 0);
    m.mem.set_i32(s + stack::FREE_SEGS, 0);
    Ok(())
}

/// C: `src/delta/delta_heap.c`, `initializeDeltaStack`.
pub fn initializeDeltaStack(m: &mut Machine, d: Ref, size: i32) -> R<i32> {
    let s = stk(m, d);

    let sg = allocDynaSegment(m, d, size)?;
    m.mem.set_i32(s + stack::SEG, sg);

    let sg = m.mem.i32(s + stack::SEG);
    let top = m.mem.i32(sg + seg::END).wrapping_sub(m.mem.i32(sg + seg::USED));
    m.mem.set_i32(s + stack::TOP, top);
    m.mem.set_i32(s + stack::BASE, size);
    m.mem.set_i32(s + stack::LIMIT, size.wrapping_sub(m.mem.i32(sg + seg::USED)));

    let boa = m.mem.i32(s + stack::BOA_SIZE);
    let top = m.mem.i32(s + stack::TOP);
    m.mem.set_i32(s + stack::TOP, top.wrapping_sub(boa));
    let limit = m.mem.i32(s + stack::LIMIT);
    m.mem.set_i32(s + stack::LIMIT, limit.wrapping_sub(boa));

    let top = m.mem.i32(s + stack::TOP);
    m.mem.set_u8(top, 8);
    setDeltaStackVBot(m, d, top)?;

    Ok(i32::from(m.mem.i32(s + stack::SEG) != 0))
}

/// C: `src/delta/delta_heap.c`, `peekDeltaStackNext`.
pub fn peekDeltaStackNext(m: &mut Machine, d: Ref) -> R<i32> {
    let s = stk(m, d);
    let at = m.mem.i32(s + stack::WALK);

    let size = match m.mem.i8(at) {
        0 => m.mem.i32(s + stack::CA_SIZE),
        1 => m.mem.i32(s + stack::SIZE_B0),
        2 => ((m.mem.i32(at + 8).wrapping_sub(1) & !1) | 1).wrapping_add(m.mem.i32(s + stack::SIZE_AC)).wrapping_add(1),
        3 => m.mem.i32(s + stack::CA_SIZE),
        4 => m.mem.i32(s + stack::BOA_SIZE),
        5 => m.mem.i32(s + stack::SIZE_B8),
        6 => m.mem.i32(s + stack::BOA_SIZE),
        7 => m.mem.i32(s + stack::SIZE_A8),
        _ => 2,
    };

    m.mem.set_i32(s + stack::WALK, at.wrapping_add(size));
    Ok(at)
}

/// C: `src/delta/delta_heap.c`, `peekDeltaStackStart`.
pub fn peekDeltaStackStart(m: &mut Machine, d: Ref) -> R<i32> {
    let s = stk(m, d);

    m.mem.set_i32(s + stack::WALK, m.mem.i32(s + stack::TOP));
    peekDeltaStackNext(m, d)?;
    Ok(m.mem.i32(s + stack::WALK))
}

/// C: `src/delta/delta_heap.c`, `resetDeltaStack`.
pub fn resetDeltaStack(m: &mut Machine, d: Ref) -> R<()> {
    let s = stk(m, d);

    let sg = m.mem.i32(s + stack::SEG);
    let top = m.mem.i32(sg + seg::END).wrapping_sub(m.mem.i32(sg + seg::USED));
    m.mem.set_i32(s + stack::TOP, top);
    let limit = m.mem.i32(s + stack::BASE).wrapping_sub(m.mem.i32(sg + seg::USED));
    m.mem.set_i32(s + stack::LIMIT, limit);

    let boa = m.mem.i32(s + stack::BOA_SIZE);
    let top = m.mem.i32(s + stack::TOP);
    m.mem.set_i32(s + stack::TOP, top.wrapping_sub(boa));
    let limit = m.mem.i32(s + stack::LIMIT);
    m.mem.set_i32(s + stack::LIMIT, limit.wrapping_sub(boa));

    let top = m.mem.i32(s + stack::TOP);
    m.mem.set_u8(top, 8);
    setDeltaStackVBot(m, d, top)?;
    let v = m.mem.i32(d + state::VARS);
    let top = m.mem.i32(s + stack::TOP);
    m.mem.set_i32(v + vars::BACK, top);
    Ok(())
}

/// C: `src/delta/delta_heap.c`, `getDeltaHeapSegNumber`.
pub fn getDeltaHeapSegNumber(m: &mut Machine, d: Ref, p: Ref, unit: i32) -> R<i32> {
    let owner = m.mem.i32(p - 4);
    let mut sg = m.mem.i32(stk(m, d) + stack::HEAP_FIRST);
    let mut n: i32 = 0;

    while sg != 0 && sg != owner {
        n = n.wrapping_add(1);
        sg = m.mem.i32(sg + seg::NEXT);
    }

    if sg == 0 {
        sg = m.mem.i32(stk(m, d) + stack::FREE_SEGS);
        while sg != 0 && sg != owner {
            sg = m.mem.i32(sg + seg::NEXT);
        }

        return Ok(if sg == 0 { -1 } else { -2 });
    }

    let seg_size = m.mem.i32(stk(m, d) + stack::SEG_SIZE) as u32;
    let Some(per) = seg_size.checked_div(unit as u32) else {
        return Err(m.fault("getDeltaHeapSegNumber: a unit of nought"));
    };
    let into = m.mem.i32(owner + seg::END).wrapping_sub(p);
    let Some(within) = into.checked_div(unit) else {
        return Err(m.fault("getDeltaHeapSegNumber: the division overflowed"));
    };
    Ok((per as i32).wrapping_mul(n).wrapping_add(within))
}

/// C: `src/delta/delta_heap.c`, `recordDeltaHeapPos`.
pub fn recordDeltaHeapPos(m: &mut Machine, d: Ref) -> R<i32> {
    let s = stk(m, d);

    for i in 0..DELTA_MARKS {
        let k = mk(s, i);
        if m.mem.i32(k + mark::UNUSED) == 0 {
            continue;
        }

        let cur = m.mem.i32(s + stack::HEAP_CUR);
        m.mem.set_i32(k + mark::UNUSED, 0);
        m.mem.set_i32(k + mark::POS, m.mem.i32(cur + seg::END).wrapping_sub(m.mem.i32(cur + seg::USED)));
        m.mem.set_i32(k + mark::USED, m.mem.i32(cur + seg::USED));
        m.mem.set_i32(k + mark::LIVE, m.mem.i32(cur + seg::LIVE));
        m.mem.set_i32(k + mark::SEG, cur);
        return Ok(1);
    }

    Ok(0)
}

/// C: `src/delta/delta_heap.c`, `freeDeltaHeapTo`.
pub fn freeDeltaHeapTo(m: &mut Machine, d: Ref, pos: Ref, release: i32) -> R<()> {
    let s = stk(m, d);

    for i in 0..DELTA_MARKS {
        let k = mk(s, i);
        if m.mem.i32(k + mark::UNUSED) != 0 {
            continue;
        }
        if pos != m.mem.i32(k + mark::POS) {
            continue;
        }

        while m.mem.i32(s + stack::HEAP_CUR) != m.mem.i32(k + mark::SEG) && m.mem.i32(s + stack::HEAP_CUR) != 0 {
            let gone = m.mem.i32(s + stack::HEAP_CUR);

            let block = m.mem.i32(gone + seg::BLOCK);
            delta_sys_free(m, block)?;
            m.mem.set_i32(s + stack::HEAP_CUR, m.mem.i32(gone + seg::PREV));
            delta_sys_free(m, gone)?;
        }

        if m.mem.i32(s + stack::HEAP_CUR) == 0 {
            continue;
        }

        let cur = m.mem.i32(s + stack::HEAP_CUR);
        m.mem.set_i32(cur + seg::USED, m.mem.i32(k + mark::USED));
        m.mem.set_i32(cur + seg::LIVE, m.mem.i32(k + mark::LIVE));

        if release != 0 {
            m.mem.set_i32(k + mark::UNUSED, 1);
        }

        return Ok(());
    }
    Ok(())
}

/// C: `src/delta/delta_heap.c`, `free_heap`.
pub fn free_heap(m: &mut Machine, d: Ref, p: Ref) -> R<()> {
    freeDeltaHeapObject(m, d, p)
}

/// C: `src/delta/delta_heap.c`, `alloc_tok`.
pub fn alloc_tok(m: &mut Machine, d: Ref, e: Ref) -> R<Ref> {
    let length = m.mem.i32(e + stmt::LENGTH);
    allocDeltaHeapObject(m, d, length.wrapping_add(8))
}

/// C: `src/delta/delta_heap.c`, `alloc_sync`.
pub fn alloc_sync(m: &mut Machine, d: Ref) -> R<Ref> {
    let s = stk(m, d);
    let size = m.mem.i32(s + stack::SYNC_SIZE);
    let t = allocDeltaHeapObject(m, d, size)?;

    if t == 0 {
        return Ok(0);
    }

    let size = m.mem.i32(s + stack::SYNC_SIZE);
    m.mem.fill(t, 0, size as u32 as usize);
    let f = m.mem.i32(t + node::FLAGS0);
    m.mem.set_i32(t + node::FLAGS0, f | 2);
    SETONESTM(m, t)?;
    CLRALLNSQ(m, t)?;
    Ok(t)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn machine() -> (Machine, Ref, Ref) {
        let mut m = Machine::new();
        let d = m.mem.alloc(state::SIZE as usize);
        let s = m.mem.alloc(stack::SIZE as usize);
        m.mem.set_i32(d + state::STACK, s);
        let v = m.mem.alloc(vars::SIZE as usize);
        m.mem.set_i32(d + state::VARS, v);
        (m, d, s)
    }

    #[test]
    fn objects_are_carved_from_the_top_and_stamped_with_their_segment() {
        let (mut m, d, s) = machine();
        assert_eq!(initializeDeltaHeap(&mut m, d, 0x100).unwrap(), 1);
        let first = m.mem.i32(s + stack::HEAP_FIRST);
        assert_eq!(m.mem.i32(s + stack::HEAP_CUR), first);
        assert_eq!(m.mem.i32(s + stack::SEG_SIZE), 0x100);
        for i in 0..DELTA_MARKS {
            assert_eq!(m.mem.i32(mk(s, i) + mark::UNUSED), 1);
        }
        let block = m.mem.i32(first + seg::BLOCK);
        let end = m.mem.i32(first + seg::END);
        assert_eq!(end, block + 0xff);
        let used0 = m.mem.i32(first + seg::USED);
        assert_eq!(used0, end & 3);

        let p = allocDeltaHeapObject(&mut m, d, 10).unwrap();
        assert_eq!(p, end - (used0 + 16) + 4);
        assert_eq!(m.mem.i32(p - 4), first);
        assert_eq!(m.mem.i32(first + seg::LIVE), 1);
        assert_eq!(getDeltaHeapSegNumber(&mut m, d, p, 1).unwrap(), end - p);

        for _ in 1..15 {
            allocDeltaHeapObject(&mut m, d, 12).unwrap();
        }
        assert_eq!(m.mem.i32(s + stack::HEAP_CUR), first);
        let q = allocDeltaHeapObject(&mut m, d, 12).unwrap();
        let second = m.mem.i32(s + stack::HEAP_CUR);
        assert_ne!(second, first);
        assert_eq!(m.mem.i32(first + seg::NEXT), second);
        assert_eq!(m.mem.i32(second + seg::PREV), first);
        assert_eq!(m.mem.i32(q - 4), second);
        assert_eq!(m.mem.i32(first + seg::LIVE), 15);
        assert_eq!(m.mem.i32(second + seg::LIVE), 1);
        let send = m.mem.i32(second + seg::END);
        assert_eq!(getDeltaHeapSegNumber(&mut m, d, q, 4).unwrap(), 0x100 / 4 + (send - q) / 4);

        freeDeltaHeapObject(&mut m, d, q).unwrap();
        assert_eq!(m.mem.i32(second + seg::LIVE), 0);
        assert_eq!(m.mem.i32(second + seg::USED), send & 3);
    }

    #[test]
    fn an_emptied_segment_goes_to_the_free_list_and_comes_back() {
        let (mut m, d, s) = machine();
        initializeDeltaHeap(&mut m, d, 0x40).unwrap();
        let a = m.mem.i32(s + stack::HEAP_FIRST);
        let mut objs = Vec::new();
        for _ in 0..7 {
            objs.push(allocDeltaHeapObject(&mut m, d, 8).unwrap());
        }
        let b = m.mem.i32(a + seg::NEXT);
        let c = m.mem.i32(b + seg::NEXT);
        assert_eq!(m.mem.i32(s + stack::HEAP_CUR), c);
        assert_eq!(m.mem.i32(objs[3] - 4), b);
        assert_eq!(m.mem.i32(objs[6] - 4), c);

        for &p in &objs[3..6] {
            free_heap(&mut m, d, p).unwrap();
        }
        assert_eq!(m.mem.i32(s + stack::FREE_COUNT), 1);
        assert_eq!(m.mem.i32(s + stack::FREE_SEGS), b);
        assert_eq!(m.mem.i32(a + seg::NEXT), c);
        assert_eq!(m.mem.i32(c + seg::PREV), a);
        assert_eq!(getDeltaHeapSegNumber(&mut m, d, objs[4], 1).unwrap(), -2);

        allocDeltaHeapObject(&mut m, d, 8).unwrap();
        allocDeltaHeapObject(&mut m, d, 8).unwrap();
        allocDeltaHeapObject(&mut m, d, 8).unwrap();
        assert_eq!(m.mem.i32(s + stack::HEAP_CUR), b);
        assert_eq!(m.mem.i32(s + stack::FREE_COUNT), 0);
        assert_eq!(m.mem.i32(s + stack::FREE_SEGS), 0);
        assert_eq!(m.mem.i32(b + seg::PREV), c);
        assert_eq!(m.mem.i32(b + seg::LIVE), 1);

        deltaHeapCleanup(&mut m, d).unwrap();
        assert_eq!(m.mem.i32(s + stack::HEAP_FIRST), 0);
        assert_eq!(m.mem.i32(s + stack::HEAP_CUR), 0);
    }

    #[test]
    fn the_heap_rewinds_to_a_mark() {
        let (mut m, d, s) = machine();
        initializeDeltaHeap(&mut m, d, 0x40).unwrap();
        let a = m.mem.i32(s + stack::HEAP_FIRST);
        allocDeltaHeapObject(&mut m, d, 8).unwrap();
        let used = m.mem.i32(a + seg::USED);

        assert_eq!(recordDeltaHeapPos(&mut m, d).unwrap(), 1);
        let k = mk(s, 0);
        assert_eq!(m.mem.i32(k + mark::UNUSED), 0);
        let pos = m.mem.i32(k + mark::POS);
        assert_eq!(pos, m.mem.i32(a + seg::END) - used);
        assert_eq!(m.mem.i32(k + mark::SEG), a);
        assert_eq!(m.mem.i32(k + mark::LIVE), 1);

        for _ in 0..8 {
            allocDeltaHeapObject(&mut m, d, 8).unwrap();
        }
        assert_ne!(m.mem.i32(s + stack::HEAP_CUR), a);

        freeDeltaHeapTo(&mut m, d, pos - 8, 1).unwrap();
        assert_ne!(m.mem.i32(s + stack::HEAP_CUR), a);

        freeDeltaHeapTo(&mut m, d, pos, 1).unwrap();
        assert_eq!(m.mem.i32(s + stack::HEAP_CUR), a);
        assert_eq!(m.mem.i32(a + seg::USED), used);
        assert_eq!(m.mem.i32(a + seg::LIVE), 1);
        assert_eq!(m.mem.i32(k + mark::UNUSED), 1);

        for _ in 0..DELTA_MARKS {
            assert_eq!(recordDeltaHeapPos(&mut m, d).unwrap(), 1);
        }
        assert_eq!(recordDeltaHeapPos(&mut m, d).unwrap(), 0);
    }

    #[test]
    fn a_stack_walk_steps_by_record_kind() {
        let (mut m, d, s) = machine();
        let area = m.mem.alloc(64);
        m.mem.set_i32(s + stack::CA_SIZE, 12);
        m.mem.set_i32(s + stack::SIZE_AC, 12);
        m.mem.set_i32(s + stack::TOP, area);
        m.mem.set_u8(area, 0);
        m.mem.set_u8(area + 12, 2);
        m.mem.set_i32(area + 12 + 8, 4);
        m.mem.set_u8(area + 12 + 18, 9);
        assert_eq!(peekDeltaStackStart(&mut m, d).unwrap(), area + 12);
        assert_eq!(peekDeltaStackNext(&mut m, d).unwrap(), area + 12);
        assert_eq!(m.mem.i32(s + stack::WALK), area + 28);
        m.mem.set_u8(area + 28, 9);
        assert_eq!(peekDeltaStackNext(&mut m, d).unwrap(), area + 28);
        assert_eq!(m.mem.i32(s + stack::WALK), area + 30);
    }
}
