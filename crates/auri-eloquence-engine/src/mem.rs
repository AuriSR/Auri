//! The memory of the machine: one array of bytes, with the 32 bit addresses the rules of the languages were compiled
//! for. Every access is checked; one out of bounds is a panic, which ends the message.

pub type Ref = i32;

const GUARD: usize = 0x1000;
const STACK: usize = 0x10_0000;
const HEAP: usize = GUARD + STACK;
const HEADER: usize = 8;
const ALIGN: usize = 8;
const LIMIT: usize = 0x3000_0000;
const RESERVE: usize = 12 * 1024 * 1024;

#[derive(Debug)]
pub struct Mem {
    bytes: Vec<u8>,
    sp: usize,
    brk: usize,
    free: std::collections::BTreeMap<usize, Vec<usize>>,
}

impl Default for Mem {
    fn default() -> Self {
        Self::new()
    }
}

#[inline]
fn index(at: Ref, len: usize) -> usize {
    let at = at as u32 as usize;
    assert!(at >= GUARD, "an address that is null or not valid: {at:#x} ({len} bytes)");
    at
}

impl Mem {
    pub fn new() -> Self {
        let mut bytes = Vec::with_capacity(RESERVE);
        bytes.resize(HEAP + 0x10_0000, 0);
        Self { bytes, sp: HEAP, brk: HEAP, free: std::collections::BTreeMap::new() }
    }

    /// `*(uint8_t *)at`
    #[inline]
    pub fn u8(&self, at: Ref) -> u8 {
        self.bytes[index(at, 1)]
    }

    /// `*(int8_t *)at`
    #[inline]
    pub fn i8(&self, at: Ref) -> i8 {
        self.u8(at) as i8
    }

    /// `*(uint16_t *)at`
    #[inline]
    pub fn u16(&self, at: Ref) -> u16 {
        let mut b = [0u8; 2];
        let i = index(at, 2);
        b.copy_from_slice(&self.bytes[i..i + 2]);
        u16::from_le_bytes(b)
    }

    /// `*(int16_t *)at`
    #[inline]
    pub fn i16(&self, at: Ref) -> i16 {
        self.u16(at) as i16
    }

    /// `*(uint32_t *)at`
    #[inline]
    pub fn u32(&self, at: Ref) -> u32 {
        self.word(index(at, 4))
    }

    #[inline]
    fn word(&self, i: usize) -> u32 {
        let mut b = [0u8; 4];
        b.copy_from_slice(&self.bytes[i..i + 4]);
        u32::from_le_bytes(b)
    }

    /// `*(int32_t *)at`
    #[inline]
    pub fn i32(&self, at: Ref) -> i32 {
        self.u32(at) as i32
    }

    /// `*(uint8_t *)at = v`
    #[inline]
    pub fn set_u8(&mut self, at: Ref, v: u8) {
        self.bytes[index(at, 1)] = v;
    }

    /// `*(int8_t *)at = v`
    #[inline]
    pub fn set_i8(&mut self, at: Ref, v: i8) {
        self.set_u8(at, v as u8);
    }

    /// `*(uint16_t *)at = v`
    #[inline]
    pub fn set_u16(&mut self, at: Ref, v: u16) {
        let i = index(at, 2);
        self.bytes[i..i + 2].copy_from_slice(&v.to_le_bytes());
    }

    /// `*(int16_t *)at = v`
    #[inline]
    pub fn set_i16(&mut self, at: Ref, v: i16) {
        self.set_u16(at, v as u16);
    }

    /// `*(uint32_t *)at = v`
    #[inline]
    pub fn set_u32(&mut self, at: Ref, v: u32) {
        let i = index(at, 4);
        self.bytes[i..i + 4].copy_from_slice(&v.to_le_bytes());
    }

    /// `*(int32_t *)at = v`
    #[inline]
    pub fn set_i32(&mut self, at: Ref, v: i32) {
        self.set_u32(at, v as u32);
    }

    #[inline]
    pub fn slice(&self, at: Ref, len: usize) -> &[u8] {
        if len == 0 {
            return &[];
        }
        let i = index(at, len);
        &self.bytes[i..i + len]
    }

    #[inline]
    pub fn slice_mut(&mut self, at: Ref, len: usize) -> &mut [u8] {
        if len == 0 {
            return &mut [];
        }
        let i = index(at, len);
        &mut self.bytes[i..i + len]
    }

    pub fn write(&mut self, at: Ref, data: &[u8]) {
        self.slice_mut(at, data.len()).copy_from_slice(data);
    }

