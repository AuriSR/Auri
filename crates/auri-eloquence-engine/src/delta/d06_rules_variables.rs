//! Translated from `src/delta/delta.c`.

use crate::bridge::vsetsc;
use crate::delta::layout::{
    actrec, delta_fixed_int, delta_int_fixed, fielddesc, loc as dloc, operand, owner, stack, state, stmt, token, tpos, vars, DK_FIXED, DK_LONG,
    DK_SHORT, DK_SHORT2, DK_SYNC, DK_UBYTE, EVV_WALK_MAX,
};
use crate::delta::tables::{delta_ETI2WPM_Table, delta_ExpTable, delta_MidlineVals, delta_PwindModTable, delta_SpeedTable};
use crate::delta::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

fn set_operand(m: &mut Machine, op: Ref, ptr: Ref, kind: i16) {
    m.mem.set_i32(op + operand::PTR, ptr);
    m.mem.set_i16(op + operand::KIND, kind);
    m.mem.set_i8(op + operand::FLAG, 0);
}

fn vars_testing(m: &Machine, d: Ref) -> bool {
    let v = m.mem.i32(d + state::VARS);
    m.mem.i8(v + vars::TESTING) != 0
}

/// `vstmtbl[st].fields[fld].kind`
fn field_kind(m: &mut Machine, st: u8, fld: u8) -> R<i16> {
    let tbl = vstmtbl(m)?;
    let fields = m.mem.i32(tbl + st as i32 * stmt::SIZE + stmt::FIELDS);
    Ok(m.mem.i16(fields + fld as i32 * fielddesc::SIZE + fielddesc::KIND))
}

/// C: `src/delta/delta.c`, `deltaReinit`.
pub fn deltaReinit(m: &mut Machine, d: Ref, full: i32) -> R<()> {
    let s = m.mem.i32(d + state::STACK);
    let base = m.mem.i32(m.mem.i32(d + state::VARS) + vars::FENCE_BASE);

    let l = m.mem.i32(s + stack::SPINE_L);
    CLRONESTM(m, l)?;
    let r = m.mem.i32(s + stack::SPINE_R);
    CLRONESTM(m, r)?;

    let mut i: u8 = 0;
    while i < m.mem.u8(d + state::NSTMTS) {
        let tbl = vstmtbl(m)?;
        m.mem.set_i32(tbl + i as i32 * stmt::SIZE + stmt::UNKNOWN_1C, 0);

        let pl = m.mem.i32(s + stack::SPINE_L).wrapping_add((base + i as i32).wrapping_mul(4));
        let x = m.mem.i32(pl);
        m.mem.set_i32(pl, x | 1);
        let pr = m.mem.i32(s + stack::SPINE_R).wrapping_add((base + i as i32).wrapping_mul(4));
        let x = m.mem.i32(pr);
        m.mem.set_i32(pr, x | 1);

        let pl = m.mem.i32(s + stack::SPINE_L).wrapping_add((base + i as i32).wrapping_mul(4));
        let x = (m.mem.i32(pl) & 3) | m.mem.i32(s + stack::SPINE_R);
        m.mem.set_i32(pl, x);
        let pr = m.mem.i32(s + stack::SPINE_R).wrapping_add(0xc + i as i32 * 4);
        let x = (m.mem.i32(pr) & 3) | m.mem.i32(s + stack::SPINE_L);
        m.mem.set_i32(pr, x);

        if full != 0 {
            vinit_stm(m, d, i as i8)?;
        }
        i = i.wrapping_add(1);
    }

    let l = m.mem.i32(s + stack::SPINE_L);
    let r = m.mem.i32(s + stack::SPINE_R);
    SETSPINER(m, d, l, r)?;
    let r = m.mem.i32(s + stack::SPINE_R);
    let l = m.mem.i32(s + stack::SPINE_L);
    SETSPINEL(m, r, l)?;
    Ok(())
}

/// C: `src/delta/delta.c`, `initdelta`.
pub fn initdelta(m: &mut Machine, d: Ref, n: u8, list: Ref) -> R<()> {
    if n == 0 {
        let mut i: u8 = 0;
        while i < m.mem.u8(d + state::NSTMTS) {
            if vinit_stm(m, d, i as i8)? == 0 {
                forceErrorBacktrack(m, d)?;
            }
            i = i.wrapping_add(1);
        }
    } else if n == m.mem.u8(d + state::NSTMTS) {
        let spine_r = m.mem.i32(m.mem.i32(d + state::STACK) + stack::SPINE_R);
        freeDeltaHeapTo(m, d, spine_r, 0)?;
        deltaReinit(m, d, 1)?;
    } else {
        let mut i: u8 = 0;
        while i < n {
            let f = m.mem.u8(list + i as i32) as i8;
            if vinit_stm(m, d, f)? == 0 {
                forceErrorBacktrack(m, d)?;
            }
            i = i.wrapping_add(1);
        }
    }

    vscaninit(m, d)
}

/// C: `src/delta/delta.c`, `init_ptr_active_record`.
pub fn init_ptr_active_record(m: &mut Machine, d: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    let ar = m.mem.i32(v + vars::ACTIVE_RECORD);
    if push_ptr(m, d, ar)? == 0 {
        return Ok(0);
    }

    let pc = m.mem.i32(v + vars::PTR_COUNT);
    m.mem.set_i32(v + vars::ACTIVE_RECORD, pc);
    Ok(1)
}

