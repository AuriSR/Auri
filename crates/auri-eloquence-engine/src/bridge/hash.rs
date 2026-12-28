//! Translated from `src/eci/util/eci_hash.c`.

use crate::delta::libc::strcmp;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `HashEntry` (eci_hash.c)
pub mod hash_entry {
    /// `void *key`
    pub const KEY: i32 = 0x00;
    /// `struct HashEntry *next`
    pub const NEXT: i32 = 0x04;
    /// `void *value`
    pub const VALUE: i32 = 0x08;
    pub const SIZE: i32 = 0x0c;
}

/// `Hash` (eci_hash.c)
pub mod hash_table {
    /// `int32_t buckets`
    pub const BUCKETS: i32 = 0x00;
    /// `int32_t ownsKeys`
    pub const OWNS_KEYS: i32 = 0x04;
    /// `HashEntry **at`
    pub const AT: i32 = 0x08;
    /// `int32_t unused_0c`
    pub const UNUSED_0C: i32 = 0x0c;
    pub const SIZE: i32 = 0x10;
}

/// `HashIter` (eci_objects.h)
pub mod hash_iter {
    /// `struct Hash *hash`
    pub const HASH: i32 = 0x00;
    /// `int32_t bucket`
    pub const BUCKET: i32 = 0x04;
    /// `struct HashEntry *entry`
    pub const ENTRY: i32 = 0x08;
    pub const SIZE: i32 = 0x0c;
}

use self::{hash_entry as he, hash_iter as hi, hash_table as ht};

const DEFAULT_BUCKETS: i32 = 0xd3;
const TOO_BIG: i32 = 0x7fff_fffe;

fn bucket_at(m: &Machine, h: Ref, i: u32) -> Ref {
    m.mem.i32(h + ht::AT).wrapping_add(4u32.wrapping_mul(i) as i32)
}

/// C: `eci_hash.c`, `isprime` (static).
fn isprime(n: i32) -> i32 {
    let mut i = 2;
    while i < n {
        if n % i == 0 {
            return 0;
        }
        i += 1;
    }
    1
}

/// C: `eci_hash.c`, `stringHashFunction` (static).
fn stringHashFunction(m: &mut Machine, h: Ref, s: Ref) -> R<u32> {
    let mut hashval: u32 = 0;
    let mut s = s;
    loop {
        let c = m.mem.i8(s);
        if c == 0 {
            break;
        }
        hashval = (hashval << 4).wrapping_add(c as i32 as u32);
        let g = hashval & 0xf000_0000;
        if g != 0 {
            hashval ^= g >> 24;
            hashval ^= g;
        }
        s = s.wrapping_add(1);
    }
    let buckets = m.mem.i32(h + ht::BUCKETS) as u32;
    match hashval.checked_rem(buckets) {
        Some(v) => Ok(v),
        None => Err(m.fault("a hash table without buckets")),
    }
}

/// C: `eci_hash.c`, `intHashFunction` (static).
fn intHashFunction(m: &mut Machine, h: Ref, k: u32) -> R<u32> {
    let mut k = ((k & 0xffff_0000) >> 16) ^ (k & 0xffff);
    k = ((k & 0x3c00) >> 10) ^ k;
    let buckets = m.mem.i32(h + ht::BUCKETS) as u32;
    match k.checked_rem(buckets) {
        Some(v) => Ok(v),
        None => Err(m.fault("a hash table without buckets")),
    }
}

/// C: `src/eci/util/eci_hash.c`, `hashNew`.
pub fn hashNew(m: &mut Machine, want: i32, ownsKeys: i32, wantPrime: i32) -> R<Ref> {
    let h = m.mem.alloc(ht::SIZE as usize);
    if h == 0 {
        return Ok(0);
    }

    let mut want = want;
    if want > 0 {
        if wantPrime != 0 {
            if want % 2 == 0 && want < TOO_BIG {
                want = want.wrapping_add(1);
            }
            while want < TOO_BIG && isprime(want) == 0 {
                want = want.wrapping_add(2);
            }
        }
        m.mem.set_i32(h + ht::BUCKETS, want);
    } else {
        m.mem.set_i32(h + ht::BUCKETS, DEFAULT_BUCKETS);
    }

    m.mem.set_i32(h + ht::OWNS_KEYS, ownsKeys);
    let buckets = m.mem.i32(h + ht::BUCKETS);
    let at = m.mem.calloc(buckets as u32 as usize, 4);
    m.mem.set_i32(h + ht::AT, at);
    if m.mem.i32(h + ht::AT) == 0 {
        m.mem.free(h);
        return Ok(0);
    }

    Ok(h)
}

