//! Translated from `src/delta/delta_lang.c`.

use crate::delta::langref::{lang_handle, lang_index};
use crate::lang;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// C: `src/delta/delta_lang.c`, `delta_lang_none`.
pub fn delta_lang_none(m: &mut Machine) -> R<()> {
    Err(m.fault("a table of the language was read while none was in force"))
}

/// C: `src/delta/delta_lang.c`, `delta_lang_by_id`.
pub fn delta_lang_by_id(m: &mut Machine, id: i32) -> R<Ref> {
    Ok(lang::delta_lang_by_id(m, id).map_or(0, lang_handle))
}

/// C: `src/delta/delta_lang.c`, `delta_lang_alloc`.
pub fn delta_lang_alloc(m: &mut Machine, l: Ref) -> R<Ref> {
    let index = lang_index(m, l)?;
    Ok(lang::delta_lang_alloc(m, index))
}

/// C: `src/delta/delta_lang.c`, `delta_lang_free`.
pub fn delta_lang_free(m: &mut Machine, d: Ref) -> R<()> {
    lang::delta_lang_free(m, d);
    Ok(())
}

/// C: `src/delta/delta_lang.c`, `delta_lang_of`.
pub fn delta_lang_of(m: &mut Machine, d: Ref) -> R<Ref> {
    Ok(lang::delta_lang_of(m, d).map_or(0, lang_handle))
}

/// C: `src/delta/delta_lang.c`, `delta_lang_ini`.
pub fn delta_lang_ini(m: &mut Machine) -> R<Ref> {
    Ok(lang::delta_lang_ini(m))
}

/// C: `src/delta/delta_lang.c`, `delta_lang_ini_size`.
pub fn delta_lang_ini_size(m: &mut Machine) -> R<i32> {
    Ok(lang::delta_lang_ini_size(m))
}