/// C: `src/delta/delta.c`, `ventproc`.
pub fn ventproc(m: &mut Machine, d: Ref, rec: Ref, index: Ref, chars: Ref, marks: Ref, jb: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let s = m.mem.i32(d + state::STACK);

    m.mem.set_i32(d + state::UNKNOWN_3C, 0);

    if rec == 0 || init_ptr_active_record(m, d)? == 0 {
        return Ok(1);
    }

    let x = m.mem.i32(v + vars::RUNNING);
    m.mem.set_i32(rec + actrec::UNKNOWN_00, x);
    m.mem.copy(rec + actrec::TAGS, v + vars::LOOP_TAG, 8);
    let x = m.mem.i8(v + vars::TESTING) as u8;
    m.mem.set_u8(rec + actrec::TESTING, x);
    let x = m.mem.i32(v + vars::BACK);
    m.mem.set_i32(rec + actrec::BACK, x);
    let x = m.mem.i32(s + stack::TOP);
    m.mem.set_i32(rec + actrec::TOP, x);
    let x = getDeltaStackVBot(m, d)?;
    m.mem.set_i32(rec + actrec::VBOT, x);
    let x = m.mem.i8(v + vars::FENCE_COUNT) as u8;
    m.mem.set_u8(rec + actrec::FENCE_COUNT, x);
    let x = m.mem.i32(v + vars::ERR_JMP);
    m.mem.set_i32(rec + actrec::ERR_JMP, x);
    m.mem.copy(rec + actrec::SCAN, v + vars::SCAN_PTR, 8);
    m.mem.copy(rec + actrec::LPTA, d + state::LPTA, tpos::SIZE as usize);
    m.mem.copy(rec + actrec::RPTA, d + state::RPTA, tpos::SIZE as usize);
    let x = m.mem.i8(v + vars::COMPARED_EQUAL) as u8;
    m.mem.set_u8(rec + actrec::COMPARED_EQUAL, x);
    let x = m.mem.i8(s + stack::NAMES_DEPTH) as u8;
    m.mem.set_u8(rec + actrec::NAMES_DEPTH, x);

    let size = m.mem.i32(s + stack::SIZE_A8);
    bs_room(m, d, s, size)?;
    let size = m.mem.i32(s + stack::SIZE_A8);
    let top = m.mem.i32(s + stack::TOP).wrapping_sub(size);
    m.mem.set_i32(s + stack::TOP, top);
    let slot = m.mem.i32(s + stack::TOP);
    let size = m.mem.i32(s + stack::SIZE_A8);
    let limit = m.mem.i32(s + stack::LIMIT).wrapping_sub(size);
    m.mem.set_i32(s + stack::LIMIT, limit);

    m.mem.set_u8(slot, 7);
    m.mem.set_i32(slot + 4, rec);

    let x = m.mem.i32(d + state::FENCE_CHARS);
    m.mem.set_i32(slot + 0xc, x);
    m.mem.set_i32(d + state::FENCE_CHARS, chars);
    let x = m.mem.i32(d + state::FENCE_INDEX);
    m.mem.set_i32(slot + 8, x);
    m.mem.set_i32(d + state::FENCE_INDEX, index);
    let x = m.mem.i32(d + state::FENCE_MARKS);
    m.mem.set_i32(slot + 0x10, x);
    m.mem.set_i32(d + state::FENCE_MARKS, marks);

    let top = m.mem.i32(s + stack::TOP);
    m.mem.set_i32(v + vars::BACK, top);
    m.mem.set_i32(v + vars::ERR_JMP, jb);
    Ok(0)
}

/// C: `src/delta/delta.c`, `vretproc`.
pub fn vretproc(m: &mut Machine, d: Ref, tag: i32) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let s = m.mem.i32(d + state::STACK);
    let mut exhausted = 0;
    let _ = tag;

    let mut r = if ret_ptr_active_record(m, d)? != 0 { 0 } else { 1 };

    if emptyDeltaStack(m, d)? != 0 {
        exhausted = 1;
    }

    let back = m.mem.i32(v + vars::BACK);
    let frame = popDeltaStackFrame(m, d, back)?;
    let rec = m.mem.i32(frame + 4);

    let frame = m.mem.i32(s + stack::TOP);
    let x = m.mem.i32(frame + 0xc);
    m.mem.set_i32(d + state::FENCE_CHARS, x);
    let x = m.mem.i32(frame + 8);
    m.mem.set_i32(d + state::FENCE_INDEX, x);
    let x = m.mem.i32(frame + 0x10);
    m.mem.set_i32(d + state::FENCE_MARKS, x);

    let x = m.mem.i32(rec + actrec::UNKNOWN_00);
    m.mem.set_i32(v + vars::RUNNING, x);
    m.mem.copy(v + vars::LOOP_TAG, rec + actrec::TAGS, 8);
    let x = m.mem.u8(rec + actrec::TESTING) as i8;
    m.mem.set_i8(v + vars::TESTING, x);
    let x = m.mem.i32(rec + actrec::BACK);
    m.mem.set_i32(v + vars::BACK, x);
    let top = m.mem.i32(rec + actrec::TOP);
    freeDeltaStackTo(m, d, top)?;
    let vbot = m.mem.i32(rec + actrec::VBOT);
    setDeltaStackVBot(m, d, vbot)?;
    let x = m.mem.u8(rec + actrec::FENCE_COUNT) as i8;
    m.mem.set_i8(v + vars::FENCE_COUNT, x);
    let x = m.mem.i32(rec + actrec::ERR_JMP);
    m.mem.set_i32(v + vars::ERR_JMP, x);
    m.mem.copy(v + vars::SCAN_PTR, rec + actrec::SCAN, 8);
    m.mem.copy(d + state::LPTA, rec + actrec::LPTA, tpos::SIZE as usize);
    m.mem.copy(d + state::RPTA, rec + actrec::RPTA, tpos::SIZE as usize);
    let x = m.mem.u8(rec + actrec::COMPARED_EQUAL) as i8;
    m.mem.set_i8(v + vars::COMPARED_EQUAL, x);
    let x = m.mem.u8(rec + actrec::NAMES_DEPTH) as i8;
    m.mem.set_i8(s + stack::NAMES_DEPTH, x);
    m.mem.set_i32(v + vars::UNKNOWN_11E8, 0);

    if exhausted != 0 {
        let o = m.mem.i32(d + state::OWNER);
        m.mem.set_i32(o + owner::CODE, 0xea);
        r = if deltaErrorThrown(m, d)? != 0 { 1 } else { 0 };
    } else if deltaErrorThrown(m, d)? != 0 {
        forceErrorBacktrack(m, d)?;
    }

    Ok(r)
}

/// C: `src/delta/delta.c`, `succeed`.
pub fn succeed(m: &mut Machine, d: Ref) -> R<i32> {
    vretproc(m, d, 1)
}

/// C: `src/delta/delta.c`, `move_lng`.
pub fn move_lng(m: &mut Machine, d: Ref, loc: Ref, value: i32) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    let kind = m.mem.i16(loc + dloc::KIND);
    if kind == DK_SYNC || kind == DK_LONG {
        m.mem.set_i32(loc + dloc::VALUE, value);
        return Ok(());
    }

    if kind == DK_SHORT2 {
        m.mem.set_i16(loc + dloc::FIELD, value as i16);
        return Ok(());
    }

    if kind < 0 {
        forceErrorBacktrack(m, d)?;
        return Ok(());
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);
    let pv = m.mem.stack_alloc(4);
    m.mem.set_i32(pv, value);
    set_operand(m, a, pv, DK_LONG);

    vinitloc_new(m, d, b, loc)?;
    vassign(m, d, b, a)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `move_i`.
pub fn move_i(m: &mut Machine, d: Ref, loc: Ref, value: i16) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    let kind = m.mem.i16(loc + dloc::KIND);
    if kind == DK_SYNC || kind == DK_LONG {
        m.mem.set_i32(loc + dloc::VALUE, value as i32);
        return Ok(());
    }

    if kind == DK_SHORT2 {
        m.mem.set_i16(loc + dloc::FIELD, value);
        return Ok(());
    }

    if kind == DK_FIXED {
        m.mem.set_i32(loc + dloc::VALUE, delta_int_fixed(value as i32));
        return Ok(());
    }

    if kind < 0 {
        forceErrorBacktrack(m, d)?;
        return Ok(());
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);
    let pv = m.mem.stack_alloc(2);
    m.mem.set_i16(pv, value);
    set_operand(m, a, pv, DK_SHORT2);

    vinitloc_new(m, d, b, loc)?;
    vassign(m, d, b, a)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `move_f`.