/// C: `src/eci/util/eci_hash.c`, `hashDelete`.
pub fn hashDelete(m: &mut Machine, table: Ref, freeKeys: i32, freeValues: i32) -> R<i32> {
    let h = table;
    if h == 0 {
        return Ok(0);
    }

    if m.mem.i32(h + ht::AT) != 0 {
        let mut i = 0;
        while i < m.mem.i32(h + ht::BUCKETS) {
            let mut e = m.mem.i32(bucket_at(m, h, i as u32));
            while e != 0 {
                let next = m.mem.i32(e + he::NEXT);
                if freeKeys != 0 && m.mem.i32(h + ht::OWNS_KEYS) != 0 {
                    m.mem.free(m.mem.i32(e + he::KEY));
                }
                if freeValues != 0 && m.mem.i32(e + he::VALUE) != 0 {
                    m.mem.free(m.mem.i32(e + he::VALUE));
                }
                m.mem.free(e);
                e = next;
            }
            i += 1;
        }
        m.mem.free(m.mem.i32(h + ht::AT));
    }

    m.mem.free(h);
    Ok(0)
}

/// C: `src/eci/util/eci_hash.c`, `hashInsertString`.
pub fn hashInsertString(m: &mut Machine, table: Ref, key: Ref, value: Ref) -> R<i32> {
    let h = table;
    let i = stringHashFunction(m, h, key)?;
    let was = m.mem.i32(bucket_at(m, h, i));
    let e = m.mem.alloc(he::SIZE as usize);

    if e == 0 {
        return Ok(0);
    }

    m.mem.set_i32(e + he::KEY, key);
    m.mem.set_i32(e + he::VALUE, value);
    m.mem.set_i32(e + he::NEXT, was);
    m.mem.set_i32(bucket_at(m, h, i), e);
    Ok(1)
}

/// C: `src/eci/util/eci_hash.c`, `hashLookupString`.
pub fn hashLookupString(m: &mut Machine, table: Ref, key: Ref) -> R<Ref> {
    let h = table;
    let i = stringHashFunction(m, h, key)?;
    let mut e = m.mem.i32(bucket_at(m, h, i));

    while e != 0 {
        if strcmp(m, m.mem.i32(e + he::KEY), key)? == 0 {
            return Ok(m.mem.i32(e + he::VALUE));
        }
        e = m.mem.i32(e + he::NEXT);
    }
    Ok(0)
}

/// C: `src/eci/util/eci_hash.c`, `hashDeleteString`.
pub fn hashDeleteString(m: &mut Machine, table: Ref, key: Ref, freeKey: i32, freeValue: i32) -> R<i32> {
    let h = table;
    let i = stringHashFunction(m, h, key)?;
    let mut prev = m.mem.i32(bucket_at(m, h, i));
    if prev == 0 {
        return Err(m.fault("hashDeleteString: an empty bucket"));
    }

    if strcmp(m, m.mem.i32(prev + he::KEY), key)? == 0 {
        let next = m.mem.i32(prev + he::NEXT);
        m.mem.set_i32(bucket_at(m, h, i), next);
        if freeKey != 0 {
            m.mem.free(m.mem.i32(prev + he::KEY));
        }
        if freeValue != 0 && m.mem.i32(prev + he::VALUE) != 0 {
            m.mem.free(m.mem.i32(prev + he::VALUE));
        }
        m.mem.free(prev);
        return Ok(1);
    }

    let mut e = m.mem.i32(prev + he::NEXT);
    while e != 0 {
        if strcmp(m, m.mem.i32(e + he::KEY), key)? == 0 {
            break;
        }
        prev = e;
        e = m.mem.i32(prev + he::NEXT);
    }
    if e == 0 {
        return Ok(0);
    }

    m.mem.set_i32(prev + he::NEXT, m.mem.i32(e + he::NEXT));
    if freeKey != 0 {
        m.mem.free(m.mem.i32(e + he::KEY));
    }
    if freeValue != 0 && m.mem.i32(e + he::VALUE) != 0 {
        m.mem.free(m.mem.i32(e + he::VALUE));
    }
    m.mem.free(e);
    Ok(1)
}

