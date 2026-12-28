//! Translated from `delta.h`.

use crate::lang;
use crate::machine::{Machine, R};
use crate::mem::Ref;

pub fn vstmtbl(m: &mut Machine) -> R<Ref> {
    lang::delta_lang_now(m)?;
    Ok(lang::vstmtbl(m))
}

pub fn delta_globals(m: &mut Machine) -> R<Ref> {
    lang::delta_lang_now(m)?;
    Ok(lang::delta_globals(m))
}

pub fn delta_globals_n(m: &mut Machine) -> R<i32> {
    lang::delta_lang_now(m)?;
    Ok(lang::delta_globals_n(m))
}

pub fn delta_compounds(m: &mut Machine) -> R<Ref> {
    lang::delta_lang_now(m)?;
    Ok(lang::delta_compounds(m))
}

/// `e->get[f](rec)`
pub fn stmt_get(m: &mut Machine, e: Ref, f: i32, rec: Ref) -> R<Ref> {
    Ok(lang::stmt_get(m, e, f, rec))
}

/// `e->put[f](rec, value)`
pub fn stmt_put(m: &mut Machine, e: Ref, f: i32, rec: Ref, value: Ref) -> R<()> {
    lang::stmt_put(m, e, f, rec, value);
    Ok(())
}

pub fn lang_handle(index: usize) -> Ref {
    lang::LANG_HANDLE | index as i32
}

pub fn lang_index(m: &mut Machine, l: Ref) -> R<usize> {
    let index = (l & 0xffff) as usize;
    if (l as u32 & 0xff00_0000) != lang::LANG_HANDLE as u32 || index >= m.lang.loaded.len() {
        return Err(m.fault(format!("not the handle of a language: {l:#x}")));
    }
    Ok(index)
}

/// `delta_lang_now()`
pub fn delta_lang_now(m: &mut Machine) -> R<Ref> {
    Ok(lang_handle(lang::delta_lang_now(m)?))
}

/// `delta_lang_set(l)`
pub fn delta_lang_set(m: &mut Machine, l: Ref) -> R<Ref> {
    let new = if l == 0 { None } else { Some(lang_index(m, l)?) };
    Ok(lang::delta_lang_set(m, new).map_or(0, lang_handle))
}

/// `l->sizes()`
pub fn lang_sizes(m: &mut Machine, l: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::sizes(m, index);
    Ok(())
}

/// `l->link_new(d)`
pub fn lang_link_new(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::link_new(m, index, d);
    Ok(())
}

/// `l->link_delete(d)`
pub fn lang_link_delete(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::link_delete(m, index, d);
    Ok(())
}

/// `l->set_dict_new(d)`
pub fn lang_set_dict_new(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::set_dict_new(m, index, d);
    Ok(())
}

/// `l->set_dict_delete(d)`
pub fn lang_set_dict_delete(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::set_dict_delete(m, index, d);
    Ok(())
}

/// `l->act_dict_new(d)`
pub fn lang_act_dict_new(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::act_dict_new(m, index, d);
    Ok(())
}

/// `l->act_dict_delete(d)`
pub fn lang_act_dict_delete(m: &mut Machine, l: Ref, d: Ref) -> R<()> {
    let index = lang_index(m, l)?;
    lang::act_dict_delete(m, index, d);
    Ok(())
}

pub fn lang_proc(m: &mut Machine, l: Ref, name: &str, d: Ref) -> R<i32> {
    let index = lang_index(m, l)?;
    let Some(rule) = m.lang.loaded[index].0.rule_index(name) else {
        return Err(m.fault(format!("the language has no rule {name}")));
    };
    crate::interp::delta_run_rule(m, d, rule, &[d])
}