pub fn move_f(m: &mut Machine, d: Ref, loc: Ref, value: i32) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    let kind = m.mem.i16(loc + dloc::KIND);
    match kind {
        DK_SYNC | DK_LONG => {
            m.mem.set_i32(loc + dloc::VALUE, delta_fixed_int(value));
            return Ok(());
        }
        DK_FIXED => {
            m.mem.set_i32(loc + dloc::VALUE, value);
            return Ok(());
        }
        DK_SHORT2 => {
            m.mem.set_i16(loc + dloc::FIELD, delta_fixed_int(value) as i16);
            return Ok(());
        }
        _ => {}
    }

    if kind < 0 {
        forceErrorBacktrack(m, d)?;
        return Ok(());
    }

    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);
    let pv = m.mem.stack_alloc(4);
    m.mem.set_i32(pv, value);
    set_operand(m, a, pv, DK_FIXED);

    vinitloc_new(m, d, b, loc)?;
    vassign(m, d, b, a)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `pause`.
pub fn pause(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/delta/delta.c`, `actd_goto`.
pub fn actd_goto(m: &mut Machine, d: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    let x = m.mem.i16(v + vars::UNKNOWN_11EC) as i32;
    m.mem.set_i32(d + state::UNKNOWN_3C, x);
    Ok(2)
}

/// C: `src/delta/delta.c`, `npush_lng`.
pub fn npush_lng(m: &mut Machine, d: Ref, v: i32) -> R<()> {
    let mark = m.mem.stack_mark();
    let op = m.mem.stack_alloc(operand::SIZE as usize);
    let pv = m.mem.stack_alloc(4);
    m.mem.set_i32(pv, v);
    set_operand(m, op, pv, DK_LONG);
    vnspush(m, d, op)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `npush_l`.
pub fn npush_l(m: &mut Machine, d: Ref, x: i32) -> R<()> {
    let mark = m.mem.stack_mark();
    let op = m.mem.stack_alloc(operand::SIZE as usize);
    let pv = m.mem.stack_alloc(4);
    m.mem.set_i32(pv, x);
    set_operand(m, op, pv, DK_SHORT);
    vnspush(m, d, op)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `ncompare`.
pub fn ncompare(m: &mut Machine, d: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    vnspop(m, d, a)?;
    vnspop(m, d, b)?;
    vcompare(m, d, a, b)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `back`.
pub fn back(m: &mut Machine, d: Ref) -> R<i32> {
    let _ = (m, d);
    Ok(1)
}

/// C: `src/delta/delta.c`, `back_nboa`.
pub fn back_nboa(m: &mut Machine, d: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::UNKNOWN_11E8, 1);
    Ok(1)
}

/// C: `src/delta/delta.c`, `npush_v`.
pub fn npush_v(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let op = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, op, loc)?;
    vnspush(m, d, op)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `npush_vf`.
pub fn npush_vf(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let op = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, op, loc)?;
    vnspush(m, d, op)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `c_assvar`.
pub fn c_assvar(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }
    reset_field(m, loc)
}

/// C: `src/delta/delta.c`, `advance_strm`.
pub fn advance_strm(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(if vscanadv(m, d, 0, 1)? != 0 { 0 } else { 1 })
}

/// C: `src/delta/delta.c`, `absoluteSyncNum`.
pub fn absoluteSyncNum(m: &mut Machine, d: Ref, p: Ref) -> R<i32> {
    if p == 0 {
        return Ok(-1);
    }

    let unit = m.mem.i32(m.mem.i32(d + state::STACK) + stack::SYNC_SIZE);
    getDeltaHeapSegNumber(m, d, p, unit)
}

/// C: `src/delta/delta.c`, `while_iterate`.
pub fn while_iterate(m: &mut Machine, d: Ref, test_tag: i16, loop_tag: i16) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    m.mem.set_i32(v + vars::LOOP_TAG, loop_tag as i32);
    m.mem.set_i32(v + vars::TEST_TAG, test_tag as i32);
    clearDeltaStackBack(m, d)?;
    let s = m.mem.i32(d + state::STACK);
    m.mem.set_i32(s + stack::UNKNOWN_9C, 0);
    Ok(2)
}

/// C: `src/delta/delta.c`, `proj_def`.
pub fn proj_def(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    let fail = if vsync_tv(m, d, d + state::LPTA)? == 0 {
        true
    } else {
        let node = m.mem.i32(d + state::LPTA + tpos::NODE);
        vdef_proj(m, d, node, f)? == 0
    };
    if fail {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_movel`.
pub fn rpta_movel(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    if vmove_tv(m, d, d + state::RPTA)? == 0 || m.mem.i32(d + state::RPTA + tpos::NODE) == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let node = m.mem.i32(d + state::RPTA + tpos::NODE);
    let n = vmovel(m, d, node, f)?;
    m.mem.set_i32(d + state::RPTA + tpos::NODE, n);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_tstmovel`.
pub fn lpta_tstmovel(m: &mut Machine, d: Ref, f: u8) -> R<i32> {
    if vtsttmark_tv(m, d, d + state::LPTA, 0)? != 0 || m.mem.i32(d + state::LPTA + tpos::NODE) == 0 {
        return Ok(1);
    }

    let node = m.mem.i32(d + state::LPTA + tpos::NODE);
    let n = vmovel(m, d, node, f)?;
    m.mem.set_i32(d + state::LPTA + tpos::NODE, n);
    Ok(0)
}

/// C: `src/delta/delta.c`, `rpta_storep`.
pub fn rpta_storep(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    if vsync_tv(m, d, d + state::RPTA)? == 0 {
        forceErrorBacktrack(m, d)?;
    }

    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    let node = m.mem.i32(d + state::RPTA + tpos::NODE);
    m.mem.set_i32(loc + dloc::VALUE, node);
    Ok(())
}

/// `pta.flags = flags; pta.field = (int8_t)f;`
fn set_pta(m: &mut Machine, p: Ref, flags: u8, f: u8) {
    m.mem.set_u8(p + tpos::FLAGS, flags);
    m.mem.set_i8(p + tpos::FIELD, f as i8);
}

/// C: `src/delta/delta.c`, `lpta_loadv`.
pub fn lpta_loadv(m: &mut Machine, d: Ref, f: u8, loc: Ref) -> R<()> {
    let p = d + state::LPTA;
    set_pta(m, p, 2, f);

    let kind = m.mem.i16(loc + dloc::KIND);
    if kind == DK_LONG {
        let x = m.mem.i32(loc + dloc::VALUE);
        m.mem.set_i32(p + tpos::OFFSET, x);
    } else if kind == DK_SHORT2 {
        let x = m.mem.i16(loc + dloc::FIELD) as i32;
        m.mem.set_i32(p + tpos::OFFSET, x);
    } else if kind == DK_FIXED {
        let x = delta_fixed_int(m.mem.i32(loc + dloc::VALUE));
        m.mem.set_i32(p + tpos::OFFSET, x);
    } else {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_loadi`.
pub fn lpta_loadi(m: &mut Machine, d: Ref, f: u8, v: i32) -> R<()> {
    let p = d + state::LPTA;
    set_pta(m, p, 2, f);

    let fld = m.mem.i8(d + state::LPTA + tpos::FIELD);
    if let -4 | -3 = STMTYP(m, fld)? {
        m.mem.set_i32(p + tpos::OFFSET, v as i16 as i32);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_loadi`.
pub fn rpta_loadi(m: &mut Machine, d: Ref, f: u8, v: i32) -> R<()> {
    let p = d + state::RPTA;
    set_pta(m, p, 2, f);

    let fld = m.mem.i8(d + state::LPTA + tpos::FIELD);
    if let -4 | -3 = STMTYP(m, fld)? {
        m.mem.set_i32(p + tpos::OFFSET, v as i16 as i32);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_loadlng`.
pub fn lpta_loadlng(m: &mut Machine, d: Ref, f: u8, v: i32) -> R<()> {
    let p = d + state::LPTA;
    set_pta(m, p, 2, f);

    let fld = m.mem.i8(d + state::LPTA + tpos::FIELD);
    if let -4 | -3 = STMTYP(m, fld)? {
        m.mem.set_i32(p + tpos::OFFSET, v);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_loadl`.
pub fn rpta_loadl(m: &mut Machine, d: Ref, f: u8, v: i32) -> R<()> {
    let p = d + state::RPTA;
    set_pta(m, p, 2, f);

    let fld = m.mem.i8(d + state::LPTA + tpos::FIELD);
    if let -4 | -3 = STMTYP(m, fld)? {
        m.mem.set_i32(p + tpos::OFFSET, v);
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_loadv`.
pub fn rpta_loadv(m: &mut Machine, d: Ref, f: u8, loc: Ref) -> R<()> {
    let p = d + state::RPTA;
    set_pta(m, p, 2, f);

    let kind = m.mem.i16(loc + dloc::KIND);
    if kind == DK_LONG {
        let x = m.mem.i32(loc + dloc::VALUE);
        m.mem.set_i32(p + tpos::OFFSET, x);
    } else if kind == DK_SHORT2 {
        let x = m.mem.i16(loc + dloc::FIELD) as i32;
        m.mem.set_i32(p + tpos::OFFSET, x);
    } else {
        forceErrorBacktrack(m, d)?;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_leftmost`.
pub fn lpta_leftmost(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    set_pta(m, d + state::LPTA, 6, f);
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_leftmost`.
pub fn rpta_leftmost(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    set_pta(m, d + state::RPTA, 6, f);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_rightmost`.
pub fn lpta_rightmost(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    set_pta(m, d + state::LPTA, 0xa, f);
    Ok(())
}

/// C: `src/delta/delta.c`, `rpta_rightmost`.
pub fn rpta_rightmost(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    set_pta(m, d + state::RPTA, 0xa, f);
    Ok(())
}

fn settvar_common(m: &mut Machine, d: Ref, loc: Ref, v: i32) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    let mark = m.mem.stack_mark();
    let pv = m.mem.stack_alloc(4);
    m.mem.set_i32(pv, v);
    let st = m.mem.i8(loc) as u8;
    vinitflds(m, d, st, loc + dloc::VALUE, pv)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `settvar_i`.
pub fn settvar_i(m: &mut Machine, d: Ref, loc: Ref, v: i32) -> R<()> {
    settvar_common(m, d, loc, v)
}

/// C: `src/delta/delta.c`, `settvar_s`.
pub fn settvar_s(m: &mut Machine, d: Ref, loc: Ref, v: i32) -> R<()> {
    settvar_common(m, d, loc, v)
}

/// C: `src/delta/delta.c`, `settvar_l`.
pub fn settvar_l(m: &mut Machine, d: Ref, loc: Ref, v: i32) -> R<()> {
    settvar_common(m, d, loc, v)
}

/// C: `src/delta/delta.c`, `settvar_lng`.
pub fn settvar_lng(m: &mut Machine, d: Ref, loc: Ref, v: i32) -> R<()> {
    settvar_common(m, d, loc, v)
}

/// C: `src/delta/delta.c`, `settvar_v`.
pub fn settvar_v(m: &mut Machine, d: Ref, loc: Ref, src: Ref) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);
    vinitloc_new(m, d, v, src)?;
    let st = m.mem.i8(loc) as u8;
    let ptr = m.mem.i32(v + operand::PTR);
    vinitflds(m, d, st, loc + dloc::VALUE, ptr)?;
    reset_field(m, src)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `assok`.
pub fn assok(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let _ = d;
    reset_field(m, loc)
}

/// C: `src/delta/delta.c`, `noass`.
pub fn noass(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let _ = d;
    reset_field(m, loc)
}

/// C: `src/delta/delta.c`, `chkvars`.
pub fn chkvars(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/delta/delta.c`, `chkokass`.
pub fn chkokass(m: &mut Machine, d: Ref) -> R<()> {
    let _ = (m, d);
    Ok(())
}

/// C: `src/delta/delta.c`, `vnegative`.
pub fn vnegative(m: &mut Machine, d: Ref, v: Ref) -> R<i32> {
    let _ = d;

    let kind = m.mem.i16(v + operand::KIND);
    let ptr = m.mem.i32(v + operand::PTR);
    if kind == DK_LONG {
        return Ok((m.mem.i32(ptr) < 0) as i32);
    }

    if kind == DK_SHORT2 {
        return Ok((m.mem.i16(ptr) < 0) as i32);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `compare_tvars`.
pub fn compare_tvars(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let x = m.mem.stack_alloc(operand::SIZE as usize);
    let y = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, x, a)?;
    vinitloc_new(m, d, y, b)?;
    vcompare(m, d, x, y)?;
    reset_field(m, a)?;
    reset_field(m, b)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `compare_two`.
pub fn compare_two(m: &mut Machine, d: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);

    vnspop(m, d, a)?;
    vnspop(m, d, b)?;
    vcompare(m, d, a, b)?;
    m.mem.stack_release(mark);
    let v = m.mem.i32(d + state::VARS);
    Ok(m.mem.i8(v + vars::COMPARED_EQUAL) as i32)
}

/// C: `src/delta/delta.c`, `if_testeq`.
pub fn if_testeq(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compare_two(m, d)? != 0) as i32)
}

/// C: `src/delta/delta.c`, `if_testneq`.
pub fn if_testneq(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compare_two(m, d)? == 0) as i32)
}

/// C: `src/delta/delta.c`, `if_testlt`.
pub fn if_testlt(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compare_two(m, d)? != -1) as i32)
}

/// C: `src/delta/delta.c`, `if_testle`.
pub fn if_testle(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compare_two(m, d)? == 1) as i32)
}

/// C: `src/delta/delta.c`, `if_testgt`.
pub fn if_testgt(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compare_two(m, d)? != 1) as i32)
}