/// C: `src/eci/util/eci_hash.c`, `hashMoveString`.
pub fn hashMoveString(m: &mut Machine, table: Ref, oldKey: Ref, newKey: Ref) -> R<Ref> {
    let h = table;
    let mut prev: Ref = 0;
    let from = stringHashFunction(m, h, oldKey)?;
    let mut e = m.mem.i32(bucket_at(m, h, from));

    while e != 0 && strcmp(m, m.mem.i32(e + he::KEY), oldKey)? != 0 {
        prev = e;
        e = m.mem.i32(e + he::NEXT);
    }
    if e == 0 {
        return Ok(0);
    }

    let to = stringHashFunction(m, h, newKey)?;
    m.mem.set_i32(e + he::KEY, newKey);

    if to != from {
        if prev != 0 {
            m.mem.set_i32(prev + he::NEXT, m.mem.i32(e + he::NEXT));
        } else {
            m.mem.set_i32(bucket_at(m, h, from), m.mem.i32(e + he::NEXT));
        }
        m.mem.set_i32(e + he::NEXT, m.mem.i32(bucket_at(m, h, to)));
        m.mem.set_i32(bucket_at(m, h, to), e);
    }

    Ok(m.mem.i32(e + he::VALUE))
}

/// C: `src/eci/util/eci_hash.c`, `hashInsertInt`.
pub fn hashInsertInt(m: &mut Machine, table: Ref, key: i32, value: Ref) -> R<i32> {
    let h = table;
    let i = intHashFunction(m, h, key as u32)?;
    let was = m.mem.i32(bucket_at(m, h, i));
    let e = m.mem.alloc(he::SIZE as usize);

    if e == 0 {
        return Ok(0);
    }

    m.mem.set_i32(e + he::KEY, key);
    m.mem.set_i32(e + he::VALUE, value);
    m.mem.set_i32(e + he::NEXT, was);
    m.mem.set_i32(bucket_at(m, h, i), e);
    Ok(1)
}

/// C: `src/eci/util/eci_hash.c`, `hashLookupInt`.
pub fn hashLookupInt(m: &mut Machine, table: Ref, key: i32) -> R<Ref> {
    let h = table;
    let i = intHashFunction(m, h, key as u32)?;
    let mut e = m.mem.i32(bucket_at(m, h, i));

    while e != 0 {
        if m.mem.i32(e + he::KEY) == key {
            return Ok(m.mem.i32(e + he::VALUE));
        }
        e = m.mem.i32(e + he::NEXT);
    }
    Ok(0)
}

/// C: `src/eci/util/eci_hash.c`, `hashDeleteInt`.
pub fn hashDeleteInt(m: &mut Machine, table: Ref, key: i32, freeValue: i32) -> R<i32> {
    let h = table;
    let i = intHashFunction(m, h, key as u32)?;
    let mut prev = m.mem.i32(bucket_at(m, h, i));
    if prev == 0 {
        return Err(m.fault("hashDeleteInt: an empty bucket"));
    }

    if m.mem.i32(prev + he::KEY) == key {
        let next = m.mem.i32(prev + he::NEXT);
        m.mem.set_i32(bucket_at(m, h, i), next);
        if freeValue != 0 && m.mem.i32(prev + he::VALUE) != 0 {
            m.mem.free(m.mem.i32(prev + he::VALUE));
        }
        m.mem.free(prev);
        return Ok(1);
    }

    let mut e = m.mem.i32(prev + he::NEXT);
    while e != 0 {
        if m.mem.i32(e + he::KEY) == key {
            break;
        }
        prev = e;
        e = m.mem.i32(prev + he::NEXT);
    }
    if e == 0 {
        return Ok(0);
    }

    m.mem.set_i32(prev + he::NEXT, m.mem.i32(e + he::NEXT));
    if freeValue != 0 && m.mem.i32(e + he::VALUE) != 0 {
        m.mem.free(m.mem.i32(e + he::VALUE));
    }
    m.mem.free(e);
    Ok(1)
}

