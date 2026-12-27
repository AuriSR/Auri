//! Translated from `src/eci/bridge/eci_toeci.c`.

use crate::bridge::layout::eloqc;
use crate::bridge::*;
use crate::delta::layout::{state, vars};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `ELOQC(d)`
fn ELOQC(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::ELOQC)
}

/// C: `src/eci/bridge/eci_toeci.c`, `showDialogs` (static).
fn showDialogs() -> i32 {
    0
}

/// C: `src/eci/bridge/eci_toeci.c`, `ecilink_new`.
pub fn ecilink_new(m: &mut Machine, d: Ref) -> R<i32> {
    if d == 0 || ELOQC(m, d) == 0 {
        return Ok(0);
    }
    let e = ELOQC(m, d);
    eciLinkClasses(m, e + eloqc::LINK_CLASS, e + eloqc::DIALOG_CLASS)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_toeci.c`, `ecilink_delete`.
pub fn ecilink_delete(m: &mut Machine, d: Ref) -> R<i32> {
    let _ = (m, d);
    Ok(0)
}

/// C: `src/eci/bridge/eci_toeci.c`, `eloqc_new`.
pub fn eloqc_new(m: &mut Machine, d: Ref) -> R<i32> {
    if d == 0 {
        return Ok(0);
    }
    let e = m.mem.alloc(eloqc::SIZE as usize);
    m.mem.set_i32(d + state::ELOQC, e);
    if ELOQC(m, d) == 0 {
        return Ok(-2);
    }
    let e = ELOQC(m, d);
    m.mem.fill(e, 0, eloqc::SIZE as usize);
    ecilink_new(m, d)?;
    let e = ELOQC(m, d);
    m.mem.set_i8(e + eloqc::UNKNOWN_98, -1);
    Ok(0)
}

/// C: `src/eci/bridge/eci_toeci.c`, `eloqc_delete`.
pub fn eloqc_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 || ELOQC(m, d) == 0 {
        return Ok(());
    }
    ecilink_delete(m, d)?;
    let e = ELOQC(m, d);
    m.mem.fill(e, 0, eloqc::SIZE as usize);
    let e = ELOQC(m, d);
    m.mem.free(e);
    m.mem.set_i32(d + state::ELOQC, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_toeci.c`, `multitask`.
pub fn multitask(m: &mut Machine, d: Ref) -> R<i32> {
    checkInterrupt(m, d)?;
    Ok(0)
}

/// C: `src/eci/bridge/eci_toeci.c`, `callSetEngsynError`.
pub fn callSetEngsynError(m: &mut Machine, d: Ref, what: Ref) -> R<()> {
    let code = m.mem.i16(what + 2) as i32;
    setEngsynError(m, d, code)
}

/// C: `src/eci/bridge/eci_toeci.c`, `addLink` (static).
fn addLink(m: &mut Machine, d: Ref, stream: Ref, name: Ref, link: Ref, mode: i32) -> R<i32> {
    let lf = vffind_lf(m, d, stream)?;

    if lf == -1 {
        return Ok(0);
    }
    let cls = ELOQC(m, d) + eloqc::LINK_CLASS;
    Ok((logicalFileAddPhysical(m, d, lf as i32, name, cls, link, mode)? != 0) as i32)
}

/// C: `src/eci/bridge/eci_toeci.c`, `initializeIO`.
pub fn initializeIO(m: &mut Machine, d: Ref) -> R<i32> {
    let e = ELOQC(m, d);
    let mut ok = 1;

    'mark: {
        if m.mem.i32(e + eloqc::IO_DONE) != 0 {
            break 'mark;
        }

        initDllLink(m)?;

        'after: {
            let mut cls = if showDialogs() != 0 { e + eloqc::DIALOG_CLASS } else { logicalNullClass(m, d)? };
            let cmdout = m.lit(b"cmdout");
            let mut lf = vffind_lf(m, d, cmdout)?;

            if lf == -1 || {
                let name = m.lit(b"Eloquence output");
                logicalFileAddPhysical(m, d, lf as i32, name, cls, 0, 1)? == 0
            } {
                ok = 0;
                break 'after;
            }
            cls = if showDialogs() != 0 { e + eloqc::DIALOG_CLASS } else { logicalNullClass(m, d)? };
            let pgmout = m.lit(b"pgmout");
            lf = vffind_lf(m, d, pgmout)?;
            if lf == -1 || {
                let name = m.lit(b"Eloquence program output");
                logicalFileAddPhysical(m, d, lf as i32, name, cls, 0, 1)? == 0
            } {
                ok = 0;
                break 'after;
            }

            let l = eciLinkNew(m)?;
            m.mem.set_i32(e + eloqc::CONS_LINK, l);
            if m.mem.i32(e + eloqc::CONS_LINK) == 0 {
                return Err(m.fault("initializeIO: eciLinkNew failed"));
            }
            let l = eciLinkNew(m)?;
            m.mem.set_i32(e + eloqc::MAIN_LINK, l);
            if m.mem.i32(e + eloqc::MAIN_LINK) == 0 {
                return Err(m.fault("initializeIO: eciLinkNew failed"));
            }
            let l = eciLinkNew(m)?;
            m.mem.set_i32(e + eloqc::ERROR_LINK, l);
            if m.mem.i32(e + eloqc::ERROR_LINK) == 0 {
                return Err(m.fault("initializeIO: eciLinkNew failed"));
            }
        }

        if ok != 0 {
            let stream = m.lit(b"consprout");
            let name = m.lit(b"Concatenative ECI Output");
            let link = m.mem.i32(e + eloqc::CONS_LINK);
            ok = addLink(m, d, stream, name, link, 1)?;
        }
        if ok != 0 {
            let stream = m.lit(b"wordsin");
            let name = m.lit(b"ECIinput");
            let link = m.mem.i32(e + eloqc::MAIN_LINK);
            ok = addLink(m, d, stream, name, link, 0)?;
        }
        if ok != 0 {
            let stream = m.lit(b"sprout");
            let name = m.lit(b"ECIoutput");
            let link = m.mem.i32(e + eloqc::MAIN_LINK);
            ok = addLink(m, d, stream, name, link, 1)?;
        }
        if ok != 0 {
            let stream = m.lit(b"errorout");
            let name = m.lit(b"ECIoutput");
            let link = m.mem.i32(e + eloqc::ERROR_LINK);
            ok = addLink(m, d, stream, name, link, 1)?;
        }

        if ok != 0 {
            if m.mem.i32(e + eloqc::IO_DONE) == 0 && {
                let wordsin = m.lit(b"wordsin");
                let sprout = m.lit(b"sprout");
                let errorout = m.lit(b"errorout");
                let consprout = m.lit(b"consprout");
                logicalFileOpen(m, d, wordsin, 0)? == 0
                    || logicalFileOpen(m, d, sprout, 1)? == 0
                    || logicalFileOpen(m, d, errorout, 1)? == 0
                    || logicalFileOpen(m, d, consprout, 1)? == 0
            } {
                ok = 0;
                break 'mark;
            }
            let v = m.mem.i32(d + state::VARS);
            if m.mem.i32(v + vars::NSQ_MARKS) != 0 {
                let mut i: i8 = 0;
                while i < 2 {
                    let marks = m.mem.i32(v + vars::NSQ_MARKS);
                    m.mem.set_i8(marks + i as i32, 1);
                    i += 1;
                }
            }
            m.mem.set_i32(v + vars::CTX_BOTH, 0);
            if m.mem.i32(v + vars::UNKNOWN_1170) == 0 {
                ok = 0;
            } else {
                m.mem.set_i32(v + vars::RELINK, 1);
            }
        }
    }

    m.mem.set_i32(e + eloqc::IO_DONE, 1);
    Ok(if ok != 0 { 0 } else { 1 })
}