/// C: `src/delta/delta.c`, `if_testge`.
pub fn if_testge(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((compare_two(m, d)? == -1) as i32)
}

/// C: `src/delta/delta.c`, `npop`.
pub fn npop(m: &mut Machine, d: Ref, loc: Ref) -> R<()> {
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);
    let dst = m.mem.stack_alloc(operand::SIZE as usize);

    vnspop(m, d, v)?;

    if vars_testing(m, d) {
        save_var(m, d, loc)?;
    }

    vinitloc_new(m, d, dst, loc)?;
    vassign(m, d, dst, v)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `ncompare_s`.
pub fn ncompare_s(m: &mut Machine, d: Ref, c: u8) -> R<()> {
    let mark = m.mem.stack_mark();
    let v = m.mem.stack_alloc(operand::SIZE as usize);
    let w = m.mem.stack_alloc(operand::SIZE as usize);
    let pc = m.mem.stack_alloc(1);

    vnspop(m, d, v)?;

    if m.mem.i16(v + operand::KIND) == DK_UBYTE {
        let a = m.mem.u8(m.mem.i32(v + operand::PTR)) as u32;
        let vv = m.mem.i32(d + state::VARS);

        if a == c as u32 {
            m.mem.set_i8(vv + vars::COMPARED_EQUAL, 0);
        } else if a as i32 > c as i32 {
            m.mem.set_i8(vv + vars::COMPARED_EQUAL, 1);
        } else {
            m.mem.set_i8(vv + vars::COMPARED_EQUAL, -1);
        }
        m.mem.stack_release(mark);
        return Ok(());
    }

    m.mem.set_u8(pc, c);
    set_operand(m, w, pc, DK_UBYTE);
    vcompare(m, d, w, v)?;
    m.mem.stack_release(mark);
    Ok(())
}