/// C: `src/eci/util/eci_hash.c`, `hashMoveInt`.
pub fn hashMoveInt(m: &mut Machine, table: Ref, oldKey: i32, newKey: i32) -> R<Ref> {
    let h = table;
    let mut prev: Ref = 0;
    let from = intHashFunction(m, h, oldKey as u32)?;
    let mut e = m.mem.i32(bucket_at(m, h, from));

    while e != 0 && m.mem.i32(e + he::KEY) != oldKey {
        prev = e;
        e = m.mem.i32(e + he::NEXT);
    }
    if e == 0 {
        return Ok(0);
    }

    let to = intHashFunction(m, h, newKey as u32)?;
    m.mem.set_i32(e + he::KEY, newKey);

    if to != from {
        if prev != 0 {
            m.mem.set_i32(prev + he::NEXT, m.mem.i32(e + he::NEXT));
        } else {
            m.mem.set_i32(bucket_at(m, h, from), m.mem.i32(e + he::NEXT));
        }
        m.mem.set_i32(e + he::NEXT, m.mem.i32(bucket_at(m, h, to)));
        m.mem.set_i32(bucket_at(m, h, to), e);
    }

    Ok(m.mem.i32(e + he::VALUE))
}

/// C: `src/eci/util/eci_hash.c`, `hashIterNext`.
pub fn hashIterNext(m: &mut Machine, iter: Ref) -> R<i32> {
    let it = iter;

    let entry = m.mem.i32(it + hi::ENTRY);
    if entry != 0 {
        m.mem.set_i32(it + hi::ENTRY, m.mem.i32(entry + he::NEXT));
    }

    while m.mem.i32(it + hi::ENTRY) == 0 {
        let bucket = m.mem.i32(it + hi::BUCKET).wrapping_add(1);
        m.mem.set_i32(it + hi::BUCKET, bucket);
        let h = m.mem.i32(it + hi::HASH);
        if bucket >= m.mem.i32(h + ht::BUCKETS) {
            m.mem.set_i32(it + hi::BUCKET, 0);
            m.mem.set_i32(it + hi::ENTRY, 0);
            break;
        }
        let e = m.mem.i32(bucket_at(m, h, bucket as u32));
        m.mem.set_i32(it + hi::ENTRY, e);
    }

    Ok((m.mem.i32(it + hi::ENTRY) != 0) as i32)
}

/// C: `src/eci/util/eci_hash.c`, `hashIterConstruct`.
pub fn hashIterConstruct(m: &mut Machine, iter: Ref, table: Ref) -> R<i32> {
    let it = iter;

    m.mem.set_i32(it + hi::HASH, table);
    m.mem.set_i32(it + hi::BUCKET, 0);
    let h = m.mem.i32(it + hi::HASH);
    let bucket = m.mem.i32(it + hi::BUCKET);
    let e = m.mem.i32(bucket_at(m, h, bucket as u32));
    m.mem.set_i32(it + hi::ENTRY, e);

    if m.mem.i32(it + hi::ENTRY) == 0 {
        return hashIterNext(m, it);
    }
    Ok(1)
}

/// C: `src/eci/util/eci_hash.c`, `hashIterString`.
pub fn hashIterString(m: &mut Machine, iter: Ref) -> R<Ref> {
    let e = m.mem.i32(iter + hi::ENTRY);
    Ok(m.mem.i32(e + he::KEY))
}

/// C: `src/eci/util/eci_hash.c`, `hashIterInt`.
pub fn hashIterInt(m: &mut Machine, iter: Ref) -> R<i32> {
    let e = m.mem.i32(iter + hi::ENTRY);
    Ok(m.mem.i32(e + he::KEY))
}