/// C: `src/eci/bridge/eci_toeci.c`, `closeIO`.
pub fn closeIO(m: &mut Machine, d: Ref) -> R<i32> {
    let e = ELOQC(m, d);

    if m.mem.i32(e + eloqc::MAIN_LINK) != 0 {
        let l = m.mem.i32(e + eloqc::MAIN_LINK);
        let r = eciLinkDelete(m, l)?;
        m.mem.set_i32(e + eloqc::MAIN_LINK, r);
    }
    if m.mem.i32(e + eloqc::CONS_LINK) != 0 {
        let l = m.mem.i32(e + eloqc::CONS_LINK);
        let r = eciLinkDelete(m, l)?;
        m.mem.set_i32(e + eloqc::CONS_LINK, r);
    }
    if m.mem.i32(e + eloqc::ERROR_LINK) != 0 {
        let l = m.mem.i32(e + eloqc::ERROR_LINK);
        let r = eciLinkDelete(m, l)?;
        m.mem.set_i32(e + eloqc::ERROR_LINK, r);
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_toeci.c`, `eciLinkCleanup`.
pub fn eciLinkCleanup(m: &mut Machine, d: Ref) -> R<()> {
    let e = ELOQC(m, d);

    if m.mem.i32(e + eloqc::MAIN_LINK) != 0 {
        let l = m.mem.i32(e + eloqc::MAIN_LINK);
        eciLinkDelete(m, l)?;
        m.mem.set_i32(e + eloqc::MAIN_LINK, 0);
    }
    if m.mem.i32(e + eloqc::CONS_LINK) != 0 {
        let l = m.mem.i32(e + eloqc::CONS_LINK);
        eciLinkDelete(m, l)?;
        m.mem.set_i32(e + eloqc::CONS_LINK, 0);
    }
    if m.mem.i32(e + eloqc::ERROR_LINK) != 0 {
        let l = m.mem.i32(e + eloqc::ERROR_LINK);
        eciLinkDelete(m, l)?;
        m.mem.set_i32(e + eloqc::MAIN_LINK, 0);
    }
    Ok(())
}