/// C: `src/delta/delta.c`, `forall_to_test`.
pub fn forall_to_test(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let x = m.mem.stack_alloc(operand::SIZE as usize);
    let y = m.mem.stack_alloc(operand::SIZE as usize);

    vinitloc_new(m, d, x, a)?;
    vinitloc_new(m, d, y, b)?;
    vcompare(m, d, x, y)?;
    reset_field(m, a)?;
    reset_field(m, b)?;
    m.mem.stack_release(mark);

    let v = m.mem.i32(d + state::VARS);
    if m.mem.i8(v + vars::COMPARED_EQUAL) != 0 {
        return Ok(0);
    }

    let t = m.mem.i32(v + vars::TEST_TAG);
    m.mem.set_i32(d + state::UNKNOWN_3C, t);
    Ok(2)
}

/// `mark_i`, `mark_l`
fn mark_common(m: &mut Machine, d: Ref, st: u8, fld: u8, v: i32, mode: u8, want: i16) -> R<i32> {
    if vrange_2pt(m, d, d + state::LPTA, d + state::RPTA, st as i8, mode)? != 0 {
        return Ok(1);
    }

    if field_kind(m, st, fld)? == want {
        let mark = m.mem.stack_mark();
        let pv = m.mem.stack_alloc(4);
        m.mem.set_i32(pv, v);
        let l = m.mem.i32(d + state::LPTA + tpos::NODE);
        let r = m.mem.i32(d + state::RPTA + tpos::NODE);
        vmark(m, d, st, fld, l, r, pv)?;
        m.mem.stack_release(mark);
    }

    Ok(0)
}

/// C: `src/delta/delta.c`, `mark_i`.
pub fn mark_i(m: &mut Machine, d: Ref, st: u8, fld: u8, v: i32, mode: u8) -> R<i32> {
    mark_common(m, d, st, fld, v, mode, DK_SHORT2)
}

/// C: `src/delta/delta.c`, `mark_l`.
pub fn mark_l(m: &mut Machine, d: Ref, st: u8, fld: u8, v: i32, mode: u8) -> R<i32> {
    mark_common(m, d, st, fld, v, mode, DK_SHORT)
}

/// C: `src/delta/delta.c`, `mark_lng`.
pub fn mark_lng(m: &mut Machine, d: Ref, st: u8, fld: u8, v: i32, mode: u8) -> R<i32> {
    mark_common(m, d, st, fld, v, mode, DK_LONG)
}

/// C: `src/delta/delta.c`, `SETCTXL`.
pub fn SETCTXL(m: &mut Machine, d: Ref, table: Ref, idx: u8, bits: i32) -> R<()> {
    vsetsc(m, d, 1, 1, table, idx, bits)
}

/// C: `src/delta/delta.c`, `SETCTXR`.
pub fn SETCTXR(m: &mut Machine, d: Ref, table: Ref, idx: u8, bits: i32) -> R<()> {
    vsetsc(m, d, 0, 1, table, idx, bits)
}

/// C: `src/delta/delta.c`, `vctxt_tv`.
pub fn vctxt_tv(m: &mut Machine, d: Ref, p: Ref) -> R<i32> {
    if m.mem.u8(p + tpos::FLAGS) & 1 != 0 {
        return Ok(1);
    }

    match vnormalize(m, d, p)? {
        2 => Ok(1),
        3 | 4 => {
            m.mem.set_u8(p + tpos::FLAGS, 1);
            Ok(1)
        }
        _ => Ok(0),
    }
}

/// C: `src/delta/delta.c`, `testeq_tvars`.
pub fn testeq_tvars(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    compare_tvars(m, d, a, b)?;
    testeq(m, d)
}