    /// `memmove(dst, src, len)`
    pub fn copy(&mut self, dst: Ref, src: Ref, len: usize) {
        if len == 0 {
            return;
        }
        let s = index(src, len);
        let d = index(dst, len);
        assert!(s + len <= self.bytes.len() && d + len <= self.bytes.len(), "a copy out of bounds");
        self.bytes.copy_within(s..s + len, d);
    }

    /// `memset(at, value, len)`
    pub fn fill(&mut self, at: Ref, value: u8, len: usize) {
        self.slice_mut(at, len).fill(value);
    }

    /// `memcmp(a, b, len)`
    pub fn compare(&self, a: Ref, b: Ref, len: usize) -> i32 {
        match self.slice(a, len).cmp(self.slice(b, len)) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }

    /// `strlen(at)`
    pub fn strlen(&self, at: Ref) -> usize {
        let i = index(at, 1);
        self.bytes[i..].iter().position(|&b| b == 0).unwrap_or(self.bytes.len() - i)
    }

    pub fn cstr(&self, at: Ref) -> &[u8] {
        let len = self.strlen(at);
        self.slice(at, len)
    }

    pub fn set_cstr(&mut self, at: Ref, text: &[u8]) {
        self.write(at, text);
        self.set_u8(at.wrapping_add(text.len() as i32), 0);
    }

    fn grow_to(&mut self, end: usize) {
        assert!(end <= LIMIT, "the memory of the engine is past its limit: {end:#x}");
        if end > self.bytes.len() {
            let target = end.max(self.bytes.len() * 2).min(LIMIT);
            self.bytes.resize(target, 0);
        }
    }

    /// `malloc(len)`
    pub fn alloc(&mut self, len: usize) -> Ref {
        assert!(len <= LIMIT, "a block past the limit of the memory was asked for: {len:#x}");
        let size = (len.max(1) + ALIGN - 1) & !(ALIGN - 1);
        let (block, reused) = match self.free.get_mut(&size).and_then(Vec::pop) {
            Some(block) => (block, true),
            None => {
                let block = self.brk;
                self.grow_to(block + HEADER + size);
                self.brk = block + HEADER + size;
                (block, false)
            }
        };
        let at = block + HEADER;
        self.bytes[block..block + 4].copy_from_slice(&(size as u32).to_le_bytes());
        self.bytes[block + 4..block + 8].copy_from_slice(&(len as u32).to_le_bytes());
        if reused {
            self.bytes[at..at + size].fill(0);
        }
        debug_assert!(self.bytes[at..at + size].iter().all(|&b| b == 0));
        at as Ref
    }

    /// `calloc(count, each)`
    pub fn calloc(&mut self, count: usize, each: usize) -> Ref {
        self.alloc(count.saturating_mul(each))
    }

    pub fn block_len(&self, at: Ref) -> usize {
        let i = index(at, 0);
        assert!(i >= HEAP + HEADER, "an address that is not in the heap: {i:#x}");
        self.word(i - 4) as usize
    }

    /// `free(at)`
    pub fn free(&mut self, at: Ref) {
        if at == 0 {
            return;
        }
        let i = index(at, 0);
        assert!(i >= HEAP + HEADER && i < self.brk, "an address that is not in the heap was freed: {i:#x}");
        let block = i - HEADER;
        let size = self.word(block) as usize;
        assert!(size != 0 && size.is_multiple_of(ALIGN), "the heading of a block is damaged: {i:#x}");
        self.bytes[block..block + 4].fill(0);
        self.free.entry(size).or_default().push(block);
    }

    /// `realloc(at, len)`. A block stays where it is while it has the room, or can get it because it is the last one: a
    /// text that is put together character by character would else leave a block of each size behind, and take memory
    /// with the square of its length.
    pub fn realloc(&mut self, at: Ref, len: usize) -> Ref {
        if at == 0 {
            return self.alloc(len);
        }
        assert!(len <= LIMIT, "a block past the limit of the memory was asked for: {len:#x}");
        let old = self.block_len(at);
        let i = index(at, 0);
        let size = self.word(i - HEADER) as usize;
        let wanted = (len.max(1) + ALIGN - 1) & !(ALIGN - 1);
        let last = i + size == self.brk;
        if wanted <= size || last {
            let room = wanted.max(size);
            if last {
                self.grow_to(i + room);
                self.brk = i + room;
            }
            // What is new is zero, as in a new block.
            self.bytes[i + old.min(len)..i + size].fill(0);
            self.bytes[i - HEADER..i - HEADER + 4].copy_from_slice(&(room as u32).to_le_bytes());
            self.bytes[i - 4..i].copy_from_slice(&(len as u32).to_le_bytes());
            return at;
        }
        let new = self.alloc(len);
        self.copy(new, at, old.min(len));
        self.free(at);
        new
    }

