//! Translated from `src/eci/bridge/eci_link.c`.

use crate::bridge::layout::{eci_link, physical_file};
use crate::bridge::*;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// C: `src/eci/bridge/eci_link.c`, `eciLinkNew`.
pub fn eciLinkNew(m: &mut Machine) -> R<Ref> {
    let l = m.mem.alloc(eci_link::SIZE as usize);

    if l == 0 {
        return Ok(0);
    }
    let input = dynaBufNew(m, 0)?;
    m.mem.set_i32(l + eci_link::IN, input);
    if m.mem.i32(l + eci_link::IN) == 0 {
        m.mem.free(l);
        return Ok(0);
    }
    let output = dynaBufNew(m, 0)?;
    m.mem.set_i32(l + eci_link::OUT, output);
    if m.mem.i32(l + eci_link::OUT) == 0 {
        let input = m.mem.i32(l + eci_link::IN);
        dynaBufDelete(m, input)?;
        m.mem.free(l);
        return Ok(0);
    }
    Ok(l)
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkDelete`.
pub fn eciLinkDelete(m: &mut Machine, l: Ref) -> R<Ref> {
    let input = m.mem.i32(l + eci_link::IN);
    dynaBufDelete(m, input)?;
    let output = m.mem.i32(l + eci_link::OUT);
    dynaBufDelete(m, output)?;
    m.mem.free(l);
    Ok(0)
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkDataFromECI`.
pub fn eciLinkDataFromECI(m: &mut Machine, l: Ref, text: Ref) -> R<i32> {
    if l == 0 {
        return Ok(1);
    }
    if text == 0 {
        return Ok(1);
    }
    let input = m.mem.i32(l + eci_link::IN);
    dynaBufReset(m, input)?;
    let input = m.mem.i32(l + eci_link::IN);
    if dynaBufAddString(m, input, text, 0)? == 0 {
        return Ok(0);
    }
    let input = m.mem.i32(l + eci_link::IN);
    dynaBufMoveAbs(m, input, 0)?;
    Ok(1)
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkDataToECI`.
pub fn eciLinkDataToECI(m: &mut Machine, l: Ref, out: Ref, max: i32, n: Ref) -> R<i32> {
    if l == 0 || m.mem.i32(l + eci_link::OUT) == 0 {
        return Ok(0);
    }
    let output = m.mem.i32(l + eci_link::OUT);
    let len = dynaBufLength(m, output)? as i32;
    m.mem.set_i32(n, len);
    if m.mem.i32(n) > max {
        m.mem.set_i32(n, max);
    }
    let output = m.mem.i32(l + eci_link::OUT);
    let count = m.mem.i32(n) as u32;
    dynaBufExtract(m, output, 0, out, count)?;
    let output = m.mem.i32(l + eci_link::OUT);
    dynaBufMoveAbs(m, output, 0)?;
    let output = m.mem.i32(l + eci_link::OUT);
    let count = m.mem.i32(n) as u32;
    dynaBufDeleteChars(m, output, count)?;
    Ok(1)
}

/// C: `src/eci/bridge/eci_link.c`, `addSpace`.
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

/// C: `src/eci/bridge/eci_link.c`, `eciLinkFileOpen` (static).
fn eciLinkFileOpen(m: &mut Machine, d: Ref, p: Ref, mode: i32) -> R<i32> {
    let l = m.mem.i32(p + physical_file::HANDLE);

    m.mem.set_i32(p + physical_file::D, d);
    if l != 0 {
        if mode == 0 {
            let input = m.mem.i32(l + eci_link::IN);
            dynaBufReset(m, input)?;
        } else if mode > 0 && mode <= 2 {
            let output = m.mem.i32(l + eci_link::OUT);
            dynaBufReset(m, output)?;
        }
    }
    Ok((l != 0) as i32)
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkFileRead` (static).
fn eciLinkFileRead(m: &mut Machine, p: Ref, b: Ref, prompt: Ref) -> R<i32> {
    let l = m.mem.i32(p + physical_file::HANDLE);
    let mut c: i8;

    let _ = prompt;
    if l == 0 {
        return Ok(0);
    }
    let input = m.mem.i32(l + eci_link::IN);
    if dynaBufCurrentChar(m, input, 0)? == 0 {
        return Ok(0);
    }

    loop {
        let input = m.mem.i32(l + eci_link::IN);
        c = dynaBufCurrentChar(m, input, 1)?;
        if c == b'\n' as i8 || c == 0 {
            break;
        }
        if dynaBufAddChar(m, b, c, 0)? == 0 {
            return Ok(0);
        }
    }

    addSpace(m, b)?;
    if dynaBufAddChar(m, b, b'\n' as i8, 0)? == 0 {
        return Ok(0);
    }

    let input = m.mem.i32(l + eci_link::IN);
    if c == 0 {
        dynaBufReset(m, input)?;
    } else {
        let taken = dynaBufMoveRel(m, input, 0)?;

        dynaBufMoveAbs(m, input, 0)?;
        dynaBufDeleteChars(m, input, taken)?;
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkFileWrite` (static).
fn eciLinkFileWrite(m: &mut Machine, p: Ref, s: Ref, flush: i32) -> R<i32> {
    let _ = flush;
    if m.mem.i8(s) == 0 {
        return Ok(1);
    }
    let l = m.mem.i32(p + physical_file::HANDLE);
    if l == 0 {
        return Ok(0);
    }
    let output = m.mem.i32(l + eci_link::OUT);
    Ok(if dynaBufAddString(m, output, s, 0)? != 0 { 1 } else { 0 })
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkFileEof` (static).
fn eciLinkFileEof(m: &mut Machine, p: Ref) -> R<i32> {
    let l = m.mem.i32(p + physical_file::HANDLE);

    if l == 0 {
        return Ok(1);
    }
    let input = m.mem.i32(l + eci_link::IN);
    Ok((dynaBufCurrentChar(m, input, 0)? == 0) as i32)
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkFileClose` (static).
fn eciLinkFileClose(m: &mut Machine, p: Ref) -> R<i32> {
    let _ = (m, p);
    Ok(1)
}

/// C: `src/eci/bridge/eci_link.c`, `dialogFileOpen` (static).
fn dialogFileOpen(m: &mut Machine, d: Ref, p: Ref, mode: i32) -> R<i32> {
    let _ = mode;
    m.mem.set_i32(p + physical_file::D, d);
    let h = dynaBufNew(m, 0)?;
    m.mem.set_i32(p + physical_file::HANDLE, h);
    Ok((m.mem.i32(p + physical_file::HANDLE) != 0) as i32)
}

/// C: `src/eci/bridge/eci_link.c`, `dialogFileRead` (static).
fn dialogFileRead(m: &mut Machine, p: Ref, b: Ref, prompt: Ref) -> R<i32> {
    let _ = prompt;
    if m.mem.i32(p + physical_file::HANDLE) == 0 {
        return Ok(0);
    }
    dynaBufAddChar(m, b, b'\n' as i8, 0)?;
    Ok(1)
}

/// C: `src/eci/bridge/eci_link.c`, `dialogFileWrite` (static).
fn dialogFileWrite(m: &mut Machine, p: Ref, s: Ref, flush: i32) -> R<i32> {
    let b = m.mem.i32(p + physical_file::HANDLE);

    let _ = flush;
    if b == 0 {
        return Ok(0);
    }
    if dynaBufAddString(m, b, s, 0)? == 0 {
        return Ok(0);
    }
    let len = dynaBufLength(m, b)? as i32;
    if dynaBufChar(m, b, len.wrapping_sub(1))? == b'\n' as i8 {
        dynaBufMoveAbs(m, b, -1)?;
        dynaBufMoveRel(m, b, -1)?;
        dynaBufDeleteChars(m, b, 1)?;
        dynaBufReset(m, b)?;
    }
    Ok(1)
}

/// C: `src/eci/bridge/eci_link.c`, `dialogFileEof` (static).
fn dialogFileEof(m: &mut Machine, p: Ref) -> R<i32> {
    Ok((m.mem.i32(p + physical_file::HANDLE) == 0) as i32)
}

/// C: `src/eci/bridge/eci_link.c`, `dialogFileClose` (static).
fn dialogFileClose(m: &mut Machine, p: Ref) -> R<i32> {
    let _ = (m, p);
    Ok(1)
}

pub fn h_eciLinkFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    eciLinkFileOpen(m, a[0], a[1], a[2])
}

pub fn h_eciLinkFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    eciLinkFileRead(m, a[0], a[1], a[2])
}

pub fn h_eciLinkFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    eciLinkFileWrite(m, a[0], a[1], a[2])
}

pub fn h_eciLinkFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    eciLinkFileEof(m, a[0])
}

pub fn h_eciLinkFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    eciLinkFileClose(m, a[0])
}

pub fn h_dialogFileOpen(m: &mut Machine, a: &[i32]) -> R<i32> {
    dialogFileOpen(m, a[0], a[1], a[2])
}

pub fn h_dialogFileRead(m: &mut Machine, a: &[i32]) -> R<i32> {
    dialogFileRead(m, a[0], a[1], a[2])
}

pub fn h_dialogFileWrite(m: &mut Machine, a: &[i32]) -> R<i32> {
    dialogFileWrite(m, a[0], a[1], a[2])
}

pub fn h_dialogFileEof(m: &mut Machine, a: &[i32]) -> R<i32> {
    dialogFileEof(m, a[0])
}

pub fn h_dialogFileClose(m: &mut Machine, a: &[i32]) -> R<i32> {
    dialogFileClose(m, a[0])
}

/// C: `src/eci/bridge/eci_link.c`, `eciLinkClasses`.
pub fn eciLinkClasses(m: &mut Machine, link: Ref, dialog: Ref) -> R<()> {
    m.mem.set_i32(link + physical_file::D, 0);
    m.mem.set_i32(link + physical_file::NAME, 0);
    m.mem.set_i32(link + physical_file::HANDLE, 0);
    let h = m.handle_of(h_eciLinkFileOpen);
    m.mem.set_i32(link + physical_file::OPEN, h);
    let h = m.handle_of(h_eciLinkFileRead);
    m.mem.set_i32(link + physical_file::READ, h);
    let h = m.handle_of(h_eciLinkFileWrite);
    m.mem.set_i32(link + physical_file::WRITE, h);
    let h = m.handle_of(h_eciLinkFileEof);
    m.mem.set_i32(link + physical_file::EOF, h);
    let h = m.handle_of(h_eciLinkFileClose);
    m.mem.set_i32(link + physical_file::CLOSE, h);

    m.mem.set_i32(dialog + physical_file::D, 0);
    m.mem.set_i32(dialog + physical_file::NAME, 0);
    m.mem.set_i32(dialog + physical_file::HANDLE, 0);
    let h = m.handle_of(h_dialogFileOpen);
    m.mem.set_i32(dialog + physical_file::OPEN, h);
    let h = m.handle_of(h_dialogFileRead);
    m.mem.set_i32(dialog + physical_file::READ, h);
    let h = m.handle_of(h_dialogFileWrite);
    m.mem.set_i32(dialog + physical_file::WRITE, h);
    let h = m.handle_of(h_dialogFileEof);
    m.mem.set_i32(dialog + physical_file::EOF, h);
    let h = m.handle_of(h_dialogFileClose);
    m.mem.set_i32(dialog + physical_file::CLOSE, h);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bridge::layout::dyna_buf;

    fn text(m: &mut Machine, b: Ref) -> Vec<u8> {
        let base = m.mem.i32(b + dyna_buf::BASE);
        m.mem.cstr(base).to_vec()
    }

    #[test]
    fn data_goes_in_and_comes_back_out() {
        let mut m = Machine::new();
        let l = eciLinkNew(&mut m).unwrap();
        assert_ne!(l, 0);
        let t = m.lit(b"hello");
        assert_eq!(eciLinkDataFromECI(&mut m, l, t).unwrap(), 1);
        let input = m.mem.i32(l + eci_link::IN);
        assert_eq!(text(&mut m, input), b"hello");
        assert_eq!(m.mem.u32(input + dyna_buf::AT), 0);
        assert_eq!(eciLinkDataFromECI(&mut m, 0, t).unwrap(), 1);

        let output = m.mem.i32(l + eci_link::OUT);
        let s = m.lit(b"abcdef");
        dynaBufAddString(&mut m, output, s, 0).unwrap();
        let out = m.mem.alloc(16);
        let n = m.mem.alloc(4);
        assert_eq!(eciLinkDataToECI(&mut m, l, out, 4, n).unwrap(), 1);
        assert_eq!(m.mem.i32(n), 4);
        assert_eq!(m.mem.cstr(out), b"abcd");
        assert_eq!(text(&mut m, output), b"ef");
        assert_eq!(eciLinkDelete(&mut m, l).unwrap(), 0);
    }

    #[test]
    fn the_link_class_reads_a_line_at_a_time() {
        let mut m = Machine::new();
        let l = eciLinkNew(&mut m).unwrap();
        let link = m.mem.alloc(physical_file::SIZE as usize);
        let dialog = m.mem.alloc(physical_file::SIZE as usize);
        eciLinkClasses(&mut m, link, dialog).unwrap();
        m.mem.set_i32(link + physical_file::HANDLE, l);

        let t = m.lit(b"one two\nthree");
        eciLinkDataFromECI(&mut m, l, t).unwrap();
        let line = dynaBufNew(&mut m, 0).unwrap();
        let read = m.mem.i32(link + physical_file::READ);
        let eof = m.mem.i32(link + physical_file::EOF);
        assert_eq!(m.call_handle(eof, &[link]).unwrap(), 0);
        assert_eq!(m.call_handle(read, &[link, line, 0]).unwrap(), 1);
        assert_eq!(text(&mut m, line), b"one two \n");
        let input = m.mem.i32(l + eci_link::IN);
        assert_eq!(text(&mut m, input), b"three");

        dynaBufReset(&mut m, line).unwrap();
        assert_eq!(m.call_handle(read, &[link, line, 0]).unwrap(), 1);
        assert_eq!(text(&mut m, line), b"three \n");
        assert_eq!(m.call_handle(eof, &[link]).unwrap(), 1);
        assert_eq!(m.call_handle(read, &[link, line, 0]).unwrap(), 0);

        let write = m.mem.i32(link + physical_file::WRITE);
        let s = m.lit(b"out");
        assert_eq!(m.call_handle(write, &[link, s, 1]).unwrap(), 1);
        let output = m.mem.i32(l + eci_link::OUT);
        assert_eq!(text(&mut m, output), b"out");
    }
}