/// C: `src/delta/delta.c`, `testneq_tvars`.
pub fn testneq_tvars(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<i32> {
    compare_tvars(m, d, a, b)?;
    testneq(m, d)
}

/// C: `src/delta/delta.c`, `if_testeq_v_i`.
pub fn if_testeq_v_i(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_i(m, d, x)?;
    if_testeq(m, d)
}

/// C: `src/delta/delta.c`, `if_testneq_v_i`.
pub fn if_testneq_v_i(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_i(m, d, x)?;
    if_testneq(m, d)
}

/// C: `src/delta/delta.c`, `if_testlt_v_i`.
pub fn if_testlt_v_i(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_i(m, d, x)?;
    if_testlt(m, d)
}

/// C: `src/delta/delta.c`, `if_testgt_v_i`.
pub fn if_testgt_v_i(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_i(m, d, x)?;
    if_testgt(m, d)
}

/// C: `src/delta/delta.c`, `if_testge_v_i`.
pub fn if_testge_v_i(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_i(m, d, x)?;
    if_testge(m, d)
}

/// C: `src/delta/delta.c`, `if_testle_v_i`.
pub fn if_testle_v_i(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_i(m, d, x)?;
    if_testle(m, d)
}

/// C: `src/delta/delta.c`, `if_testeq_v_lng`.
pub fn if_testeq_v_lng(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_lng(m, d, x)?;
    if_testeq(m, d)
}

/// C: `src/delta/delta.c`, `if_testneq_v_lng`.
pub fn if_testneq_v_lng(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_lng(m, d, x)?;
    if_testneq(m, d)
}

/// C: `src/delta/delta.c`, `if_testlt_v_lng`.
pub fn if_testlt_v_lng(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_lng(m, d, x)?;
    if_testlt(m, d)
}

/// C: `src/delta/delta.c`, `if_testgt_v_lng`.
pub fn if_testgt_v_lng(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_lng(m, d, x)?;
    if_testgt(m, d)
}

/// C: `src/delta/delta.c`, `if_testge_v_lng`.
pub fn if_testge_v_lng(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_lng(m, d, x)?;
    if_testge(m, d)
}

/// C: `src/delta/delta.c`, `if_testle_v_lng`.
pub fn if_testle_v_lng(m: &mut Machine, d: Ref, loc: Ref, x: i32) -> R<i32> {
    npush_v(m, d, loc)?;
    npush_lng(m, d, x)?;
    if_testle(m, d)
}

/// C: `src/delta/delta.c`, `proj_def_mult`.
pub fn proj_def_mult(m: &mut Machine, d: Ref, n: u8, str: Ref, p: Ref) -> R<()> {
    let mut i: i32 = 0;
    while i < n as i32 {
        lpta_loadp(m, d, p)?;
        let f = m.mem.u8(str + i);
        proj_def(m, d, f)?;
        i += 1;
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `pta_ctxt`.
pub fn pta_ctxt(m: &mut Machine, d: Ref, p: Ref, f: u8, back: i32) -> R<()> {
    if vctxt_tv(m, d, p)? == 0 || m.mem.i32(p + tpos::NODE) == 0 {
        forceErrorBacktrack(m, d)?;
    }

    let node = m.mem.i32(p + tpos::NODE);
    let base = m.mem.i32(m.mem.i32(d + state::VARS) + vars::FENCE_BASE);
    let at = node.wrapping_add(base.wrapping_add(f as i32).wrapping_mul(4));
    if m.mem.i32(at) & 1 != 0 {
        return Ok(());
    }

    let n = vgetsc(m, d, back, 1, node, f)?;
    m.mem.set_i32(p + tpos::NODE, n);
    Ok(())
}

/// C: `src/delta/delta.c`, `lpta_ctxtl`.
pub fn lpta_ctxtl(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    pta_ctxt(m, d, d + state::LPTA, f, 1)
}

/// C: `src/delta/delta.c`, `lpta_ctxtr`.
pub fn lpta_ctxtr(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    pta_ctxt(m, d, d + state::LPTA, f, 0)
}

/// C: `src/delta/delta.c`, `rpta_ctxtl`.
pub fn rpta_ctxtl(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    pta_ctxt(m, d, d + state::RPTA, f, 1)
}

/// C: `src/delta/delta.c`, `rpta_ctxtr`.
pub fn rpta_ctxtr(m: &mut Machine, d: Ref, f: u8) -> R<()> {
    pta_ctxt(m, d, d + state::RPTA, f, 0)
}

fn eti2wpm(v: i16) -> i16 {
    let mut v = v;
    if v < 0 {
        v = 0;
    }
    if v >= 0xfb {
        v = 0xfa;
    }
    delta_ETI2WPM_Table[v as usize]
}

/// C: `src/delta/delta.c`, `calcETI2WPM`.
pub fn calcETI2WPM(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let v = m.mem.i16(in_ + dloc::FIELD);
    m.mem.set_i16(out + dloc::FIELD, eti2wpm(v));
    Ok(0)
}

fn midline(v: i16) -> i16 {
    // C: `if (v < 0) v = 0; if (v > 0x64) v = 0x64;`
    let v = v.clamp(0, 0x64);
    delta_MidlineVals[v as usize]
}

/// C: `src/delta/delta.c`, `calcMidline`.
pub fn calcMidline(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let v = m.mem.i16(in_ + dloc::FIELD);
    let r = midline(v);

    if out.wrapping_add(dloc::FIELD) != 0 {
        m.mem.set_i16(out + dloc::FIELD, r);
    }

    Ok(0)
}

fn speed_factor(v: i16) -> i32 {
    let mut n: i32 = if v < 0 { 0 } else { v as i32 };
    if n > 0x96 {
        n = 0x96;
    }
    delta_SpeedTable[n as i16 as usize] as i32
}

/// C: `src/delta/delta.c`, `calcSpeedFactori`.
pub fn calcSpeedFactori(m: &mut Machine, d: Ref, in_: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let v = m.mem.i16(in_ + dloc::FIELD);
    m.mem.set_i32(out + dloc::VALUE, speed_factor(v));
    Ok(0)
}

/// C: `src/delta/delta.c`, `copyvar`.
pub fn copyvar(m: &mut Machine, d: Ref, a: Ref, b: Ref) -> R<()> {
    if vars_testing(m, d) {
        save_var(m, d, a)?;
    }

    let mark = m.mem.stack_mark();
    let x = m.mem.stack_alloc(operand::SIZE as usize);
    let y = m.mem.stack_alloc(operand::SIZE as usize);
    vinitloc_new(m, d, x, a)?;
    vinitloc_new(m, d, y, b)?;
    vassign(m, d, x, y)?;

    if m.mem.i16(a + dloc::KIND) >= 0 {
        reset_field(m, a)?;
    }
    if m.mem.i16(b + dloc::KIND) >= 0 {
        reset_field(m, b)?;
    }
    m.mem.stack_release(mark);
    Ok(())
}

fn forall_adv_common(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, rev: u8) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, rev);

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }

    clearDeltaStackBack(m, d)?;
    let s = m.mem.i32(d + state::STACK);
    m.mem.set_i32(s + stack::UNKNOWN_9C, 0);
    m.mem.set_i8(v + vars::TESTING, 1);
    m.mem.set_i32(d + state::UNKNOWN_3C, bound as i32);
    let sp = m.mem.i32(v + vars::SCAN_PTR);
    m.mem.set_i32(tok + token::VALUE, sp);
    Ok(2)
}

/// C: `src/delta/delta.c`, `forall_adv_l`.
pub fn forall_adv_l(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref) -> R<i32> {
    forall_adv_common(m, d, tag, loop_, bound, f, tok, 0)
}

/// C: `src/delta/delta.c`, `forall_adv_r`.
pub fn forall_adv_r(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref) -> R<i32> {
    forall_adv_common(m, d, tag, loop_, bound, f, tok, 1)
}