    /// `strdup(text)`
    pub fn strdup(&mut self, text: &[u8]) -> Ref {
        let at = self.alloc(text.len() + 1);
        self.set_cstr(at, text);
        at
    }

    #[inline]
    pub fn stack_mark(&self) -> usize {
        self.sp
    }

    pub fn stack_alloc(&mut self, len: usize) -> Ref {
        let size = (len.max(1) + ALIGN - 1) & !(ALIGN - 1);
        assert!(self.sp >= GUARD + size, "the shadow stack overflowed");
        self.sp -= size;
        self.bytes[self.sp..self.sp + size].fill(0);
        self.sp as Ref
    }

    #[inline]
    pub fn stack_release(&mut self, mark: usize) {
        debug_assert!(mark >= self.sp && mark <= HEAP);
        self.sp = mark;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_block_that_grows_step_by_step_leaves_nothing_behind() {
        let mut m = Mem::new();
        let (mut text, start) = (m.alloc(1), m.brk);
        for len in 2..100_000 {
            text = m.realloc(text, len);
            m.set_u8(text + len as i32 - 2, 7);
            if len == 500 {
                // Another block after it: it moves once.
                m.alloc(8);
            }
        }
        assert!(m.brk - start < 101_000, "{}", m.brk - start);
        assert!(m.block_len(text) == 99_999 && m.slice(text, 99_998).iter().all(|b| *b == 7) && m.u8(text + 99_998) == 0);
        // And what is put after it is not in it.
        let next = m.alloc(4);
        assert!(next >= text + 99_999);
    }

    #[test]
    fn values_are_little_endian_and_unaligned() {
        let mut m = Mem::new();
        let p = m.alloc(16);
        m.set_i32(p + 1, -2);
        assert_eq!(m.i32(p + 1), -2);
        assert_eq!(m.u8(p + 1), 0xFE);
        assert_eq!(m.u16(p + 3), 0xFFFF);
        m.set_i16(p + 8, -3);
        assert_eq!(m.i16(p + 8), -3);
        assert_eq!(m.u16(p + 8), 0xFFFD);
        m.set_i8(p, -1);
        assert_eq!(m.i8(p), -1);
        assert_eq!(m.u8(p), 255);
    }

    #[test]
    fn freed_blocks_come_back_zeroed() {
        let mut m = Mem::new();
        let a = m.alloc(24);
        m.fill(a, 0xAA, 24);
        m.free(a);
        let b = m.alloc(20);
        assert_eq!(a, b);
        assert!(m.slice(b, 24).iter().all(|&x| x == 0));
        assert_eq!(m.block_len(b), 20);
    }

    #[test]
    fn a_new_block_is_zeroed() {
        let mut m = Mem::new();
        for size in [1, 24, 4096, 5 * 1024 * 1024, 16 * 1024 * 1024] {
            let block = m.alloc(size);
            assert!(m.slice(block, size).iter().all(|&x| x == 0), "{size}");
            m.fill(block, 0xAA, size);
        }
    }

    #[test]
    fn realloc_keeps_the_contents() {
        let mut m = Mem::new();
        let a = m.alloc(4);
        m.write(a, b"abc\0");
        let b = m.realloc(a, 4000);
        assert_eq!(m.cstr(b), b"abc");
        let c = m.realloc(b, 2);
        assert_eq!(m.slice(c, 2), b"ab");
    }

    #[test]
    fn memory_grows_past_its_first_size() {
        let mut m = Mem::new();
        let a = m.alloc(8 * 1024 * 1024);
        m.set_u8(a + 8 * 1024 * 1024 - 1, 7);
        assert_eq!(m.u8(a + 8 * 1024 * 1024 - 1), 7);
    }

    #[test]
    fn the_shadow_stack_nests() {
        let mut m = Mem::new();
        let mark = m.stack_mark();
        let a = m.stack_alloc(12);
        let b = m.stack_alloc(4);
        assert!(b < a);
        m.set_i32(b, 5);
        m.stack_release(mark);
        let c = m.stack_alloc(12);
        assert_eq!(c, a);
        assert_eq!(m.i32(c), 0);
    }

    #[test]
    fn strings_and_overlapping_copies() {
        let mut m = Mem::new();
        let p = m.strdup(b"hello");
        assert_eq!(m.strlen(p), 5);
        m.copy(p + 1, p, 4);
        assert_eq!(m.cstr(p), b"hhell");
        assert_eq!(m.compare(p, p + 1, 1), 0);
    }

    #[test]
    #[should_panic(expected = "not valid")]
    fn the_null_page_is_not_readable() {
        let m = Mem::new();
        let _ = m.i32(0);
    }
}
