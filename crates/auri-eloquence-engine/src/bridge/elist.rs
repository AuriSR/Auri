//! Translated from `src/eci/queue/eci_elist.c`, `src/eci/queue/eci_ixqueue.c`,
//! `src/eci/synth/eci_synthidx.c`.

use crate::machine::{Machine, R};
use crate::mem::Ref;

const LINK_INDEX: i32 = 0x00;
const LINK_LEAD: i32 = 0x04;
const LINK_NEXT: i32 = 0x08;
const LINK_SIZE: usize = 0x0c;

const LIST_VT: i32 = 0x00;
const LIST_HEAD: i32 = 0x04;
const LIST_TAIL: i32 = 0x08;
/// `IndexQueue.total`
const QUEUE_TOTAL: i32 = 0x0c;

// `ESListIter`
const ITER_VT: i32 = 0x00;
const ITER_LIST: i32 = 0x04;
const ITER_AT: i32 = 0x08;
const ITER_SIZE: usize = 0x0c;

const VS_IS_EMPTY: i32 = 0;
const VS_HEAD: i32 = 3;
const VS_ADD_TAIL: i32 = 6;
const VS_REMOVE_HEAD: i32 = 8;

/// `VT(p)[slot]`
fn vt_slot(m: &Machine, obj: Ref, slot: i32) -> Ref {
    m.mem.i32(m.mem.i32(obj + LIST_VT) + 4 * slot)
}

fn table(m: &mut Machine, entries: &[crate::machine::HandleFn]) -> Ref {
    let at = m.mem.alloc(4 * entries.len());
    for (i, f) in entries.iter().enumerate() {
        let h = m.handle_of(*f);
        m.mem.set_i32(at + 4 * i as i32, h);
    }
    at
}

fn vtbl_eslist(m: &mut Machine) -> Ref {
    if m.g.bridge.vtbl_eslist == 0 {
        m.g.bridge.vtbl_eslist = table(
            m,
            &[
                h_sti_esListIsEmpty,
                h_el_newIter,
                h_el_collectionSize,
                h_sti_esListHead,
                h_sti_esListTail,
                h_el_addToHead,
                h_el_addToTail,
                h_el_addAfter,
                h_el_removeHead,
                h_el_removeAfter,
                h_sti_esListDestroy,
            ],
        );
    }
    m.g.bridge.vtbl_eslist
}

fn vtbl_indexqueue(m: &mut Machine) -> Ref {
    if m.g.bridge.vtbl_indexqueue == 0 {
        m.g.bridge.vtbl_indexqueue = table(
            m,
            &[
                h_sti_indexQueueIsEmpty,
                h_el_newIter,
                h_el_collectionSize,
                h_sti_esListHead,
                h_sti_esListTail,
                h_el_addToHead,
                h_el_addToTail,
                h_el_addAfter,
                h_el_removeHead,
                h_el_removeAfter,
                h_sti_indexQueueDestroy,
            ],
        );
    }
    m.g.bridge.vtbl_indexqueue
}

fn vtbl_elistqueue(m: &mut Machine) -> Ref {
    if m.g.bridge.vtbl_elistqueue == 0 {
        m.g.bridge.vtbl_elistqueue = table(
            m,
            &[
                h_sti_eListQueueIsEmpty,
                h_el_newIter,
                h_el_collectionSize,
                h_sti_esListHead,
                h_sti_esListTail,
                h_el_addToHead,
                h_el_addToTail,
                h_el_addAfter,
                h_el_removeHead,
                h_el_removeAfter,
                h_sti_eListQueueDestroy,
            ],
        );
    }
    m.g.bridge.vtbl_elistqueue
}

fn vtbl_eslistiter(m: &mut Machine) -> Ref {
    if m.g.bridge.vtbl_eslistiter == 0 {
        m.g.bridge.vtbl_eslistiter = table(
            m,
            &[h_el_iterInBounds, h_el_iterAt, h_el_iterAtEnd, h_el_iterNext, h_el_iterPostInc, h_el_iterPreInc, h_el_iterReset, h_el_iterResetToTail],
        );
    }
    m.g.bridge.vtbl_eslistiter
}