/// C: `src/delta/delta.c`, `forto_adv_l`.
#[allow(clippy::too_many_arguments)]
pub fn forto_adv_l(m: &mut Machine, d: Ref, tag: i16, loop_: i16, bound: i16, f: u8, tok: Ref, end: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    if for_loop_preamble(m, d, tag as i32, loop_ as i32, f as i32, tok)? == 0 {
        return Ok(1);
    }

    m.mem.set_u8(v + vars::SCAN_REV, 0);

    if vscanadv(m, d, 1, 0)? == 0 {
        return Ok(0);
    }
    if m.mem.i32(v + vars::SCAN_PTR) == m.mem.i32(end + token::VALUE) {
        return Ok(0);
    }

    clearDeltaStackBack(m, d)?;
    let s = m.mem.i32(d + state::STACK);
    m.mem.set_i32(s + stack::UNKNOWN_9C, 0);
    m.mem.set_i8(v + vars::TESTING, 1);
    m.mem.set_i32(d + state::UNKNOWN_3C, bound as i32);
    let sp = m.mem.i32(v + vars::SCAN_PTR);
    m.mem.set_i32(tok + token::VALUE, sp);
    Ok(2)
}

/// C: `src/delta/delta.c`, `for_test`.
pub fn for_test(m: &mut Machine, d: Ref, var: Ref, bound: Ref, step: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);
    let c = m.mem.stack_alloc(operand::SIZE as usize);
    let v = m.mem.i32(d + state::VARS);

    m.mem.set_i8(v + vars::TESTING, 0);

    vinitloc_new(m, d, a, var)?;
    vinitloc_new(m, d, b, bound)?;
    vinitloc_new(m, d, c, step)?;
    vcompare(m, d, a, b)?;

    reset_field(m, var)?;
    reset_field(m, bound)?;
    reset_field(m, step)?;

    let neg = vnegative(m, d, c)?;
    m.mem.stack_release(mark);
    if neg != 0 {
        if m.mem.i8(v + vars::COMPARED_EQUAL) != -1 {
            return Ok(0);
        }
    } else if m.mem.i8(v + vars::COMPARED_EQUAL) != 1 {
        return Ok(0);
    }

    let t = m.mem.i32(v + vars::TEST_TAG);
    m.mem.set_i32(d + state::UNKNOWN_3C, t);
    Ok(2)
}

/// C: `src/delta/delta.c`, `for_adv`.
pub fn for_adv(m: &mut Machine, d: Ref, test_tag: i16, loop_tag: i16, var: Ref, bound: Ref, step: Ref) -> R<i32> {
    let mark = m.mem.stack_mark();
    let a = m.mem.stack_alloc(operand::SIZE as usize);
    let b = m.mem.stack_alloc(operand::SIZE as usize);
    let c = m.mem.stack_alloc(operand::SIZE as usize);
    let v = m.mem.i32(d + state::VARS);

    m.mem.set_i32(v + vars::LOOP_TAG, loop_tag as i32);
    m.mem.set_i32(v + vars::TEST_TAG, test_tag as i32);
    m.mem.set_i8(v + vars::TESTING, 0);

    vinitloc_new(m, d, a, var)?;
    vinitloc_new(m, d, c, step)?;
    vinitloc_new(m, d, b, bound)?;

    vadd(m, d, a, c)?;
    vcompare(m, d, a, b)?;

    reset_field(m, var)?;
    reset_field(m, bound)?;
    reset_field(m, step)?;

    let neg = vnegative(m, d, c)?;
    m.mem.stack_release(mark);
    let ce = m.mem.i8(v + vars::COMPARED_EQUAL);
    if neg != 0 {
        return Ok(if ce == -1 { 0 } else { 2 });
    }

    Ok(if ce == 1 { 0 } else { 2 })
}

/// C: `src/delta/delta.c`, `savetok`.
pub fn savetok(m: &mut Machine, d: Ref, loc: Ref) -> R<i32> {
    let v = m.mem.i32(d + state::VARS);

    // `((int32_t *)p)[3 + scan_field] & -4`
    let link = |m: &Machine, p: Ref| -> i32 {
        let f = m.mem.u8(v + vars::SCAN_FIELD) as i32;
        m.mem.i32(p.wrapping_add((3 + f) * 4)) & -4
    };

    let sp = m.mem.i32(v + vars::SCAN_PTR);
    let mut t = link(m, sp);
    if t == 0 {
        reset_field(m, loc)?;
        return Ok(1);
    }

    let mut w = EVV_WALK_MAX;

    while t != 0 && (m.mem.i32(t) & 2) != 0 {
        EVV_WALKED(m, d, &mut w)?;
        t = link(m, t);
        if t == 0 {
            reset_field(m, loc)?;
            return Ok(1);
        }
    }

    let mark = m.mem.stack_mark();
    let dst = m.mem.stack_alloc(operand::SIZE as usize);
    let src = m.mem.stack_alloc(operand::SIZE as usize);
    vinitloc_new(m, d, dst, loc)?;

    let kind = m.mem.u8(v + vars::SCAN_FIELD) as i16;
    let ptr = TFLDS(m, t)?;
    set_operand(m, src, ptr, kind);

    if vars_testing(m, d) {
        vpush_var(m, d, dst)?;
    }

    vassign(m, d, dst, src)?;
    reset_field(m, loc)?;
    m.mem.stack_release(mark);
    Ok(0)
}

/// C: `src/delta/delta.c`, `chk_itok`.
pub fn chk_itok(m: &mut Machine, s: Ref) -> R<i32> {
    let mut s = s;
    let is_digit = |c: i8| (b'0' as i8..=b'9' as i8).contains(&c);
    let c = m.mem.i8(s);
    if c != b'-' as i8 && c != b'+' as i8 && !is_digit(c) {
        return Ok(0);
    }

    loop {
        s = s.wrapping_add(1);
        let c = m.mem.i8(s);
        if c == 0 {
            return Ok(1);
        }
        if !is_digit(c) {
            return Ok(0);
        }
    }
}

fn intoni(f0: i16, x: i16, y: i16) -> i16 {
    let f0 = f0 as i32;
    let r: i32 = if x == 0 {
        f0
    } else {
        let p = x as i32 * y as i32;
        let mut n = if p >= 0x7f { 0x7f } else { p };

        if n < 0 {
            n = 0;
        } else {
            n = if p >= 0x7f { 0x7f } else { p };
        }

        let mut r = (delta_ExpTable[n as i16 as usize] as i32).wrapping_mul(f0) >> 14;
        if r > 0x7fff {
            r = 0x7fff;
        }
        r
    };
    r as i16
}

/// C: `src/delta/delta.c`, `calcIntoni`.
pub fn calcIntoni(m: &mut Machine, d: Ref, base: Ref, a: Ref, b: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let f0 = m.mem.i16(base + dloc::FIELD);
    let x = m.mem.i16(a + dloc::FIELD);
    let y = m.mem.i16(b + dloc::FIELD);

    m.mem.set_i16(out + dloc::FIELD, intoni(f0, x, y));
    Ok(0)
}