/// C: `src/eci/util/eci_hash.c`, `hashIterRef`.
pub fn hashIterRef(m: &mut Machine, iter: Ref) -> R<Ref> {
    let e = m.mem.i32(iter + hi::ENTRY);
    Ok(m.mem.i32(e + he::VALUE))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sizes_round_up_to_a_prime() {
        let mut m = Machine::new();
        for (want, prime, got) in
            [(0x100, 1, 257), (15, 1, 17), (13, 1, 13), (16, 0, 16), (0, 1, DEFAULT_BUCKETS), (-4, 1, DEFAULT_BUCKETS), (1, 1, 1), (2, 1, 3)]
        {
            let h = hashNew(&mut m, want, 1, prime).unwrap();
            assert_eq!(m.mem.i32(h + ht::BUCKETS), got, "want {want}");
            hashDelete(&mut m, h, 1, 1).unwrap();
        }
    }

    #[test]
    fn string_hash_is_elf_with_signed_chars() {
        let mut m = Machine::new();
        let h = m.mem.alloc(ht::SIZE as usize);
        m.mem.set_i32(h + ht::BUCKETS, -1);
        let s = m.mem.strdup(b"hello world, long enough to fold");
        assert_eq!(stringHashFunction(&mut m, h, s).unwrap(), 0x05d9_07c4);
        let s = m.mem.strdup(b"\xe9cole");
        assert_eq!(stringHashFunction(&mut m, h, s).unwrap(), 0x0f10_7bd5);
        m.mem.set_i32(h + ht::BUCKETS, 211);
        assert_eq!(intHashFunction(&mut m, h, 0x1234_5678).unwrap(), 183);
        let s = m.mem.strdup(b"one");
        assert_eq!(stringHashFunction(&mut m, h, s).unwrap(), 104);
    }

    #[test]
    fn insert_lookup_move_delete_and_walk() {
        let mut m = Machine::new();
        let h = hashNew(&mut m, 3, 1, 1).unwrap();
        let mut keys = Vec::new();
        for (k, v) in [(b"one" as &[u8], b"1" as &[u8]), (b"two", b"2"), (b"three", b"3")] {
            let key = m.mem.strdup(k);
            let val = m.mem.strdup(v);
            assert_eq!(hashInsertString(&mut m, h, key, val).unwrap(), 1);
            keys.push(key);
        }
        let q = m.mem.strdup(b"two");
        let v = hashLookupString(&mut m, h, q).unwrap();
        assert_eq!(m.mem.cstr(v), b"2");
        let missing = m.mem.strdup(b"four");
        assert_eq!(hashLookupString(&mut m, h, missing).unwrap(), 0);

        let it = m.mem.alloc(hi::SIZE as usize);
        let mut seen = Vec::new();
        let mut more = hashIterConstruct(&mut m, it, h).unwrap();
        while more != 0 {
            let k = hashIterString(&mut m, it).unwrap();
            let v = hashIterRef(&mut m, it).unwrap();
            seen.push((m.mem.cstr(k).to_vec(), m.mem.cstr(v).to_vec()));
            more = hashIterNext(&mut m, it).unwrap();
        }
        seen.sort();
        assert_eq!(seen.len(), 3);
        assert_eq!(seen[0], (b"one".to_vec(), b"1".to_vec()));

        let newkey = m.mem.strdup(b"four");
        let v = hashMoveString(&mut m, h, q, newkey).unwrap();
        assert_eq!(m.mem.cstr(v), b"2");
        assert_eq!(hashLookupString(&mut m, h, q).unwrap(), 0);
        assert_ne!(hashLookupString(&mut m, h, missing).unwrap(), 0);

        assert_eq!(hashDeleteString(&mut m, h, missing, 1, 1).unwrap(), 1);
        assert_eq!(hashLookupString(&mut m, h, missing).unwrap(), 0);
        let one = m.mem.strdup(b"one");
        assert_eq!(hashDeleteString(&mut m, h, one, 1, 1).unwrap(), 1);
        hashDelete(&mut m, h, 1, 1).unwrap();
    }

    #[test]
    fn int_keys() {
        let mut m = Machine::new();
        let h = hashNew(&mut m, 0, 0, 0).unwrap();
        for k in [5, 5 + 211, -7] {
            assert_eq!(hashInsertInt(&mut m, h, k, k * 2).unwrap(), 1);
        }
        assert_eq!(hashLookupInt(&mut m, h, 5 + 211).unwrap(), 432);
        assert_eq!(hashLookupInt(&mut m, h, 5).unwrap(), 10);
        assert_eq!(hashMoveInt(&mut m, h, -7, 9).unwrap(), -14);
        assert_eq!(hashLookupInt(&mut m, h, 9).unwrap(), -14);
        assert_eq!(hashDeleteInt(&mut m, h, 5, 0).unwrap(), 1);
        assert_eq!(hashLookupInt(&mut m, h, 5).unwrap(), 0);
        assert_eq!(hashLookupInt(&mut m, h, 5 + 211).unwrap(), 432);
        assert_eq!(hashDeleteInt(&mut m, h, 5 + 211, 0).unwrap(), 1);
    }
}
