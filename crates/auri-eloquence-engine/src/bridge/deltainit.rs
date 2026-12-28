//! Translated from `src/eci/bridge/eci_deltainit.c`, `src/eci/api/eci_convert.c`.

use crate::bridge::{
    builtInLogicalFiles, dtSetErrorCallback, logicalFileAddPhysical, logicalFileOpen, logicalIOInit, logicalNullClass, logicalStandardStream,
    vdelinit, vdictinit, vdltinit, vfdef_lf, vlinkinit, vmeminit,
};
use crate::delta::layout::{owner, state, vars};
use crate::delta::throwDeltaErrorNow;
use crate::machine::{Machine, R};
use crate::mem::Ref;

const NAMES: i32 = 6;

/// C: `eci_deltainit.c`, `embedErrorCallback` (static).
fn embedErrorCallback(m: &mut Machine, d: Ref) -> R<()> {
    throwDeltaErrorNow(m, d)
}

fn h_embedErrorCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    embedErrorCallback(m, a.first().copied().unwrap_or(0))?;
    Ok(0)
}

/// C: `src/eci/api/eci_convert.c`, `errorIgnore`.
fn h_errorIgnore(_m: &mut Machine, _a: &[i32]) -> R<i32> {
    Ok(0)
}

/// C: `src/eci/bridge/eci_deltainit.c`, `init_new`.
pub fn init_new(m: &mut Machine, d: Ref) -> R<i32> {
    let rc = 0;

    let o = m.mem.alloc(owner::SIZE as usize);

    m.mem.set_i32(d + state::OWNER, o);
    if o == 0 {
        return Ok(-2);
    }
    m.mem.fill(o, 0, owner::SIZE as usize);

    let names = m.mem.alloc((NAMES * 4) as usize);
    m.mem.set_i32(o + owner::NAMES, names);
    if names == 0 {
        return Ok(-2);
    }

    let texts: [&[u8]; 6] = [b"STATEMENT", b"TEST", b"NULL", b"LOOP", b"COMMAND", b""];
    for (i, text) in texts.iter().enumerate() {
        let at = m.lit(text);
        let names = m.mem.i32(o + owner::NAMES);
        m.mem.set_i32(names + 4 * i as i32, at);
    }

    m.mem.set_i32(o + owner::UNKNOWN_04, 3);
    m.mem.set_i32(o + owner::UNKNOWN_10, 2);
    m.mem.set_i8(o + owner::UNKNOWN_1B0, 5);
    m.mem.set_i32(o + owner::UNKNOWN_1DC, 1);
    let empty = m.lit(b"");
    m.mem.set_i32(o + owner::UNKNOWN_1EC, empty);

    Ok(rc)
}

/// C: `src/eci/bridge/eci_deltainit.c`, `init_delete`.
pub fn init_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 {
        return Ok(());
    }

    let o = m.mem.i32(d + state::OWNER);

    let names = m.mem.i32(o + owner::NAMES);
    if names != 0 {
        m.mem.free(names);
        m.mem.set_i32(o + owner::NAMES, 0);
    }

    m.mem.fill(o, 0, owner::SIZE as usize);
    m.mem.free(o);
    m.mem.set_i32(d + state::OWNER, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_deltainit.c`, `vcmdend`.
pub fn vcmdend(m: &mut Machine, d: Ref, code: i32) -> R<()> {
    let _ = d;
    Err(m.fault(format!("vcmdend: exit({code})")))
}

/// C: `src/eci/bridge/eci_deltainit.c`, `vcmdinit`.
pub fn vcmdinit(m: &mut Machine, d: Ref, argc: i32, argv: Ref) -> R<i32> {
    let owner_ = m.mem.i32(d + state::OWNER);

    let _ = (argc, argv);

    let cb = m.handle_of(h_embedErrorCallback);
    if dtSetErrorCallback(m, d, cb)? == 0 {
        return Ok(0);
    }

    m.mem.set_i32(owner_ + owner::UNKNOWN_1D0, 0);
    m.mem.set_i32(owner_ + owner::UNKNOWN_1CC, 0x36b0);

    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::RELINK, 0);
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::CTX_BOTH, 1);
    let nstmts = m.mem.u8(d + state::NSTMTS) as i32;
    let v = m.mem.i32(d + state::VARS);
    m.mem.set_i32(v + vars::FENCE_BASE, nstmts + 6);

    let room = (m.mem.u8(d + state::NLFNAMES) as i32).wrapping_add(m.mem.i32(owner_ + owner::UNKNOWN_1B4));
    let report = m.handle_of(h_errorIgnore);
    if logicalIOInit(m, d, room, report)? == 0 {
        return Ok(0);
    }

    let mut i = builtInLogicalFiles(m, d)?;
    while i < m.mem.u8(d + state::NLFNAMES) as i32 {
        let name = m.mem.i32(m.mem.i32(d + state::LFNAMES) + 4 * i);
        if vfdef_lf(m, d, name)? == -1 {
            return Ok(0);
        }
        i += 1;
    }

    let null = m.lit(b"null");
    for (stream, mode) in [(0, 0), (5, 1), (1, 0), (4, 1), (2, 1)] {
        let lf = logicalStandardStream(m, d, stream)?;
        let cls = logicalNullClass(m, d)?;
        if logicalFileAddPhysical(m, d, lf, null, cls, 0, mode)? == 0 {
            return Ok(0);
        }
    }

    let opens: [(&[u8], i32); 5] = [(b"pgmin", 0), (b"pgmout", 1), (b"cmdin", 0), (b"cmdout", 1), (b"prompt", 1)];
    for (name, mode) in opens {
        let at = m.lit(name);
        if logicalFileOpen(m, d, at, mode)? == 0 {
            return Ok(0);
        }
    }

    if vmeminit(m, d)? == 0 {
        return Ok(0);
    }
    if vdelinit(m, d)? == 0 {
        return Ok(0);
    }
    if vdltinit(m, d, 1)? == 0 {
        return Ok(0);
    }
    if vdictinit(m, d)? == 0 {
        return Ok(0);
    }

    vlinkinit(m, d)?;
    Ok(1)
}