fn pwind(v: i16, a: i16, b: i16) -> (i16, i16) {
    let mut n: i32 = if v > 9 { 9 } else { v as i32 };
    if n < 1 {
        n = 1;
    } else {
        n = if v > 9 { 9 } else { v as i32 };
    }

    let v = n as i16;

    let a = ((a as i32 * delta_PwindModTable[v as usize] as i32) >> 7) as i16;

    let b = if v >= 5 { ((b as i32 * (0x69 - v as i32)) / 0x64) as i16 } else { ((b as i32 * (v as i32 + 0x5f)) / 0x64) as i16 };
    (a, b)
}

/// C: `src/delta/delta.c`, `modulate_pwindi`.
pub fn modulate_pwindi(m: &mut Machine, d: Ref, in_: Ref, a: Ref, b: Ref) -> R<i32> {
    let _ = d;
    let v = m.mem.i16(in_ + dloc::FIELD);
    let av = m.mem.i16(a + dloc::FIELD);
    let bv = m.mem.i16(b + dloc::FIELD);
    let (na, nb) = pwind(v, av, bv);
    m.mem.set_i16(a + dloc::FIELD, na);
    m.mem.set_i16(b + dloc::FIELD, nb);
    Ok(0)
}

/// C: `src/delta/delta.c`, `getDeltaCcodeParm`.
pub fn getDeltaCcodeParm(m: &mut Machine, src: Ref, dst: Ref, want: i16) -> R<()> {
    let kind = m.mem.i16(src + dloc::KIND);
    if kind == DK_SHORT2 {
        let f = m.mem.i16(src + dloc::FIELD);
        if want == DK_SHORT2 {
            m.mem.set_i16(dst, f);
        } else if want == DK_LONG {
            m.mem.set_i32(dst, f as i32);
        }
        return Ok(());
    }

    if kind == DK_LONG {
        let x = m.mem.i32(src + dloc::VALUE);
        if want == DK_SHORT2 {
            m.mem.set_i16(dst, x as i16);
        } else if want == DK_LONG {
            m.mem.set_i32(dst, x);
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `setDeltaCcodeReturnValue`.
pub fn setDeltaCcodeReturnValue(m: &mut Machine, src: Ref, from: i16, dst: Ref) -> R<()> {
    let kind = m.mem.i16(dst + dloc::KIND);
    if kind == DK_SHORT2 {
        if from == DK_SHORT2 || from == DK_LONG {
            let x = m.mem.i16(src);
            m.mem.set_i16(dst + dloc::FIELD, x);
        }
        return Ok(());
    }

    if kind == DK_LONG {
        if from == DK_SHORT2 {
            let x = m.mem.i16(src) as i32;
            m.mem.set_i32(dst + dloc::VALUE, x);
        } else if from == DK_LONG {
            let x = m.mem.i32(src);
            m.mem.set_i32(dst + dloc::VALUE, x);
        }
    }
    Ok(())
}

/// C: `src/delta/delta.c`, `setDeltaReturnCode`.
pub fn setDeltaReturnCode(m: &mut Machine, d: Ref, code: u8) -> R<()> {
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_u8(v + vars::RETURN_CODE, code);
    Ok(())
}

/// C: `src/delta/delta.c`, `modulo`.
pub fn modulo(m: &mut Machine, d: Ref, a: Ref, b: Ref, out: Ref) -> R<i32> {
    let _ = d;
    let mark = m.mem.stack_mark();
    let px = m.mem.stack_alloc(4);
    let py = m.mem.stack_alloc(4);
    let pr = m.mem.stack_alloc(4);

    getDeltaCcodeParm(m, a, px, DK_LONG)?;
    getDeltaCcodeParm(m, b, py, DK_LONG)?;
    let x = m.mem.i32(px);
    let y = m.mem.i32(py);
    let Some(r) = x.checked_rem(y) else {
        return Err(m.fault("modulo: division by nought"));
    };
    m.mem.set_i32(pr, r);
    setDeltaCcodeReturnValue(m, pr, DK_LONG, out)?;
    m.mem.stack_release(mark);
    Ok(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn eti2wpm_clamps_to_the_table() {
        assert_eq!(eti2wpm(-5), delta_ETI2WPM_Table[0]);
        assert_eq!(eti2wpm(0), 71);
        assert_eq!(eti2wpm(0xfa), delta_ETI2WPM_Table[0xfa]);
        assert_eq!(eti2wpm(0xfb), delta_ETI2WPM_Table[0xfa]);
        assert_eq!(eti2wpm(i16::MAX), delta_ETI2WPM_Table[0xfa]);
    }

    #[test]
    fn midline_and_speed_clamp() {
        assert_eq!(midline(-1), delta_MidlineVals[0]);
        assert_eq!(midline(0x65), delta_MidlineVals[0x64]);
        assert_eq!(speed_factor(-3), delta_SpeedTable[0] as i32);
        assert_eq!(speed_factor(500), delta_SpeedTable[0x96] as i32);
    }

    fn mix(h: &mut u32, x: i32) {
        *h = (*h ^ x as u32).wrapping_mul(16_777_619);
    }

    #[test]
    fn calc_helpers_match_the_c_bodies() {
        let start = 2_166_136_261u32;
        let mut h = start;
        for v in i16::MIN..=i16::MAX {
            mix(&mut h, eti2wpm(v) as i32);
        }
        assert_eq!(h, 2_425_000_604);

        let mut h = start;
        for v in i16::MIN..=i16::MAX {
            mix(&mut h, midline(v) as i32);
        }
        assert_eq!(h, 356_096_684);

        let mut h = start;
        for v in i16::MIN..=i16::MAX {
            mix(&mut h, speed_factor(v));
        }
        assert_eq!(h, 811_311_150);

        let mut h = start;
        for v in (-32768i32..=32767).step_by(257) {
            for x in (-300i32..=300).step_by(7) {
                for y in (-300i32..=300).step_by(11) {
                    mix(&mut h, intoni(v as i16, x as i16, y as i16) as i32);
                }
            }
        }
        assert_eq!(h, 125_316_627);

        let mut h = start;
        for v in -20i32..=20 {
            for x in (-32768i32..=32767).step_by(37) {
                let y = 32767 - x;
                let (a, b) = pwind(v as i16, x as i16, y as i16);
                mix(&mut h, a as i32);
                mix(&mut h, b as i32);
            }
        }
        assert_eq!(h, 118_562_538);
    }

    #[test]
    fn chk_itok_follows_the_original() {
        let mut m = Machine::new();
        for (text, want) in [(&b"123"[..], 1), (b"-12", 1), (b"+", 1), (b"-", 1), (b"1a", 0), (b"a1", 0), (b"", 0), (b"--1", 0)] {
            let s = m.lit(text);
            assert_eq!(chk_itok(&mut m, s).unwrap(), want, "{text:?}");
        }
    }
}
