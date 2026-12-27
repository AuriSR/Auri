//! Translated from `port_cpprt.c`, `port_ral.c`.

use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `memcpy(dst, src, n)`
pub fn memcpy(m: &mut Machine, dst: Ref, src: Ref, n: u32) -> R<Ref> {
    m.mem.copy(dst, src, n as usize);
    Ok(dst)
}

/// `memmove(dst, src, n)`
pub fn memmove(m: &mut Machine, dst: Ref, src: Ref, n: u32) -> R<Ref> {
    m.mem.copy(dst, src, n as usize);
    Ok(dst)
}

/// `memset(dst, c, n)`
pub fn memset(m: &mut Machine, dst: Ref, c: i32, n: u32) -> R<Ref> {
    m.mem.fill(dst, c as u8, n as usize);
    Ok(dst)
}

/// `memcmp(a, b, n)`
pub fn memcmp(m: &mut Machine, a: Ref, b: Ref, n: u32) -> R<i32> {
    Ok(m.mem.compare(a, b, n as usize))
}

/// `strlen(s)`
pub fn strlen(m: &mut Machine, s: Ref) -> R<u32> {
    Ok(m.mem.strlen(s) as u32)
}

/// `strcmp(a, b)`
pub fn strcmp(m: &mut Machine, a: Ref, b: Ref) -> R<i32> {
    let mut i = 0i32;
    loop {
        let x = m.mem.u8(a.wrapping_add(i));
        let y = m.mem.u8(b.wrapping_add(i));
        if x != y {
            return Ok(if x < y { -1 } else { 1 });
        }
        if x == 0 {
            return Ok(0);
        }
        i = i.wrapping_add(1);
    }
}

/// `strncmp(a, b, n)`
pub fn strncmp(m: &mut Machine, a: Ref, b: Ref, n: u32) -> R<i32> {
    let mut i = 0u32;
    while i < n {
        let x = m.mem.u8(a.wrapping_add(i as i32));
        let y = m.mem.u8(b.wrapping_add(i as i32));
        if x != y {
            return Ok(if x < y { -1 } else { 1 });
        }
        if x == 0 {
            return Ok(0);
        }
        i += 1;
    }
    Ok(0)
}

/// `strcpy(dst, src)`
pub fn strcpy(m: &mut Machine, dst: Ref, src: Ref) -> R<Ref> {
    let len = m.mem.strlen(src);
    m.mem.copy(dst, src, len + 1);
    Ok(dst)
}

/// `strncpy(dst, src, n)`
pub fn strncpy(m: &mut Machine, dst: Ref, src: Ref, n: u32) -> R<Ref> {
    let n = n as usize;
    let len = m.mem.strlen(src).min(n);
    m.mem.copy(dst, src, len);
    if len < n {
        m.mem.fill(dst.wrapping_add(len as i32), 0, n - len);
    }
    Ok(dst)
}

/// `strcat(dst, src)`
pub fn strcat(m: &mut Machine, dst: Ref, src: Ref) -> R<Ref> {
    let at = m.mem.strlen(dst);
    let len = m.mem.strlen(src);
    m.mem.copy(dst.wrapping_add(at as i32), src, len + 1);
    Ok(dst)
}

/// `strchr(s, c)`
pub fn strchr(m: &mut Machine, s: Ref, c: i32) -> R<Ref> {
    let c = c as u8;
    let mut at = s;
    loop {
        let x = m.mem.u8(at);
        if x == c {
            return Ok(at);
        }
        if x == 0 {
            return Ok(0);
        }
        at = at.wrapping_add(1);
    }
}

/// `tolower(c)`
pub fn tolower(c: i32) -> i32 {
    if (0x41..=0x5a).contains(&c) {
        c + 0x20
    } else {
        c
    }
}

/// `toupper(c)`
pub fn toupper(c: i32) -> i32 {
    if (0x61..=0x7a).contains(&c) {
        c - 0x20
    } else {
        c
    }
}

/// `isdigit(c)`
pub fn isdigit(c: i32) -> bool {
    (0x30..=0x39).contains(&c)
}

/// C: `src/port/port_cpprt.c`, `cpp_new`.
pub fn cpp_new(m: &mut Machine, n: u32) -> R<Ref> {
    Ok(m.mem.alloc(if n != 0 { n as usize } else { 1 }))
}

/// C: `src/port/port_cpprt.c`, `cpp_delete`.
pub fn cpp_delete(m: &mut Machine, p: Ref) -> R<()> {
    m.mem.free(p);
    Ok(())
}

