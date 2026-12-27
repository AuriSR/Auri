//! Translated from `src/eci/bridge/eci_logio.c`.

use std::io::{Read, Write};

use crate::bridge::dynabuf::{
    dynaBufAddChar, dynaBufAddString, dynaBufAtEnd, dynaBufContents, dynaBufCurrentChar, dynaBufDelete, dynaBufLength, dynaBufMoveAbs,
    dynaBufMoveRel, dynaBufNew, dynaBufReset,
};
use crate::bridge::layout::{in_file, log_io, logical_file, out_elem, out_file, physical_file};
use crate::delta::layout::state;
use crate::delta::libc::{strcmp, strcpy, strncpy};
use crate::machine::{Machine, R};
use crate::mem::Ref;

const LF_CLOSED: i32 = 0;
const LF_INPUT: i32 = 1;
const LF_OUTPUT: i32 = 2;

/// `LOGIO(d)`
fn logio(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::LOGIO)
}

/// `LF(d, n)`: `&LOGIO(d)->files[(int)(int8_t)(n)]`
fn lf_at(m: &Machine, d: Ref, n: i32) -> Ref {
    let files = m.mem.i32(logio(m, d) + log_io::FILES);
    files.wrapping_add(logical_file::SIZE.wrapping_mul(n as i8 as i32))
}

/// `LOGIO(d)->report(d, tag, fmt, ...)`
fn report(m: &mut Machine, d: Ref, tag: &[u8], fmt: &[u8], extra: &[i32]) -> R<()> {
    let h = m.mem.i32(logio(m, d) + log_io::REPORT);
    let t = m.lit(tag);
    let f = m.lit(fmt);
    let mut args = vec![d, t, f];
    args.extend_from_slice(extra);
    m.call_handle(h, &args)?;
    Ok(())
}