/// C: `src/eci/queue/eci_elist.c`, `el_addToHead`.
pub fn el_addToHead(m: &mut Machine, l: Ref, index: i32, lead: u32) -> R<i32> {
    let link = m.mem.alloc(LINK_SIZE);
    if link != 0 {
        let was = m.mem.i32(l + LIST_HEAD);
        m.mem.set_i32(link + LINK_INDEX, index);
        m.mem.set_u32(link + LINK_LEAD, lead);
        m.mem.set_i32(link + LINK_NEXT, was);
    }
    if link == 0 {
        return Ok(0);
    }
    if m.call_handle(vt_slot(m, l, VS_IS_EMPTY), &[l])? != 0 {
        m.mem.set_i32(l + LIST_TAIL, link);
    }
    m.mem.set_i32(l + LIST_HEAD, link);
    Ok(1)
}

/// C: `src/eci/queue/eci_elist.c`, `el_addToTail`.
pub fn el_addToTail(m: &mut Machine, l: Ref, index: i32, lead: u32) -> R<i32> {
    let link = m.mem.alloc(LINK_SIZE);
    if link != 0 {
        m.mem.set_i32(link + LINK_INDEX, index);
        m.mem.set_u32(link + LINK_LEAD, lead);
        m.mem.set_i32(link + LINK_NEXT, 0);
    }
    if link == 0 {
        return Ok(0);
    }
    if m.call_handle(vt_slot(m, l, VS_IS_EMPTY), &[l])? != 0 {
        m.mem.set_i32(l + LIST_HEAD, link);
    } else {
        let tail = m.mem.i32(l + LIST_TAIL);
        m.mem.set_i32(tail + LINK_NEXT, link);
    }
    m.mem.set_i32(l + LIST_TAIL, link);
    Ok(1)
}

/// C: `src/eci/queue/eci_elist.c`, `el_addAfter`.
pub fn el_addAfter(m: &mut Machine, l: Ref, it: Ref, index: i32, lead: u32) -> R<i32> {
    if m.mem.i32(it + ITER_AT) == m.mem.i32(l + LIST_TAIL) {
        return m.call_handle(vt_slot(m, l, VS_ADD_TAIL), &[l, index, lead as i32]);
    }
    let link = m.mem.alloc(LINK_SIZE);
    if link != 0 {
        m.mem.set_i32(link + LINK_INDEX, index);
        m.mem.set_u32(link + LINK_LEAD, lead);
        let at = m.mem.i32(it + ITER_AT);
        let next = m.mem.i32(at + LINK_NEXT);
        m.mem.set_i32(link + LINK_NEXT, next);
    }
    if link == 0 {
        return Ok(0);
    }
    let at = m.mem.i32(it + ITER_AT);
    m.mem.set_i32(at + LINK_NEXT, link);
    Ok(1)
}

/// C: `src/eci/queue/eci_elist.c`, `el_removeHead`.
pub fn el_removeHead(m: &mut Machine, l: Ref) -> R<()> {
    let going = m.mem.i32(l + LIST_HEAD);
    if m.mem.i32(l + LIST_HEAD) == m.mem.i32(l + LIST_TAIL) {
        m.mem.set_i32(l + LIST_TAIL, 0);
        m.mem.set_i32(l + LIST_HEAD, 0);
    } else {
        let head = m.mem.i32(l + LIST_HEAD);
        let next = m.mem.i32(head + LINK_NEXT);
        m.mem.set_i32(l + LIST_HEAD, next);
    }
    m.mem.free(going);
    Ok(())
}

