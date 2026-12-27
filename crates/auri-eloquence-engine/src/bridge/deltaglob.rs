//! Translated from `src/eci/bridge/eci_deltaglob.c`.

use crate::bridge::{runtime_delete, runtime_new};
use crate::delta::layout::{compound, compound_decl, state, DG_BASE, DG_COMPOUND, DG_FIXED, DG_LONG, DG_SHORT, DG_WORD};
use crate::delta::{
    delta_compounds, delta_globals, delta_globals_n, delta_lang_alloc, delta_lang_free, delta_lang_now, delta_lang_of, delta_lang_set,
    delta_syms_bind, lang_act_dict_delete, lang_act_dict_new, lang_link_delete, lang_link_new, lang_set_dict_delete, lang_set_dict_new,
};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `ALIGN_UP(n, a)`
fn align_up(n: i32, a: i32) -> i32 {
    (n.wrapping_add(a).wrapping_sub(1)) & !(a - 1)
}

/// C: `src/eci/bridge/eci_deltaglob.c`, `delta_new`.
pub fn delta_new(m: &mut Machine) -> R<Ref> {
    let lang = delta_lang_now(m)?;
    let mut nword: i32 = 0;
    let mut nlong: i32 = 0;
    let mut nshort: i32 = 0;
    let mut ncompound: i32 = 0;
    let mut nfixed: i32 = 0;
    let mut w: i32 = 0;
    let mut l: i32 = 0;
    let mut s: i32 = 0;
    let mut c: i32 = 0;
    let mut f: i32 = 0;

    delta_syms_bind(m)?;

    let d = delta_lang_alloc(m, lang)?;
    if d == 0 {
        return Ok(0);
    }

    m.mem.set_i32(d + state::WORD, 0);
    m.mem.set_i32(d + state::COMPOUND, 0);
    m.mem.set_i32(d + state::LNG, 0);
    m.mem.set_i32(d + state::SHRT, 0);
    m.mem.set_i32(d + state::FIXED, 0);

    let n = delta_globals_n(m)?;
    let globals = delta_globals(m)?;
    for i in 0..n.max(0) {
        match m.mem.i8(globals + i) {
            DG_WORD => nword += 1,
            DG_LONG => nlong += 1,
            DG_SHORT => nshort += 1,
            DG_COMPOUND => ncompound += 1,
            DG_FIXED => nfixed += 1,
            _ => {}
        }
    }

    m.mem.set_i32(d + state::NWORD, nword.wrapping_mul(2));
    m.mem.set_i32(d + state::NLONG, nlong.wrapping_mul(2));
    m.mem.set_i32(d + state::NSHORT, nshort.wrapping_mul(2));
    m.mem.set_i32(d + state::NCOMPOUND, ncompound.wrapping_mul(2));
    m.mem.set_i32(d + state::NFIXED, nfixed.wrapping_mul(2));

    let len = m.mem.i32(d + state::NWORD) as u32 as usize * 4;
    let p = m.mem.alloc(len);
    m.mem.set_i32(d + state::WORD, p);
    if m.mem.i32(d + state::WORD) == 0 {
        delta_delete(m, d)?;
        return Ok(0);
    }
    let len = m.mem.i32(d + state::NCOMPOUND) as u32 as usize * compound::SIZE as usize;
    let p = m.mem.alloc(len);
    m.mem.set_i32(d + state::COMPOUND, p);
    if m.mem.i32(d + state::COMPOUND) == 0 {
        delta_delete(m, d)?;
        return Ok(0);
    }
    let len = m.mem.i32(d + state::NLONG) as u32 as usize * 4;
    let p = m.mem.alloc(len);
    m.mem.set_i32(d + state::LNG, p);
    if m.mem.i32(d + state::LNG) == 0 {
        delta_delete(m, d)?;
        return Ok(0);
    }
    let len = m.mem.i32(d + state::NSHORT) as u32 as usize * 4;
    let p = m.mem.alloc(len);
    m.mem.set_i32(d + state::SHRT, p);
    if m.mem.i32(d + state::SHRT) == 0 {
        delta_delete(m, d)?;
        return Ok(0);
    }
    if nfixed != 0 {
        let len = m.mem.i32(d + state::NFIXED) as u32 as usize * 4;
        let p = m.mem.alloc(len);
        m.mem.set_i32(d + state::FIXED, p);
        if m.mem.i32(d + state::FIXED) == 0 {
            delta_delete(m, d)?;
            return Ok(0);
        }
    }

    let mut at = DG_BASE;
    let n = delta_globals_n(m)?;
    for i in 0..n.max(0) {
        let globals = delta_globals(m)?;
        match m.mem.i8(globals + i) {
            DG_WORD => {
                at = align_up(at, 4);
                let cell = d.wrapping_add(at);
                m.mem.set_i16(cell, DG_WORD as i16);
                m.mem.set_i32(cell + 4, 0);
                let word = m.mem.i32(d + state::WORD);
                m.mem.set_i32(word + 4 * (w + nword), cell + 4);
                m.mem.set_i32(word + 4 * w, cell + 4);
                w += 1;
                at += 8;
            }
            DG_LONG => {
                at = align_up(at, 4);
                let cell = d.wrapping_add(at);
                m.mem.set_i16(cell, DG_LONG as i16);
                m.mem.set_i32(cell + 4, 0);
                let lng = m.mem.i32(d + state::LNG);
                m.mem.set_i32(lng + 4 * (l + nlong), cell + 4);
                m.mem.set_i32(lng + 4 * l, cell + 4);
                l += 1;
                at += 8;
            }
            DG_SHORT => {
                at = align_up(at, 2);
                let cell = d.wrapping_add(at);
                m.mem.set_i16(cell, DG_SHORT as i16);
                m.mem.set_i16(cell + 2, 0);
                let shrt = m.mem.i32(d + state::SHRT);
                m.mem.set_i32(shrt + 4 * (s + nshort), cell + 2);
                m.mem.set_i32(shrt + 4 * s, cell + 2);
                s += 1;
                at += 4;
            }
            DG_FIXED => {
                at = align_up(at, 4);
                let cell = d.wrapping_add(at);
                m.mem.set_i16(cell, DG_FIXED as i16);
                m.mem.set_i32(cell + 4, 0);
                let fixed = m.mem.i32(d + state::FIXED);
                m.mem.set_i32(fixed + 4 * (f + nfixed), cell + 4);
                m.mem.set_i32(fixed + 4 * f, cell + 4);
                f += 1;
                at += 8;
            }
            DG_COMPOUND => {
                let decl = delta_compounds(m)? + compound_decl::SIZE * c;
                let init = m.mem.i32(decl + compound_decl::INIT);
                at = align_up(at, if init == 6 { 4 } else { 2 });
                let cell = d.wrapping_add(at);
                let comp = m.mem.i32(d + state::COMPOUND);
                let e = comp + compound::SIZE * c;
                m.mem.set_i32(e + compound::AT, cell);
                m.mem.set_i32(e + compound::INIT, m.mem.i32(decl + compound_decl::INIT));
                m.mem.set_i32(e + compound::BYTES, m.mem.i32(decl + compound_decl::BYTES));
                m.mem.copy(comp + compound::SIZE * (c + ncompound), e, compound::SIZE as usize);
                let bytes = m.mem.i32(decl + compound_decl::BYTES);
                at += 4 + align_up(bytes, 2);
                c += 1;
            }
            _ => {}
        }
    }

    let word = m.mem.i32(d + state::WORD);
    let a = m.mem.i32(word + 4).wrapping_sub(4);
    m.mem.set_i32(d + state::DIRECT_A, a);
    let b = m.mem.i32(word + 8).wrapping_sub(4);
    m.mem.set_i32(d + state::DIRECT_B, b);

    lang_link_new(m, lang, d)?;
    lang_set_dict_new(m, lang, d)?;
    lang_act_dict_new(m, lang, d)?;
    if runtime_new(m, d)? != 0 {
        delta_lang_free(m, d)?;
        return Ok(0);
    }

    Ok(d)
}

/// C: `src/eci/bridge/eci_deltaglob.c`, `delta_delete`.
pub fn delta_delete(m: &mut Machine, d: Ref) -> R<()> {
    if d == 0 {
        return Ok(());
    }

    let lang = delta_lang_of(m, d)?;
    let was = delta_lang_set(m, lang)?;

    lang_link_delete(m, lang, d)?;
    lang_set_dict_delete(m, lang, d)?;
    lang_act_dict_delete(m, lang, d)?;
    runtime_delete(m, d)?;

    for field in [state::WORD, state::COMPOUND, state::SHRT, state::LNG, state::FIXED] {
        let p = m.mem.i32(d + field);
        if p != 0 {
            m.mem.free(p);
            m.mem.set_i32(d + field, 0);
        }
    }

    delta_lang_free(m, d)?;
    delta_lang_set(m, was)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::align_up;

    #[test]
    fn align_up_rounds() {
        assert_eq!(align_up(0xb0, 4), 0xb0);
        assert_eq!(align_up(0xb2, 4), 0xb4);
        assert_eq!(align_up(0xb1, 2), 0xb2);
    }
}