fn call_method(m: &mut Machine, p: Ref, method: i32, args: &[i32]) -> R<i32> {
    let h = m.mem.i32(p + method);
    m.call_handle(h, args)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalIOSetErrorCallback`.
pub fn logicalIOSetErrorCallback(m: &mut Machine, d: Ref, fn_: Ref) -> R<i32> {
    let g = logio(m, d);
    if g == 0 || m.mem.i32(g + log_io::ERROR_CB) != 0 {
        return Ok(0);
    }
    m.mem.set_i32(g + log_io::ERROR_CB, fn_);
    Ok(1)
}

/// C: `eci_logio.c`, `addSpace` (static).
fn addSpace(m: &mut Machine, b: Ref) -> R<()> {
    let was = dynaBufMoveRel(m, b, 0)?;
    let back = dynaBufMoveRel(m, b, -1)?;

    if dynaBufCurrentChar(m, b, 0)? == b' ' as i8 {
        if was != back {
            dynaBufMoveRel(m, b, 1)?;
        }
        return Ok(());
    }
    if was != back {
        dynaBufMoveRel(m, b, 1)?;
    }
    dynaBufAddChar(m, b, b' ' as i8, 0)?;
    Ok(())
}

/// C: `eci_logio.c`, `addNLspace` (static).
#[allow(dead_code)]
fn addNLspace(m: &mut Machine, b: Ref) -> R<i32> {
    let was = dynaBufMoveRel(m, b, -1)?;

    if dynaBufCurrentChar(m, b, 0)? != b'\n' as i8 {
        dynaBufMoveRel(m, b, 1)?;
        return Ok(0);
    }
    let back = dynaBufMoveRel(m, b, -1)?;
    if dynaBufCurrentChar(m, b, 0)? == b' ' as i8 {
        if was != back {
            dynaBufMoveRel(m, b, 1)?;
        }
        return Ok(1);
    }
    if was != back {
        dynaBufMoveRel(m, b, 1)?;
    }
    dynaBufAddChar(m, b, b' ' as i8, 0)?;
    dynaBufAddChar(m, b, b'\n' as i8, 0)?;
    Ok(1)
}

/// C: `eci_logio.c`, `diskFileOpen` (static).
fn diskFileOpen(m: &mut Machine, d: Ref, p: Ref, mode: i32) -> R<i32> {
    m.mem.set_i32(p + physical_file::D, d);
    if m.mem.i32(p + physical_file::HANDLE) == 0 {
        let _ = mode;
        return Err(m.fault("a file: diskFileOpen"));
    }
    Ok((m.mem.i32(p + physical_file::HANDLE) != 0) as i32)
}

/// C: `eci_logio.c`, `diskFileRead` (static).
fn diskFileRead(m: &mut Machine, p: Ref, b: Ref, prompt: Ref) -> R<i32> {
    let _ = (b, prompt);
    if m.mem.i32(p + physical_file::HANDLE) == 0 {
        return Ok(0);
    }
    Err(m.fault("a file: diskFileRead"))
}

/// C: `eci_logio.c`, `diskFileWrite` (static).
fn diskFileWrite(m: &mut Machine, p: Ref, s: Ref, flush: i32) -> R<i32> {
    let _ = flush;
    if m.mem.i32(p + physical_file::HANDLE) == 0 || s == 0 {
        return Ok(0);
    }
    Err(m.fault("a file: diskFileWrite"))
}

/// C: `eci_logio.c`, `diskFileEof` (static).
fn diskFileEof(m: &mut Machine, p: Ref) -> R<i32> {
    let d = m.mem.i32(p + physical_file::D);
    if checkInterrupt(m, d)? != 0 {
        setInterrupt(m, d, 0)?;
        return Ok(1);
    }
    if m.mem.i32(p + physical_file::HANDLE) != 0 {
        return Err(m.fault("a file: diskFileEof"));
    }
    Ok(1)
}

/// C: `eci_logio.c`, `diskFileClose` (static).
fn diskFileClose(m: &mut Machine, p: Ref) -> R<i32> {
    if m.mem.i32(p + physical_file::HANDLE) != 0 {
        return Err(m.fault("a file: diskFileClose"));
    }
    Ok(1)
}

/// C: `eci_logio.c`, `dynaBufFileOpen` (static).
fn dynaBufFileOpen(m: &mut Machine, d: Ref, p: Ref, mode: i32) -> R<i32> {
    m.mem.set_i32(p + physical_file::D, d);
    let h = m.mem.i32(p + physical_file::HANDLE);
    if h != 0 {
        if mode == 0 {
            dynaBufMoveAbs(m, h, 0)?;
        } else if mode == 1 {
            dynaBufReset(m, h)?;
        } else if mode == 2 {
            dynaBufMoveAbs(m, h, -1)?;
        }
    }
    Ok((m.mem.i32(p + physical_file::HANDLE) != 0) as i32)
}

/// C: `eci_logio.c`, `dynaBufFileRead` (static).
fn dynaBufFileRead(m: &mut Machine, p: Ref, b: Ref, prompt: Ref) -> R<i32> {
    let _ = prompt;
    if m.mem.i32(p + physical_file::HANDLE) == 0 {
        return Ok(0);
    }
    loop {
        let h = m.mem.i32(p + physical_file::HANDLE);
        let c = dynaBufCurrentChar(m, h, 1)?;

        if c == 0 || c == b'\n' as i8 {
            break;
        }
        if dynaBufAddChar(m, b, c, 0)? == 0 {
            return Ok(0);
        }
    }
    addSpace(m, b)?;
    dynaBufAddChar(m, b, b'\n' as i8, 0)
}

/// C: `eci_logio.c`, `dynaBufFileWrite` (static).
fn dynaBufFileWrite(m: &mut Machine, p: Ref, s: Ref, flush: i32) -> R<i32> {
    let _ = flush;
    let h = m.mem.i32(p + physical_file::HANDLE);
    if h == 0 {
        return Ok(0);
    }
    Ok(if dynaBufAddString(m, h, s, 0)? != 0 { 1 } else { 0 })
}

/// C: `eci_logio.c`, `dynaBufFileEof` (static).
fn dynaBufFileEof(m: &mut Machine, p: Ref) -> R<i32> {
    let h = m.mem.i32(p + physical_file::HANDLE);
    if h == 0 {
        return Ok(1);
    }
    Ok(if dynaBufAtEnd(m, h)? != 0 { 1 } else { 0 })
}

/// C: `eci_logio.c`, `dynaBufFileClose` (static).
fn dynaBufFileClose(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(1)
}

/// C: `eci_logio.c`, `stdTermFileOpen` (static).
fn stdTermFileOpen(m: &mut Machine, d: Ref, p: Ref, _mode: i32) -> R<i32> {
    m.mem.set_i32(p + physical_file::D, d);
    Ok(1)
}

/// C: `eci_logio.c`, `stdTermFileRead` (static).
fn stdTermFileRead(m: &mut Machine, _p: Ref, b: Ref, prompt: Ref) -> R<i32> {
    if prompt != 0 {
        let text = m.mem.cstr(prompt).to_vec();
        let _ = std::io::stdout().write_all(&text);
    }
    loop {
        let mut one = [0u8; 1];
        let c: i32 = match std::io::stdin().read(&mut one) {
            Ok(1) => one[0] as i32,
            _ => -1,
        };

        if c == -1 || c == b'\n' as i32 {
            break;
        }
        if dynaBufAddChar(m, b, c as i8, 0)? == 0 {
            return Ok(0);
        }
    }
    addSpace(m, b)?;
    dynaBufAddChar(m, b, b'\n' as i8, 0)
}

/// C: `eci_logio.c`, `stdTermFileWrite` (static).
fn stdTermFileWrite(m: &mut Machine, _p: Ref, s: Ref, flush: i32) -> R<i32> {
    if s == 0 {
        return Ok(0);
    }
    let text = m.mem.cstr(s).to_vec();
    let mut out = std::io::stdout();
    if out.write_all(&text).is_err() {
        return Ok(0);
    }
    if flush == 0 {
        return Ok(1);
    }
    Ok(out.flush().is_ok() as i32)
}

/// C: `eci_logio.c`, `stdTermFileEof` (static).
fn stdTermFileEof(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(0)
}

/// C: `eci_logio.c`, `stdTermFileClose` (static).
fn stdTermFileClose(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(1)
}

/// C: `eci_logio.c`, `stdErrorFileOpen` (static).
fn stdErrorFileOpen(m: &mut Machine, d: Ref, p: Ref, _mode: i32) -> R<i32> {
    m.mem.set_i32(p + physical_file::D, d);
    Ok(1)
}

/// C: `eci_logio.c`, `stdErrorFileRead` (static).
fn stdErrorFileRead(_m: &mut Machine, _p: Ref, _b: Ref, _prompt: Ref) -> R<i32> {
    Ok(1)
}

/// C: `eci_logio.c`, `stdErrorFileWrite` (static).
fn stdErrorFileWrite(m: &mut Machine, _p: Ref, s: Ref, _flush: i32) -> R<i32> {
    if s == 0 {
        return Ok(0);
    }
    let text = String::from_utf8_lossy(m.mem.cstr(s)).into_owned();
    m.note(text);
    Ok(1)
}

/// C: `eci_logio.c`, `stdErrorFileEof` (static).
fn stdErrorFileEof(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(0)
}

/// C: `eci_logio.c`, `stdErrorFileClose` (static).
fn stdErrorFileClose(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(1)
}

/// C: `eci_logio.c`, `nullFileOpen` (static).
fn nullFileOpen(m: &mut Machine, d: Ref, p: Ref, _mode: i32) -> R<i32> {
    m.mem.set_i32(p + physical_file::D, d);
    Ok(1)
}

/// C: `eci_logio.c`, `nullFileRead` (static).
fn nullFileRead(m: &mut Machine, _p: Ref, b: Ref, _prompt: Ref) -> R<i32> {
    dynaBufAddChar(m, b, b'\n' as i8, 0)?;
    Ok(1)
}

/// C: `eci_logio.c`, `nullFileWrite` (static).
fn nullFileWrite(_m: &mut Machine, _p: Ref, _s: Ref, _flush: i32) -> R<i32> {
    Ok(1)
}

/// C: `eci_logio.c`, `nullFileEof` (static).
fn nullFileEof(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(0)
}

/// C: `eci_logio.c`, `nullFileClose` (static).
fn nullFileClose(_m: &mut Machine, _p: Ref) -> R<i32> {
    Ok(1)
}

fn h_diskFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    diskFileOpen(m, a[0], a[1], a[2])
}
fn h_diskFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    diskFileRead(m, a[0], a[1], a[2])
}
fn h_diskFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    diskFileWrite(m, a[0], a[1], a[2])
}
fn h_diskFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    diskFileEof(m, a[0])
}
fn h_diskFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    diskFileClose(m, a[0])
}
fn h_dynaBufFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    dynaBufFileOpen(m, a[0], a[1], a[2])
}
fn h_dynaBufFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    dynaBufFileRead(m, a[0], a[1], a[2])
}
fn h_dynaBufFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    dynaBufFileWrite(m, a[0], a[1], a[2])
}
fn h_dynaBufFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    dynaBufFileEof(m, a[0])
}
fn h_dynaBufFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    dynaBufFileClose(m, a[0])
}
fn h_stdTermFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdTermFileOpen(m, a[0], a[1], a[2])
}
fn h_stdTermFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdTermFileRead(m, a[0], a[1], a[2])
}
fn h_stdTermFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdTermFileWrite(m, a[0], a[1], a[2])
}
fn h_stdTermFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdTermFileEof(m, a[0])
}
fn h_stdTermFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdTermFileClose(m, a[0])
}
fn h_stdErrorFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdErrorFileOpen(m, a[0], a[1], a[2])
}
fn h_stdErrorFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdErrorFileRead(m, a[0], a[1], a[2])
}
fn h_stdErrorFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdErrorFileWrite(m, a[0], a[1], a[2])
}
fn h_stdErrorFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdErrorFileEof(m, a[0])
}
fn h_stdErrorFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    stdErrorFileClose(m, a[0])
}
fn h_nullFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    nullFileOpen(m, a[0], a[1], a[2])
}
fn h_nullFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    nullFileRead(m, a[0], a[1], a[2])
}
fn h_nullFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    nullFileWrite(m, a[0], a[1], a[2])
}
fn h_nullFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    nullFileEof(m, a[0])
}
fn h_nullFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    nullFileClose(m, a[0])
}

/// C: `eci_logio.c`, `setClass` (static).
fn setClass(m: &mut Machine, p: Ref, open: Ref, read: Ref, write: Ref, eof: Ref, close: Ref) {
    m.mem.set_i32(p + physical_file::D, 0);
    m.mem.set_i32(p + physical_file::NAME, 0);
    m.mem.set_i32(p + physical_file::HANDLE, 0);
    m.mem.set_i32(p + physical_file::OPEN, open);
    m.mem.set_i32(p + physical_file::READ, read);
    m.mem.set_i32(p + physical_file::WRITE, write);
    m.mem.set_i32(p + physical_file::EOF, eof);
    m.mem.set_i32(p + physical_file::CLOSE, close);
}

/// C: `src/eci/bridge/eci_logio.c`, `logio_new`.
pub fn logio_new(m: &mut Machine, d: Ref) -> R<i32> {
    if d == 0 {
        return Ok(0);
    }
    let g = m.mem.alloc(log_io::SIZE as usize);
    m.mem.set_i32(d + state::LOGIO, g);
    if g == 0 {
        return Ok(-2);
    }
    m.mem.fill(g, 0, log_io::SIZE as usize);
    m.mem.set_i8(g + log_io::PGMOUT, -1);
    m.mem.set_i8(g + log_io::CMDOUT, -1);
    m.mem.set_i8(g + log_io::PRMOUT, -1);
    m.mem.set_i8(g + log_io::PROMPT, -1);
    m.mem.set_i8(g + log_io::CMDIN, -1);
    m.mem.set_i8(g + log_io::PGMIN, -1);

    let (o, r, w, e, c) = (
        m.handle_of(h_diskFileOpen),
        m.handle_of(h_diskFileRead),
        m.handle_of(h_diskFileWrite),
        m.handle_of(h_diskFileEof),
        m.handle_of(h_diskFileClose),
    );
    setClass(m, g + log_io::DISK, o, r, w, e, c);
    let (o, r, w, e, c) = (
        m.handle_of(h_dynaBufFileOpen),
        m.handle_of(h_dynaBufFileRead),
        m.handle_of(h_dynaBufFileWrite),
        m.handle_of(h_dynaBufFileEof),
        m.handle_of(h_dynaBufFileClose),
    );
    setClass(m, g + log_io::DYNA, o, r, w, e, c);
    let (o, r, w, e, c) = (
        m.handle_of(h_stdTermFileOpen),
        m.handle_of(h_stdTermFileRead),
        m.handle_of(h_stdTermFileWrite),
        m.handle_of(h_stdTermFileEof),
        m.handle_of(h_stdTermFileClose),
    );
    setClass(m, g + log_io::TERM, o, r, w, e, c);
    let (o, r, w, e, c) = (
        m.handle_of(h_nullFileOpen),
        m.handle_of(h_nullFileRead),
        m.handle_of(h_nullFileWrite),
        m.handle_of(h_nullFileEof),
        m.handle_of(h_nullFileClose),
    );
    setClass(m, g + log_io::NONE, o, r, w, e, c);
    let (o, r, w, e, c) = (
        m.handle_of(h_stdErrorFileOpen),
        m.handle_of(h_stdErrorFileRead),
        m.handle_of(h_stdErrorFileWrite),
        m.handle_of(h_stdErrorFileEof),
        m.handle_of(h_stdErrorFileClose),
    );
    setClass(m, g + log_io::ERR, o, r, w, e, c);
    Ok(0)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalNullClass`.
pub fn logicalNullClass(m: &mut Machine, d: Ref) -> R<Ref> {
    Ok(logio(m, d) + log_io::NONE)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalStandardStream`.
pub fn logicalStandardStream(m: &mut Machine, d: Ref, which: i32) -> R<i32> {
    let g = logio(m, d);
    let at = match which {
        0 => log_io::PGMIN,
        1 => log_io::CMDIN,
        2 => log_io::PROMPT,
        3 => log_io::PRMOUT,
        4 => log_io::CMDOUT,
        _ => log_io::PGMOUT,
    };
    Ok(m.mem.i8(g + at) as i32)
}

/// C: `src/eci/bridge/eci_logio.c`, `logio_delete`.
pub fn logio_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 || logio(m, d) == 0 {
        return Ok(());
    }
    let g = logio(m, d);
    m.mem.fill(g, 0, log_io::SIZE as usize);
    m.mem.free(g);
    m.mem.set_i32(d + state::LOGIO, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_logio.c`, `checkInterrupt`.
pub fn checkInterrupt(m: &mut Machine, d: Ref) -> R<i32> {
    if m.host.cancel.load(std::sync::atomic::Ordering::Relaxed) {
        return Ok(1);
    }
    Ok(m.mem.i32(logio(m, d) + log_io::INTERRUPT))
}

/// C: `src/eci/bridge/eci_logio.c`, `setInterrupt`.
pub fn setInterrupt(m: &mut Machine, d: Ref, v: i32) -> R<()> {
    let g = logio(m, d);
    m.mem.set_i32(g + log_io::INTERRUPT, v);
    Ok(())
}

/// C: `src/eci/bridge/eci_logio.c`, `vffind_lf`.
pub fn vffind_lf(m: &mut Machine, d: Ref, name: Ref) -> R<i8> {
    if name == 0 || m.mem.i8(name) == 0 {
        return Ok(-1);
    }
    let mut i: i8 = 0;
    while (i as i32) < (m.mem.i32(logio(m, d) + log_io::ROOM) as i8 as i32) {
        let f = lf_at(m, d, i as i32);
        if strcmp(m, f + logical_file::NAME, name)? == 0 {
            return Ok(i);
        }
        i = i.wrapping_add(1);
    }
    Ok(-1)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileName`.
pub fn logicalFileName(m: &mut Machine, d: Ref, lf: i32) -> R<Ref> {
    let room = m.mem.i32(logio(m, d) + log_io::ROOM) as i8 as i32;
    if (lf as i8 as i32) < 0 || (lf as i8 as i32) > room {
        return Ok(0);
    }
    Ok(lf_at(m, d, lf))
}

/// C: `src/eci/bridge/eci_logio.c`, `addLogicalFile`.
pub fn addLogicalFile(m: &mut Machine, d: Ref, name: Ref) -> R<i8> {
    if name == 0 {
        return Ok(-1);
    }
    if vffind_lf(m, d, name)? != -1 {
        report(m, d, b"LFILE", b"%s is already defined", &[name])?;
        return Ok(-1);
    }
    let mut i: i8 = 0;
    while m.mem.i8(lf_at(m, d, i as i32) + logical_file::NAME) != 0 {
        i = i.wrapping_add(1);
    }
    if (i as i32) >= (m.mem.i32(logio(m, d) + log_io::ROOM) as i8 as i32) {
        report(m, d, b"LOGIO", b"There are too many interactive logical files", &[])?;
        return Ok(-1);
    }

    let f = lf_at(m, d, i as i32);
    strncpy(m, f + logical_file::NAME, name, logical_file::NAME_LEN as u32)?;
    m.mem.set_i32(f + logical_file::STATE, LF_CLOSED);
    m.mem.set_i32(f + logical_file::IN_CUR, 0);
    m.mem.set_i32(f + logical_file::IN_HEAD, 0);
    m.mem.set_i32(f + logical_file::OUT_HEAD, 0);
    let line = m.mem.i32(f + logical_file::LINE);
    if line != 0 {
        dynaBufReset(m, line)?;
    } else {
        let b = dynaBufNew(m, 0)?;
        m.mem.set_i32(f + logical_file::LINE, b);
    }
    if m.mem.i32(f + logical_file::LINE) == 0 {
        m.mem.set_i8(f + logical_file::NAME, 0);
        return Ok(-1);
    }
    Ok(i)
}

/// C: `src/eci/bridge/eci_logio.c`, `vfdef_lf`.
pub fn vfdef_lf(m: &mut Machine, d: Ref, name: Ref) -> R<i8> {
    addLogicalFile(m, d, name)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalIOInit`.
pub fn logicalIOInit(m: &mut Machine, d: Ref, room: i32, report: Ref) -> R<i32> {
    let g = logio(m, d);

    m.mem.set_i32(g + log_io::REPORT, report);
    m.mem.set_i32(g + log_io::ROOM, room);
    let files = m.mem.calloc(room as u32 as usize, logical_file::SIZE as usize);
    m.mem.set_i32(g + log_io::FILES, files);
    if files == 0 {
        return Ok(0);
    }

    let pairs: [(&[u8], i32); 6] = [
        (b"pgmin", log_io::PGMIN),
        (b"pgmout", log_io::PGMOUT),
        (b"cmdin", log_io::CMDIN),
        (b"cmdout", log_io::CMDOUT),
        (b"prompt", log_io::PROMPT),
        (b"prmout", log_io::PRMOUT),
    ];
    for (name, at) in pairs {
        let n = m.lit(name);
        let lf = addLogicalFile(m, d, n)?;
        m.mem.set_i8(g + at, lf);
        if m.mem.i8(g + at) == -1 {
            return Ok(0);
        }
    }
    let prmout = m.mem.i8(g + log_io::PRMOUT) as i32;
    m.mem.set_i32(g + log_io::BUILTIN, prmout + 1);
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `builtInLogicalFiles`.
pub fn builtInLogicalFiles(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(m.mem.i32(logio(m, d) + log_io::BUILTIN))
}

/// C: `eci_logio.c`, `findLastInputFile` (static).
fn findLastInputFile(m: &mut Machine, d: Ref, lf: i32) -> R<Ref> {
    let mut p = m.mem.i32(lf_at(m, d, lf) + logical_file::IN_HEAD);
    while m.mem.i32(p + in_file::NEXT) != 0 {
        p = m.mem.i32(p + in_file::NEXT);
    }
    Ok(p)
}

/// C: `eci_logio.c`, `findInputFile` (static).
fn findInputFile(m: &mut Machine, d: Ref, name: Ref, lf: i32) -> R<Ref> {
    if name == 0 {
        return Ok(0);
    }
    let mut p = m.mem.i32(lf_at(m, d, lf) + logical_file::IN_HEAD);
    while p != 0 {
        let pn = m.mem.i32(p + in_file::NAME);
        if strcmp(m, pn, name)? == 0 {
            return Ok(p);
        }
        p = m.mem.i32(p + in_file::NEXT);
    }
    Ok(0)
}

/// C: `eci_logio.c`, `allocateInputFile` (static).
fn allocateInputFile(m: &mut Machine, name: Ref, cls: Ref, handle: Ref) -> R<Ref> {
    if name == 0 || cls == 0 {
        return Ok(0);
    }
    let p = m.mem.alloc(in_file::SIZE as usize);
    if p == 0 {
        return Ok(0);
    }
    let len = m.mem.strlen(name);
    let pn = m.mem.alloc(len + 1);
    m.mem.set_i32(p + in_file::NAME, pn);
    if pn == 0 {
        m.mem.free(p);
        return Ok(0);
    }
    strcpy(m, pn, name)?;
    m.mem.copy(p + in_file::F, cls, physical_file::SIZE as usize);
    m.mem.set_i32(p + in_file::F + physical_file::NAME, pn);
    m.mem.set_i32(p + in_file::F + physical_file::HANDLE, handle);
    m.mem.set_i32(p + in_file::NEXT, 0);
    Ok(p)
}

/// C: `eci_logio.c`, `openInputFile` (static).
fn openInputFile(m: &mut Machine, d: Ref, p: Ref, lf: i32) -> R<i32> {
    let pf = p + in_file::F;
    if call_method(m, pf, physical_file::OPEN, &[d, pf, 0])? == 0 {
        return Ok(0);
    }
    let f = lf_at(m, d, lf);
    m.mem.set_i32(f + logical_file::IN_CUR, p);
    Ok(1)
}

/// C: `eci_logio.c`, `closeInputFile` (static).
fn closeInputFile(m: &mut Machine, p: Ref) -> R<()> {
    let pf = p + in_file::F;
    call_method(m, pf, physical_file::CLOSE, &[pf])?;
    Ok(())
}

/// C: `eci_logio.c`, `closeAllInputFiles` (static).
fn closeAllInputFiles(m: &mut Machine, d: Ref, lf: i32) -> R<()> {
    let mut p = m.mem.i32(lf_at(m, d, lf) + logical_file::IN_HEAD);
    while p != 0 {
        closeInputFile(m, p)?;
        p = m.mem.i32(p + in_file::NEXT);
    }
    Ok(())
}

/// C: `eci_logio.c`, `assignInputFile` (static).
fn assignInputFile(m: &mut Machine, d: Ref, name: Ref, lf: i32, cls: Ref, handle: Ref) -> R<i32> {
    if name == 0 {
        return Ok(0);
    }
    let p = allocateInputFile(m, name, cls, handle)?;
    if p == 0 {
        return Ok(0);
    }

    let f = lf_at(m, d, lf);
    if m.mem.i32(f + logical_file::IN_HEAD) == 0 {
        m.mem.set_i32(f + logical_file::IN_HEAD, p);
    } else {
        let last = findLastInputFile(m, d, lf)?;
        m.mem.set_i32(last + in_file::NEXT, p);
    }

    if m.mem.i32(f + logical_file::STATE) == LF_INPUT && m.mem.i32(f + logical_file::IN_CUR) == 0 && openInputFile(m, d, p, lf)? == 0 {
        report(m, d, b"LFILE ASSIGN", b"Can't open assigned input file %s", &[name])?;
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_gets`.
pub fn vf_gets(m: &mut Machine, d: Ref, lf: i32, prompt: Ref) -> R<i32> {
    let f = lf_at(m, d, lf);

    if m.mem.i32(f + logical_file::STATE) != LF_INPUT {
        report(m, d, b"LOGIO", b"Logical file %s is not open for input", &[f])?;
        return Ok(0);
    }
    if m.mem.i32(f + logical_file::IN_HEAD) == 0 {
        report(m, d, b"LOGIO", b"No input files are assigned to logical file %s", &[f])?;
        return Ok(0);
    }
    let mut p = m.mem.i32(f + logical_file::IN_CUR);
    if p == 0 {
        report(m, d, b"LOGIO", b"No input file is open for logical file %s", &[f])?;
        return Ok(0);
    }

    let line = m.mem.i32(f + logical_file::LINE);
    dynaBufReset(m, line)?;
    loop {
        let pf = p + in_file::F;
        if call_method(m, pf, physical_file::EOF, &[pf])? != 0 {
            if m.mem.i32(p + in_file::NEXT) == 0 {
                return Ok(0);
            }
            closeInputFile(m, p)?;
            let next = m.mem.i32(p + in_file::NEXT);
            m.mem.set_i32(f + logical_file::IN_CUR, next);
            p = m.mem.i32(f + logical_file::IN_CUR);
            if openInputFile(m, d, p, lf)? == 0 {
                return Ok(0);
            }
        } else {
            let line = m.mem.i32(f + logical_file::LINE);
            if call_method(m, pf, physical_file::READ, &[pf, line, prompt])? == 0 {
                return Ok(0);
            }
        }
        let line = m.mem.i32(f + logical_file::LINE);
        if dynaBufLength(m, line)? != 0 {
            break;
        }
    }

    let line = m.mem.i32(f + logical_file::LINE);
    let s = dynaBufContents(m, line)?;
    if vf_puts(m, d, lf, s, 1)? == 0 {
        report(m, d, b"LOGIO", b"Can't echo input to file %s", &[f])?;
        return Ok(0);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_getc`.
pub fn vf_getc(m: &mut Machine, d: Ref, lf: i32) -> R<i32> {
    let f = lf_at(m, d, lf);

    let line = m.mem.i32(f + logical_file::LINE);
    if dynaBufAtEnd(m, line)? != 0 {
        let empty = m.lit(b"");
        if vf_gets(m, d, lf, empty)? != 1 {
            return Ok(-1);
        }
        let line = m.mem.i32(lf_at(m, d, lf) + logical_file::LINE);
        dynaBufMoveAbs(m, line, 0)?;
    }
    let line = m.mem.i32(lf_at(m, d, lf) + logical_file::LINE);
    Ok(dynaBufCurrentChar(m, line, 1)? as i32)
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_ungetc`.
pub fn vf_ungetc(m: &mut Machine, d: Ref, lf: i32) -> R<i32> {
    let b = m.mem.i32(lf_at(m, d, lf) + logical_file::LINE);

    if dynaBufMoveRel(m, b, 0)? > 0 {
        dynaBufMoveRel(m, b, -1)?;
        return Ok(1);
    }
    Ok(0)
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_clrbuf`.
pub fn vf_clrbuf(m: &mut Machine, d: Ref, lf: i32) -> R<()> {
    let line = m.mem.i32(lf_at(m, d, lf) + logical_file::LINE);
    dynaBufReset(m, line)?;
    Ok(())
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileInputBuffer`.
pub fn logicalFileInputBuffer(m: &mut Machine, d: Ref, lf: i32) -> R<Ref> {
    Ok(m.mem.i32(lf_at(m, d, lf) + logical_file::LINE))
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_eof`.
pub fn vf_eof(m: &mut Machine, d: Ref, lf: i32) -> R<i32> {
    let f = lf_at(m, d, lf);

    if m.mem.i32(f + logical_file::STATE) != LF_INPUT {
        return Ok(0);
    }
    let cur = m.mem.i32(f + logical_file::IN_CUR);
    if cur != 0 {
        let pf = cur + in_file::F;
        if call_method(m, pf, physical_file::EOF, &[pf])? == 0 {
            return Ok(0);
        }
    }
    Ok(1)
}

/// C: `eci_logio.c`, `findOutputFile` (static).
fn findOutputFile(m: &mut Machine, d: Ref, name: Ref) -> R<Ref> {
    let mut p = m.mem.i32(logio(m, d) + log_io::OUT_FILES);
    while p != 0 {
        let pn = m.mem.i32(p + out_file::NAME);
        if strcmp(m, pn, name)? == 0 {
            return Ok(p);
        }
        p = m.mem.i32(p + out_file::NEXT);
    }
    Ok(0)
}

/// C: `eci_logio.c`, `allocateOutputFile` (static).
fn allocateOutputFile(m: &mut Machine, name: Ref, cls: Ref, handle: Ref) -> R<Ref> {
    if name == 0 || cls == 0 {
        return Ok(0);
    }
    let p = m.mem.alloc(out_file::SIZE as usize);
    if p == 0 {
        return Ok(0);
    }
    let len = m.mem.strlen(name);
    let pn = m.mem.alloc(len + 1);
    m.mem.set_i32(p + out_file::NAME, pn);
    if pn == 0 {
        m.mem.free(p);
        return Ok(0);
    }
    strcpy(m, pn, name)?;
    m.mem.set_i32(p + out_file::OPENED, 0);
    m.mem.set_i32(p + OUT_FILE_PAD_08, 0);
    m.mem.copy(p + out_file::F, cls, physical_file::SIZE as usize);
    m.mem.set_i32(p + out_file::F + physical_file::NAME, pn);
    m.mem.set_i32(p + out_file::F + physical_file::HANDLE, handle);
    m.mem.set_i32(p + out_file::NEXT, 0);
    Ok(p)
}

/// `OutFile.pad_08`
const OUT_FILE_PAD_08: i32 = 0x08;

/// C: `eci_logio.c`, `findOutputElement` (static).
fn findOutputElement(m: &mut Machine, d: Ref, lf: i32, file: Ref) -> R<Ref> {
    let mut e = m.mem.i32(lf_at(m, d, lf) + logical_file::OUT_HEAD);
    while e != 0 {
        if m.mem.i32(e + out_elem::FILE) == file {
            return Ok(e);
        }
        e = m.mem.i32(e + out_elem::NEXT);
    }
    Ok(0)
}

/// C: `eci_logio.c`, `addOutputElement` (static).
fn addOutputElement(m: &mut Machine, d: Ref, lf: i32, file: Ref, flush: i32) -> R<i32> {
    let e = m.mem.alloc(out_elem::SIZE as usize);
    let f = lf_at(m, d, lf);

    if e == 0 {
        return Ok(0);
    }
    m.mem.set_i32(e + out_elem::FLUSH, flush);
    m.mem.set_i32(e + out_elem::FILE, file);
    let head = m.mem.i32(f + logical_file::OUT_HEAD);
    m.mem.set_i32(e + out_elem::NEXT, head);
    m.mem.set_i32(f + logical_file::OUT_HEAD, e);
    Ok(1)
}

/// C: `eci_logio.c`, `openOutputFile` (static).
fn openOutputFile(m: &mut Machine, d: Ref, p: Ref, mode: i32) -> R<i32> {
    let pf = p + out_file::F;
    let how = if mode != 0 { 2 } else { 1 };
    if call_method(m, pf, physical_file::OPEN, &[d, pf, how])? == 0 {
        return Ok(0);
    }
    m.mem.set_i32(p + out_file::OPENED, 1);
    Ok(1)
}

/// C: `eci_logio.c`, `closeOutputElement` (static).
fn closeOutputElement(m: &mut Machine, e: Ref) -> R<()> {
    let file = m.mem.i32(e + out_elem::FILE);
    if file != 0 {
        let pf = file + out_file::F;
        call_method(m, pf, physical_file::CLOSE, &[pf])?;
    }
    Ok(())
}

/// C: `eci_logio.c`, `closeAllOutputElements` (static).
fn closeAllOutputElements(m: &mut Machine, d: Ref, lf: i32) -> R<()> {
    let mut e = m.mem.i32(lf_at(m, d, lf) + logical_file::OUT_HEAD);
    while e != 0 {
        closeOutputElement(m, e)?;
        e = m.mem.i32(e + out_elem::NEXT);
    }
    Ok(())
}

/// C: `eci_logio.c`, `assignOutputFile` (static).
fn assignOutputFile(m: &mut Machine, d: Ref, name: Ref, lf: i32, cls: Ref, handle: Ref, append: i32) -> R<i32> {
    let mut p = findOutputFile(m, d, name)?;

    if p == 0 {
        p = allocateOutputFile(m, name, cls, handle)?;
        if p == 0 {
            return Ok(0);
        }
        let g = logio(m, d);
        let head = m.mem.i32(g + log_io::OUT_FILES);
        m.mem.set_i32(p + out_file::NEXT, head);
        m.mem.set_i32(g + log_io::OUT_FILES, p);
    } else if findOutputElement(m, d, lf, p)? != 0 {
        return Ok(1);
    }

    if addOutputElement(m, d, lf, p, append)? == 0 {
        return Ok(0);
    }
    if m.mem.i32(lf_at(m, d, lf) + logical_file::STATE) == LF_CLOSED {
        return Ok(1);
    }
    openOutputFile(m, d, p, append)
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_puts`.
pub fn vf_puts(m: &mut Machine, d: Ref, lf: i32, s: Ref, flush: i32) -> R<i32> {
    let f = lf_at(m, d, lf);

    if m.mem.i32(f + logical_file::STATE) == LF_CLOSED && m.mem.i32(f + logical_file::COMPLAINED) == 0 {
        report(m, d, b"LOGIO", b"Logical file %s is not open for output", &[f])?;
        m.mem.set_i32(f + logical_file::COMPLAINED, 1);
        return Ok(0);
    }
    let mut e = m.mem.i32(f + logical_file::OUT_HEAD);
    while e != 0 {
        let p = m.mem.i32(e + out_elem::FILE);

        if p != 0 {
            let pf = p + out_file::F;
            if call_method(m, pf, physical_file::WRITE, &[pf, s, flush])? == 0 {
                return Ok(0);
            }
        }
        e = m.mem.i32(e + out_elem::NEXT);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileAddPhysical`.
pub fn logicalFileAddPhysical(m: &mut Machine, d: Ref, lf: i32, name: Ref, cls: Ref, handle: Ref, mode: i32) -> R<i32> {
    if mode == 0 {
        return assignInputFile(m, d, name, lf, cls, handle);
    }
    assignOutputFile(m, d, name, lf, cls, handle, (mode != 1) as i32)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileFindPhysical`.
pub fn logicalFileFindPhysical(m: &mut Machine, d: Ref, lf: i32, name: Ref, input: i32, current: i32) -> R<i32> {
    if name == 0 || m.mem.i8(name) == 0 {
        return Ok(0);
    }
    if input != 0 {
        let p = findInputFile(m, d, name, lf)?;

        if current != 0 {
            let cur = m.mem.i32(lf_at(m, d, lf) + logical_file::IN_CUR);
            return Ok((p == cur) as i32);
        }
        Ok((p != 0) as i32)
    } else {
        let p = findOutputFile(m, d, name)?;

        Ok((p != 0 && findOutputElement(m, d, lf, p)? != 0) as i32)
    }
}

/// C: `eci_logio.c`, `fileExists` (static).
fn fileExists(m: &mut Machine, f: Ref) -> R<i32> {
    let name = String::from_utf8_lossy(m.mem.cstr(f + logical_file::NAME)).into_owned();
    Ok(std::fs::File::open(name).is_ok() as i32)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileOpen`.
pub fn logicalFileOpen(m: &mut Machine, d: Ref, what: Ref, mode: i32) -> R<i32> {
    let name = what;
    let mut lf = vffind_lf(m, d, name)?;

    if lf == -1 {
        lf = addLogicalFile(m, d, name)?;
        if lf == -1 {
            return Ok(0);
        }
    }
    let lf32 = lf as i32;
    let f = lf_at(m, d, lf32);
    m.mem.set_i32(f + logical_file::COMPLAINED, 0);

    let st = m.mem.i32(f + logical_file::STATE);
    if st != LF_CLOSED {
        if st == LF_OUTPUT && mode == 0 {
            let n = logicalFileName(m, d, lf32)?;
            report(m, d, b"LFILE OPEN", b"The file %s is currently opened for output", &[n])?;
            return Ok(0);
        }
        if st == LF_INPUT && mode == 1 {
            let n = logicalFileName(m, d, lf32)?;
            report(m, d, b"LFILE OPEN", b"The file %s is currently opened for input", &[n])?;
            return Ok(0);
        }
        return Ok(1);
    }

    if mode > 0 && mode <= 2 {
        if m.mem.i32(f + logical_file::OUT_HEAD) == 0 {
            let disk = logio(m, d) + log_io::DISK;
            if assignOutputFile(m, d, f + logical_file::NAME, lf32, disk, 0, (mode != 1) as i32)? == 0 {
                report(m, d, b"LFILE OPEN", b"Can't open logical file %s with no output file", &[f, f])?;
                return Ok(0);
            }
        }
    } else if mode == 0 {
        if m.mem.i32(f + logical_file::IN_HEAD) == 0 {
            if fileExists(m, f)? == 0 {
                report(m, d, b"LFILE OPEN", b"Opening file %s with no input file", &[f])?;
                return Ok(0);
            }
            let disk = logio(m, d) + log_io::DISK;
            if assignInputFile(m, d, f + logical_file::NAME, lf32, disk, 0)? == 0 {
                return Ok(0);
            }
        }
    }

    if mode == 0 {
        let head = m.mem.i32(f + logical_file::IN_HEAD);
        if openInputFile(m, d, head, lf32)? == 0 {
            return Ok(0);
        }
    }
    let mut e = m.mem.i32(f + logical_file::OUT_HEAD);
    while e != 0 {
        let file = m.mem.i32(e + out_elem::FILE);
        let how = if mode == 2 { 1 } else { m.mem.i32(e + out_elem::FLUSH) };
        if openOutputFile(m, d, file, how)? == 0 {
            return Ok(0);
        }
        e = m.mem.i32(e + out_elem::NEXT);
    }

    if mode == 0 {
        m.mem.set_i32(f + logical_file::STATE, LF_INPUT);
        let line = m.mem.i32(f + logical_file::LINE);
        dynaBufReset(m, line)?;
    } else {
        m.mem.set_i32(f + logical_file::STATE, LF_OUTPUT);
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `vfclose_lf`.
pub fn vfclose_lf(m: &mut Machine, d: Ref, lf: i32) -> R<()> {
    closeAllOutputElements(m, d, lf)?;
    closeAllInputFiles(m, d, lf)?;
    let f = lf_at(m, d, lf);
    m.mem.set_i32(f + logical_file::STATE, LF_CLOSED);
    m.mem.set_i32(f + logical_file::IN_CUR, 0);
    Ok(())
}

/// C: `src/eci/bridge/eci_logio.c`, `vf_printf`.
pub fn vf_printf(_m: &mut Machine, _d: Ref, _lf: i32, _flush: i32, _fmt: Ref, _va: &[i32]) -> R<i32> {
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `vfstat`.
pub fn vfstat(_m: &mut Machine, _d: Ref, _lf: i32) -> R<()> {
    Ok(())
}

/// C: `src/eci/bridge/eci_logio.c`, `vfstatall`.
pub fn vfstatall(_m: &mut Machine, _d: Ref) -> R<()> {
    Ok(())
}

/// C: `src/eci/bridge/eci_logio.c`, `vfundef_lf`.
pub fn vfundef_lf(m: &mut Machine, d: Ref, name: Ref) -> R<i32> {
    let lf = vffind_lf(m, d, name)?;

    if lf == -1 {
        return Ok(0);
    }
    logicalFileRemoveAllPhysical(m, d, lf as i32, 1)?;
    logicalFileRemoveAllPhysical(m, d, lf as i32, 0)?;
    let f = lf_at(m, d, lf as i32);
    m.mem.set_i8(f + logical_file::NAME, 0);
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileRemovePhysical`.
pub fn logicalFileRemovePhysical(m: &mut Machine, d: Ref, lf: i32, name: Ref, input: i32) -> R<i32> {
    let f = lf_at(m, d, lf);

    if input != 0 {
        let mut link = f + logical_file::IN_HEAD;

        while m.mem.i32(link) != 0 {
            let p = m.mem.i32(link);

            let pn = m.mem.i32(p + in_file::NAME);
            if strcmp(m, pn, name)? == 0 {
                if m.mem.i32(f + logical_file::IN_CUR) == p {
                    let next = m.mem.i32(p + in_file::NEXT);
                    m.mem.set_i32(f + logical_file::IN_CUR, next);
                }
                let next = m.mem.i32(p + in_file::NEXT);
                m.mem.set_i32(link, next);
                closeInputFile(m, p)?;
                let pn = m.mem.i32(p + in_file::NAME);
                m.mem.free(pn);
                m.mem.free(p);
                return Ok(1);
            }
            link = p + in_file::NEXT;
        }
        Ok(0)
    } else {
        let mut link = f + logical_file::OUT_HEAD;

        while m.mem.i32(link) != 0 {
            let e = m.mem.i32(link);

            let file = m.mem.i32(e + out_elem::FILE);
            if file != 0 {
                let fname = m.mem.i32(file + out_file::NAME);
                if strcmp(m, fname, name)? == 0 {
                    let next = m.mem.i32(e + out_elem::NEXT);
                    m.mem.set_i32(link, next);
                    closeOutputElement(m, e)?;
                    m.mem.free(e);
                    return Ok(1);
                }
            }
            link = e + out_elem::NEXT;
        }
        Ok(0)
    }
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalFileRemoveAllPhysical`.
pub fn logicalFileRemoveAllPhysical(m: &mut Machine, d: Ref, lf: i32, input: i32) -> R<i32> {
    let f = lf_at(m, d, lf);

    if input != 0 {
        while m.mem.i32(f + logical_file::IN_HEAD) != 0 {
            let p = m.mem.i32(f + logical_file::IN_HEAD);

            let next = m.mem.i32(p + in_file::NEXT);
            m.mem.set_i32(f + logical_file::IN_HEAD, next);
            closeInputFile(m, p)?;
            let pn = m.mem.i32(p + in_file::NAME);
            m.mem.free(pn);
            m.mem.free(p);
        }
        m.mem.set_i32(f + logical_file::IN_CUR, 0);
    } else {
        while m.mem.i32(f + logical_file::OUT_HEAD) != 0 {
            let e = m.mem.i32(f + logical_file::OUT_HEAD);

            let next = m.mem.i32(e + out_elem::NEXT);
            m.mem.set_i32(f + logical_file::OUT_HEAD, next);
            closeOutputElement(m, e)?;
            m.mem.free(e);
        }
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_logio.c`, `logicalIOCleanup`.
pub fn logicalIOCleanup(m: &mut Machine, d: Ref) -> R<()> {
    let g = logio(m, d);

    if g == 0 || m.mem.i32(g + log_io::FILES) == 0 {
        return Ok(());
    }
    let mut i: i32 = 0;
    while i < m.mem.i32(g + log_io::ROOM) {
        logicalFileRemoveAllPhysical(m, d, i, 1)?;
        logicalFileRemoveAllPhysical(m, d, i, 0)?;
        let fi = m.mem.i32(g + log_io::FILES).wrapping_add(logical_file::SIZE.wrapping_mul(i));
        let line = m.mem.i32(fi + logical_file::LINE);
        if line != 0 {
            dynaBufDelete(m, line)?;
            m.mem.set_i32(fi + logical_file::LINE, 0);
        }
        i += 1;
    }
    while m.mem.i32(g + log_io::OUT_FILES) != 0 {
        let p = m.mem.i32(g + log_io::OUT_FILES);

        let next = m.mem.i32(p + out_file::NEXT);
        m.mem.set_i32(g + log_io::OUT_FILES, next);
        let pn = m.mem.i32(p + out_file::NAME);
        m.mem.free(pn);
        m.mem.free(p);
    }
    let files = m.mem.i32(g + log_io::FILES);
    m.mem.free(files);
    m.mem.set_i32(g + log_io::FILES, 0);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn setup() -> (Machine, Ref) {
        let mut m = Machine::new();
        let d = m.mem.alloc(0x200);
        assert_eq!(logio_new(&mut m, d).unwrap(), 0);
        (m, d)
    }

    #[test]
    fn logio_new_sets_streams_and_classes() {
        let (mut m, d) = setup();
        for which in 0..6 {
            assert_eq!(logicalStandardStream(&mut m, d, which).unwrap(), -1);
        }
        let none = logicalNullClass(&mut m, d).unwrap();
        assert_eq!(none, logio(&m, d) + log_io::NONE);
        let p = m.mem.alloc(physical_file::SIZE as usize);
        m.mem.copy(p, none, physical_file::SIZE as usize);
        assert_eq!(call_method(&mut m, p, physical_file::OPEN, &[d, p, 0]).unwrap(), 1);
        assert_eq!(m.mem.i32(p + physical_file::D), d);
        assert_eq!(call_method(&mut m, p, physical_file::EOF, &[p]).unwrap(), 0);
        assert_eq!(call_method(&mut m, p, physical_file::CLOSE, &[p]).unwrap(), 1);
    }

    #[test]
    fn interrupt_and_error_callback() {
        let (mut m, d) = setup();
        assert_eq!(checkInterrupt(&mut m, d).unwrap(), 0);
        setInterrupt(&mut m, d, 3).unwrap();
        assert_eq!(checkInterrupt(&mut m, d).unwrap(), 3);
        assert_eq!(logicalIOSetErrorCallback(&mut m, d, 0x1234).unwrap(), 1);
        assert_eq!(logicalIOSetErrorCallback(&mut m, d, 0x5678).unwrap(), 0);
        assert_eq!(m.mem.i32(logio(&m, d) + log_io::ERROR_CB), 0x1234);
    }

    #[test]
    fn disk_eof_takes_interrupt() {
        let (mut m, d) = setup();
        let p = m.mem.alloc(physical_file::SIZE as usize);
        m.mem.set_i32(p + physical_file::D, d);
        setInterrupt(&mut m, d, 1).unwrap();
        assert_eq!(diskFileEof(&mut m, p).unwrap(), 1);
        assert_eq!(checkInterrupt(&mut m, d).unwrap(), 0);
        assert_eq!(diskFileEof(&mut m, p).unwrap(), 1);
    }

    #[test]
    fn find_and_name_without_files() {
        let (mut m, d) = setup();
        let n = m.lit(b"pgmin");
        assert_eq!(vffind_lf(&mut m, d, n).unwrap(), -1);
        let empty = m.lit(b"");
        assert_eq!(vffind_lf(&mut m, d, empty).unwrap(), -1);
        assert_eq!(vffind_lf(&mut m, d, 0).unwrap(), -1);
        assert_eq!(logicalFileName(&mut m, d, -1).unwrap(), 0);
        assert_eq!(builtInLogicalFiles(&mut m, d).unwrap(), 0);
    }

    #[test]
    fn logio_delete_clears_field() {
        let (mut m, d) = setup();
        logio_delete(&mut m, d).unwrap();
        assert_eq!(m.mem.i32(d + state::LOGIO), 0);
        logio_delete(&mut m, d).unwrap();
        logio_delete(&mut m, 0).unwrap();
    }

    #[test]
    fn printf_and_stat_are_empty() {
        let (mut m, d) = setup();
        assert_eq!(vf_printf(&mut m, d, 0, 0, 0, &[1, 2]).unwrap(), 1);
        vfstat(&mut m, d, 0).unwrap();
        vfstatall(&mut m, d).unwrap();
    }
}