/// C: `src/eci/queue/eci_elist.c`, `el_removeAfter`.
pub fn el_removeAfter(m: &mut Machine, l: Ref, it: Ref) -> R<()> {
    let at = m.mem.i32(it + ITER_AT);
    let going = m.mem.i32(at + LINK_NEXT);
    let after = m.mem.i32(going + LINK_NEXT);
    m.mem.set_i32(at + LINK_NEXT, after);
    if going == m.mem.i32(l + LIST_TAIL) {
        m.mem.set_i32(l + LIST_TAIL, at);
    }
    m.mem.free(going);
    Ok(())
}

/// C: `src/eci/queue/eci_elist.c`, `el_newIter`.
pub fn el_newIter(m: &mut Machine, l: Ref) -> R<Ref> {
    let it = m.mem.alloc(ITER_SIZE);
    if it == 0 {
        return Ok(0);
    }
    let vt = vtbl_eslistiter(m);
    m.mem.set_i32(it + ITER_VT, vt);
    m.mem.set_i32(it + ITER_LIST, l);
    let head = m.mem.i32(l + LIST_HEAD);
    m.mem.set_i32(it + ITER_AT, head);
    Ok(it)
}

/// C: `src/eci/queue/eci_elist.c`, `el_listReset`.
pub fn el_listReset(m: &mut Machine, l: Ref) -> R<()> {
    while m.call_handle(vt_slot(m, l, VS_IS_EMPTY), &[l])? == 0 {
        m.call_handle(vt_slot(m, l, VS_REMOVE_HEAD), &[l])?;
    }
    Ok(())
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterInBounds`.
pub fn el_iterInBounds(m: &mut Machine, it: Ref) -> R<i32> {
    Ok(i32::from(m.mem.i32(it + ITER_AT) != 0))
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterAt`.
pub fn el_iterAt(m: &mut Machine, it: Ref) -> R<Ref> {
    Ok(m.mem.i32(it + ITER_AT))
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterNext`.
pub fn el_iterNext(m: &mut Machine, it: Ref) -> R<Ref> {
    let at = m.mem.i32(it + ITER_AT);
    Ok(m.mem.i32(at + LINK_NEXT))
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterAtEnd`.
pub fn el_iterAtEnd(m: &mut Machine, it: Ref) -> R<i32> {
    let list = m.mem.i32(it + ITER_LIST);
    Ok(i32::from(m.mem.i32(it + ITER_AT) == m.mem.i32(list + LIST_TAIL)))
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterReset`.
pub fn el_iterReset(m: &mut Machine, it: Ref) -> R<()> {
    let list = m.mem.i32(it + ITER_LIST);
    let head = m.mem.i32(list + LIST_HEAD);
    m.mem.set_i32(it + ITER_AT, head);
    Ok(())
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterResetToTail`.
pub fn el_iterResetToTail(m: &mut Machine, it: Ref) -> R<()> {
    let list = m.mem.i32(it + ITER_LIST);
    let tail = m.mem.i32(list + LIST_TAIL);
    m.mem.set_i32(it + ITER_AT, tail);
    Ok(())
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterPreInc`.
pub fn el_iterPreInc(m: &mut Machine, it: Ref) -> R<Ref> {
    let at = m.mem.i32(it + ITER_AT);
    let next = m.mem.i32(at + LINK_NEXT);
    m.mem.set_i32(it + ITER_AT, next);
    Ok(next)
}

/// C: `src/eci/queue/eci_elist.c`, `el_iterPostInc`.
pub fn el_iterPostInc(m: &mut Machine, it: Ref, _unused: i32) -> R<Ref> {
    let was = m.mem.i32(it + ITER_AT);
    let next = m.mem.i32(was + LINK_NEXT);
    m.mem.set_i32(it + ITER_AT, next);
    Ok(was)
}

/// C: `src/eci/queue/eci_elist.c`, `el_collectionSize`.
pub fn el_collectionSize(m: &mut Machine, this: Ref) -> R<i32> {
    let it = el_newIter(m, this)?;
    let inside = el_iterInBounds(m, it)?;
    m.mem.free(it);
    if inside != 0 {
        return Err(m.fault("el_collectionSize: an abstract iterator was called"));
    }
    Ok(0)
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_esListIsEmpty`.
pub fn sti_esListIsEmpty(m: &mut Machine, l: Ref) -> R<i32> {
    Ok(i32::from(m.mem.i32(l + LIST_HEAD) == 0))
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_eListQueueIsEmpty`.
pub fn sti_eListQueueIsEmpty(m: &mut Machine, l: Ref) -> R<i32> {
    Ok(i32::from(m.mem.i32(l + LIST_HEAD) == 0))
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_indexQueueIsEmpty`.
pub fn sti_indexQueueIsEmpty(m: &mut Machine, l: Ref) -> R<i32> {
    Ok(i32::from(m.mem.i32(l + LIST_HEAD) == 0))
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_esListHead`.
pub fn sti_esListHead(m: &mut Machine, l: Ref) -> R<Ref> {
    Ok(m.mem.i32(l + LIST_HEAD))
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_esListTail`.
pub fn sti_esListTail(m: &mut Machine, l: Ref) -> R<Ref> {
    Ok(m.mem.i32(l + LIST_TAIL))
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_indexQueueCtor`.
pub fn sti_indexQueueCtor(m: &mut Machine, l: Ref) -> R<Ref> {
    m.mem.set_i32(l + LIST_HEAD, 0);
    m.mem.set_i32(l + LIST_TAIL, 0);
    let vt = vtbl_indexqueue(m);
    m.mem.set_i32(l + LIST_VT, vt);
    m.mem.set_i32(l + QUEUE_TOTAL, 0);
    Ok(l)
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_indexQueueDestroy`.
pub fn sti_indexQueueDestroy(m: &mut Machine, l: Ref, free_it: i32) -> R<Ref> {
    let vt = vtbl_elistqueue(m);
    m.mem.set_i32(l + LIST_VT, vt);
    el_listReset(m, l)?;
    let vt = vtbl_eslist(m);
    m.mem.set_i32(l + LIST_VT, vt);
    el_listReset(m, l)?;
    if free_it & 1 != 0 {
        m.mem.free(l);
    }
    Ok(l)
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_eListQueueDestroy`.
pub fn sti_eListQueueDestroy(m: &mut Machine, l: Ref, free_it: i32) -> R<Ref> {
    sti_indexQueueDestroy(m, l, free_it)
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_esListDestroy`.
pub fn sti_esListDestroy(m: &mut Machine, l: Ref, free_it: i32) -> R<Ref> {
    let vt = vtbl_eslist(m);
    m.mem.set_i32(l + LIST_VT, vt);
    el_listReset(m, l)?;
    if free_it & 1 != 0 {
        m.mem.free(l);
    }
    Ok(l)
}

/// C: `src/eci/synth/eci_synthidx.c`, `sti_indexDue`.
pub fn sti_indexDue(m: &mut Machine, l: Ref) -> R<i32> {
    if m.call_handle(vt_slot(m, l, VS_IS_EMPTY), &[l])? != 0 {
        return Ok(0);
    }
    let head = m.call_handle(vt_slot(m, l, VS_HEAD), &[l])?;
    Ok(i32::from(m.mem.u32(head + LINK_LEAD) == 0))
}

fn iq_head(m: &mut Machine, q: Ref) -> R<Ref> {
    m.call_handle(vt_slot(m, q, VS_HEAD), &[q])
}

/// C: `src/eci/queue/eci_ixqueue.c`, `iq_addOffsetFromLast`.
pub fn iq_addOffsetFromLast(m: &mut Machine, q: Ref, index: i32, offset: u32) -> R<i32> {
    if m.call_handle(vt_slot(m, q, VS_ADD_TAIL), &[q, index, offset as i32])? == 0 {
        return Ok(0);
    }
    let total = m.mem.u32(q + QUEUE_TOTAL).wrapping_add(offset);
    m.mem.set_u32(q + QUEUE_TOTAL, total);
    Ok(1)
}

/// C: `src/eci/queue/eci_ixqueue.c`, `iq_reduceLeadTime`.
pub fn iq_reduceLeadTime(m: &mut Machine, q: Ref, by: u32) -> R<u32> {
    let mut by = by;
    let head = iq_head(m, q)?;
    if by > m.mem.u32(head + LINK_LEAD) {
        let head = iq_head(m, q)?;
        by = m.mem.u32(head + LINK_LEAD);
    }
    let head = iq_head(m, q)?;
    let lead = m.mem.u32(head + LINK_LEAD).wrapping_sub(by);
    m.mem.set_u32(head + LINK_LEAD, lead);
    let total = m.mem.u32(q + QUEUE_TOTAL).wrapping_sub(by);
    m.mem.set_u32(q + QUEUE_TOTAL, total);
    Ok(by)
}

/// C: `src/eci/queue/eci_ixqueue.c`, `iq_reduceLeadTimeAll`.
pub fn iq_reduceLeadTimeAll(m: &mut Machine, q: Ref) -> R<u32> {
    let head = iq_head(m, q)?;
    let was = m.mem.u32(head + LINK_LEAD);
    let head = iq_head(m, q)?;
    m.mem.set_u32(head + LINK_LEAD, 0);
    let total = m.mem.u32(q + QUEUE_TOTAL).wrapping_sub(was);
    m.mem.set_u32(q + QUEUE_TOTAL, total);
    Ok(was)
}

/// C: `src/eci/queue/eci_ixqueue.c`, `iq_increaseLeadTime`.
pub fn iq_increaseLeadTime(m: &mut Machine, q: Ref, by: u32) -> R<()> {
    if m.call_handle(vt_slot(m, q, VS_IS_EMPTY), &[q])? != 0 {
        return Ok(());
    }
    let total = m.mem.u32(q + QUEUE_TOTAL).wrapping_add(by);
    m.mem.set_u32(q + QUEUE_TOTAL, total);
    let head = iq_head(m, q)?;
    let lead = m.mem.u32(head + LINK_LEAD).wrapping_add(by);
    m.mem.set_u32(head + LINK_LEAD, lead);
    Ok(())
}

/// C: `src/eci/queue/eci_ixqueue.c`, `iq_remove`.
pub fn iq_remove(m: &mut Machine, q: Ref) -> R<i32> {
    let head = iq_head(m, q)?;
    let index = m.mem.i32(head + LINK_INDEX);
    let head = iq_head(m, q)?;
    let total = m.mem.u32(q + QUEUE_TOTAL).wrapping_sub(m.mem.u32(head + LINK_LEAD));
    m.mem.set_u32(q + QUEUE_TOTAL, total);
    el_removeHead(m, q)?;
    Ok(index)
}

fn a(args: &[i32], i: usize) -> i32 {
    args.get(i).copied().unwrap_or(0)
}

fn h_sti_esListIsEmpty(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_esListIsEmpty(m, a(x, 0))
}
fn h_sti_eListQueueIsEmpty(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_eListQueueIsEmpty(m, a(x, 0))
}
fn h_sti_indexQueueIsEmpty(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_indexQueueIsEmpty(m, a(x, 0))
}
fn h_sti_esListHead(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_esListHead(m, a(x, 0))
}
fn h_sti_esListTail(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_esListTail(m, a(x, 0))
}
fn h_sti_esListDestroy(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_esListDestroy(m, a(x, 0), a(x, 1))
}
fn h_sti_indexQueueDestroy(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_indexQueueDestroy(m, a(x, 0), a(x, 1))
}
fn h_sti_eListQueueDestroy(m: &mut Machine, x: &[i32]) -> R<i32> {
    sti_eListQueueDestroy(m, a(x, 0), a(x, 1))
}
fn h_el_newIter(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_newIter(m, a(x, 0))
}
fn h_el_collectionSize(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_collectionSize(m, a(x, 0))
}
fn h_el_addToHead(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_addToHead(m, a(x, 0), a(x, 1), a(x, 2) as u32)
}
fn h_el_addToTail(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_addToTail(m, a(x, 0), a(x, 1), a(x, 2) as u32)
}
fn h_el_addAfter(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_addAfter(m, a(x, 0), a(x, 1), a(x, 2), a(x, 3) as u32)
}
fn h_el_removeHead(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_removeHead(m, a(x, 0))?;
    Ok(0)
}
fn h_el_removeAfter(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_removeAfter(m, a(x, 0), a(x, 1))?;
    Ok(0)
}
fn h_el_iterInBounds(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterInBounds(m, a(x, 0))
}
fn h_el_iterAt(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterAt(m, a(x, 0))
}
fn h_el_iterAtEnd(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterAtEnd(m, a(x, 0))
}
fn h_el_iterNext(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterNext(m, a(x, 0))
}
fn h_el_iterPostInc(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterPostInc(m, a(x, 0), a(x, 1))
}
fn h_el_iterPreInc(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterPreInc(m, a(x, 0))
}
fn h_el_iterReset(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterReset(m, a(x, 0))?;
    Ok(0)
}
fn h_el_iterResetToTail(m: &mut Machine, x: &[i32]) -> R<i32> {
    el_iterResetToTail(m, a(x, 0))?;
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn queue(m: &mut Machine) -> Ref {
        let q = m.mem.alloc(16);
        sti_indexQueueCtor(m, q).unwrap();
        q
    }

    #[test]
    fn marks_come_out_in_order_and_the_total_follows() {
        let mut m = Machine::new();
        let q = queue(&mut m);
        assert_eq!(sti_indexDue(&mut m, q), Ok(0));
        assert_eq!(iq_addOffsetFromLast(&mut m, q, 7, 100), Ok(1));
        assert_eq!(iq_addOffsetFromLast(&mut m, q, 8, 50), Ok(1));
        assert_eq!(m.mem.u32(q + QUEUE_TOTAL), 150);
        assert_eq!(sti_indexDue(&mut m, q), Ok(0));
        assert_eq!(iq_reduceLeadTime(&mut m, q, 60), Ok(60));
        assert_eq!(iq_reduceLeadTime(&mut m, q, 60), Ok(40));
        assert_eq!(sti_indexDue(&mut m, q), Ok(1));
        assert_eq!(iq_remove(&mut m, q), Ok(7));
        assert_eq!(m.mem.u32(q + QUEUE_TOTAL), 50);
        iq_increaseLeadTime(&mut m, q, 5).unwrap();
        assert_eq!(iq_reduceLeadTimeAll(&mut m, q), Ok(55));
        assert_eq!(iq_remove(&mut m, q), Ok(8));
        assert_eq!(sti_indexQueueIsEmpty(&mut m, q), Ok(1));
        assert_eq!(m.mem.u32(q + QUEUE_TOTAL), 0);
    }

    #[test]
    fn a_reset_empties_the_list_and_the_iterator_walks_it() {
        let mut m = Machine::new();
        let q = queue(&mut m);
        el_addToTail(&mut m, q, 1, 10).unwrap();
        el_addToHead(&mut m, q, 0, 5).unwrap();
        let it = el_newIter(&mut m, q).unwrap();
        el_addAfter(&mut m, q, it, 9, 1).unwrap();
        let mut seen = Vec::new();
        while el_iterInBounds(&mut m, it).unwrap() != 0 {
            let at = el_iterPostInc(&mut m, it, 0).unwrap();
            seen.push(m.mem.i32(at + LINK_INDEX));
        }
        assert_eq!(seen, [0, 9, 1]);
        el_iterReset(&mut m, it).unwrap();
        el_removeAfter(&mut m, q, it).unwrap();
        el_listReset(&mut m, q).unwrap();
        assert_eq!(sti_esListIsEmpty(&mut m, q), Ok(1));
        assert_eq!(m.mem.i32(q + LIST_TAIL), 0);
    }
}