/// C: `src/port/port_ral.c`, `icmp`.
fn icmp(m: &Machine, a: Ref, b: Ref, n: i32, limited: bool) -> i32 {
    let mut i = 0i32;
    while !limited || i < n {
        let x = tolower(i32::from(m.mem.u8(a.wrapping_add(i))));
        let y = tolower(i32::from(m.mem.u8(b.wrapping_add(i))));
        if x != y {
            return if x < y { -1 } else { 1 };
        }
        if x == 0 {
            return 0;
        }
        i = i.wrapping_add(1);
    }
    0
}

/// C: `src/port/port_ral.c`, `ralStrIcmp`.
pub fn ralStrIcmp(m: &mut Machine, n: i32, a: Ref, b: Ref) -> R<i32> {
    if a == 0 || b == 0 {
        return Ok(if a == b { 0 } else { 1 });
    }
    Ok(icmp(m, a, b, n, n > 0))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn strings_compare_and_copy_like_c() {
        let mut m = Machine::new();
        let a = m.mem.strdup(b"abc");
        let b = m.mem.strdup(b"abd");
        assert_eq!(strcmp(&mut m, a, b).unwrap(), -1);
        assert_eq!(strcmp(&mut m, b, a).unwrap(), 1);
        assert_eq!(strcmp(&mut m, a, a).unwrap(), 0);
        assert_eq!(strncmp(&mut m, a, b, 2).unwrap(), 0);
        assert_eq!(strlen(&mut m, a).unwrap(), 3);

        let buf = m.mem.alloc(16);
        m.mem.fill(buf, 0xff, 16);
        strncpy(&mut m, buf, a, 6).unwrap();
        assert_eq!(m.mem.slice(buf, 7), b"abc\0\0\0\xff");
        strcpy(&mut m, buf, b).unwrap();
        strcat(&mut m, buf, a).unwrap();
        assert_eq!(m.mem.cstr(buf), b"abdabc");
        assert_eq!(strchr(&mut m, buf, i32::from(b'd')).unwrap(), buf + 2);
        assert_eq!(strchr(&mut m, buf, i32::from(b'z')).unwrap(), 0);
        assert_eq!(strchr(&mut m, buf, 0).unwrap(), buf + 6);
    }

    #[test]
    fn bytes_above_127_compare_unsigned() {
        let mut m = Machine::new();
        let a = m.mem.strdup(b"\xe9");
        let b = m.mem.strdup(b"z");
        assert_eq!(strcmp(&mut m, a, b).unwrap(), 1);
        assert_eq!(memcmp(&mut m, a, b, 1).unwrap(), 1);
    }

    #[test]
    fn memory_calls_answer_the_destination() {
        let mut m = Machine::new();
        let p = m.mem.alloc(8);
        assert_eq!(memset(&mut m, p, 0x1_41, 4).unwrap(), p);
        assert_eq!(m.mem.slice(p, 5), b"AAAA\0");
        assert_eq!(memcpy(&mut m, p + 4, p, 4).unwrap(), p + 4);
        assert_eq!(m.mem.slice(p, 8), b"AAAAAAAA");
        assert_eq!(memmove(&mut m, p + 1, p, 4).unwrap(), p + 1);
    }

    #[test]
    fn caseless_compare_takes_the_length_first() {
        let mut m = Machine::new();
        let a = m.mem.strdup(b"PCM16");
        let b = m.mem.strdup(b"pcm8");
        assert_eq!(ralStrIcmp(&mut m, 3, a, b).unwrap(), 0);
        assert_eq!(ralStrIcmp(&mut m, 0, a, b).unwrap(), -1);
        assert_eq!(ralStrIcmp(&mut m, 0, a, a).unwrap(), 0);
        assert_eq!(ralStrIcmp(&mut m, 0, a, 0).unwrap(), 1);
        assert_eq!(ralStrIcmp(&mut m, 0, 0, 0).unwrap(), 0);
        assert_eq!(tolower(i32::from(b'Q')), i32::from(b'q'));
        assert_eq!(toupper(i32::from(b'q')), i32::from(b'Q'));
        assert!(isdigit(i32::from(b'7')) && !isdigit(i32::from(b'a')));
    }

    #[test]
    fn new_of_nothing_is_still_something() {
        let mut m = Machine::new();
        let p = cpp_new(&mut m, 0).unwrap();
        assert_ne!(p, 0);
        cpp_delete(&mut m, p).unwrap();
        cpp_delete(&mut m, 0).unwrap();
    }
}
