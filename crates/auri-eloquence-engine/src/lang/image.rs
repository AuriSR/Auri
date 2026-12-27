//! Translated from `src/delta/delta_low.c`.

use super::{codepoint, compound_decl, fielddesc, stmt, LangImage, Language, GET_HANDLE, NO_STRING, PUT_HANDLE};
use crate::mem::{Mem, Ref};

/// `ROUND16` (delta_low.c)
fn round16(len: usize) -> usize {
    (len + 15) & !15
}

fn place(mem: &mut Mem, bytes: &[u8]) -> Ref {
    let at = mem.alloc(bytes.len());
    mem.write(at, bytes);
    at
}

fn place_strings(mem: &mut Mem, strings: &[Vec<u8>], terminated: bool) -> Ref {
    let slots = strings.len() + usize::from(terminated);
    let table = mem.alloc(slots * 4);
    for (index, text) in strings.iter().enumerate() {
        let at = mem.strdup(text);
        mem.set_i32(table + 4 * index as i32, at);
    }
    table
}

fn place_entries(mem: &mut Mem, store: &[u8], offsets: &[u32]) -> (Ref, Ref) {
    let base = mem.alloc(round16(store.len()));
    mem.write(base, store);
    let all = mem.alloc(offsets.len() * 4);
    for (index, &offset) in offsets.iter().enumerate() {
        mem.set_i32(all + 4 * index as i32, base.wrapping_add(offset as i32));
    }
    (base, all)
}

fn string_ref(strings: &[Ref], id: u32) -> Ref {
    if id == NO_STRING {
        return 0;
    }
    strings.get(id as usize).copied().unwrap_or(0)
}

fn place_statements(lang: &Language, mem: &mut Mem, strings: &[Ref]) -> Ref {
    let table = mem.alloc(lang.stmts.len() * stmt::SIZE as usize);
    for (index, each) in lang.stmts.iter().enumerate() {
        let e = table + index as i32 * stmt::SIZE;
        let nfields = each.fields.len();

        let fields = mem.alloc(nfields * fielddesc::SIZE as usize);
        let get = mem.alloc(nfields * 4);
        let put = mem.alloc(nfields * 4);
        for (f, field) in each.fields.iter().enumerate() {
            let d = fields + f as i32 * fielddesc::SIZE;
            mem.set_i32(d + fielddesc::NAME, string_ref(strings, field.name));
            mem.set_i32(d + fielddesc::FORMAT, string_ref(strings, field.format));
            let values = match &field.values {
                Some(values) => {
                    let list = mem.alloc(values.len() * 4);
                    for (k, &id) in values.iter().enumerate() {
                        mem.set_i32(list + 4 * k as i32, string_ref(strings, id));
                    }
                    list
                }
                None => 0,
            };
            mem.set_i32(d + fielddesc::VALUES, values);
            mem.set_i32(d + fielddesc::UNKNOWN_0C, field.unknown_0c);
            mem.set_i16(d + fielddesc::NVALUES, field.nvalues);
            mem.set_i16(d + fielddesc::KIND, field.kind);
            mem.set_i8(d + fielddesc::FLAG, field.flag);
            mem.write(d + fielddesc::PAD_15, &field.pad);

            mem.set_i32(get + 4 * f as i32, GET_HANDLE | field.get_offset as i32);
            mem.set_i32(put + 4 * f as i32, PUT_HANDLE | ((field.put_width as i32) << 16) | field.put_offset as i32);
        }

        mem.set_i32(e + stmt::NAME, string_ref(strings, each.name));
        mem.set_i32(e + stmt::FIELDS, fields);
        mem.set_i32(e + stmt::GET, get);
        mem.set_i32(e + stmt::PUT, put);
        let variants = each.variants.as_deref().map_or(0, |bytes| place(mem, bytes));
        mem.set_i32(e + stmt::VARIANTS, variants);
        let deflt = place(mem, &each.deflt);
        mem.set_i32(e + stmt::DEFLT, deflt);
        mem.set_i32(e + stmt::UNKNOWN_18, each.unknown_18);
        mem.set_i32(e + stmt::UNKNOWN_1C, each.unknown_1c);
        mem.set_i32(e + stmt::NFIELDS, each.nfields);
        mem.set_i32(e + stmt::LENGTH, each.length);
        mem.set_i32(e + stmt::STRIDE, each.stride);
        mem.set_i32(e + stmt::VARLEN, each.varlen);
        mem.set_i32(e + stmt::WHOLE_TOKEN, each.whole_token);
        mem.write(e + stmt::MARKS, &each.marks);
        mem.set_u8(e + stmt::WALKABLE, each.walkable);
        mem.set_u8(e + stmt::PAD_37, each.pad_37);
        mem.set_i32(e + stmt::GEN_SEL, each.gen_sel);
        mem.set_i32(e + stmt::UNKNOWN_3C, each.unknown_3c);
    }
    table
}

pub(super) fn bind(lang: &Language, mem: &mut Mem) -> LangImage {
    let stores: Vec<(Ref, u32)> = lang
        .stores
        .iter()
        .map(|store| {
            let at = mem.alloc(round16(store.bytes.len()));
            mem.write(at, &store.bytes);
            (at, store.bytes.len() as u32)
        })
        .collect();
    let sym_ref = lang.syms.iter().map(|&(store, offset)| stores.get(store as usize).map_or(0, |&(at, _)| at.wrapping_add(offset as i32))).collect();

    let strings: Vec<Ref> = lang.strings.iter().map(|text| mem.strdup(text)).collect();
    let stmtbl = place_statements(lang, mem, &strings);

    let globals = mem.alloc(lang.globals.len());
    for (index, &kind) in lang.globals.iter().enumerate() {
        mem.set_i8(globals + index as i32, kind);
    }
    let compounds = mem.alloc(lang.compounds.len() * compound_decl::SIZE as usize);
    for (index, &(init, bytes)) in lang.compounds.iter().enumerate() {
        let c = compounds + index as i32 * compound_decl::SIZE;
        mem.set_i32(c + compound_decl::INIT, init);
        mem.set_i32(c + compound_decl::BYTES, bytes);
    }

    let (setent_store, setent_all) = place_entries(mem, &lang.setent_store, &lang.setent_all);
    let (actent_store, actent_all) = place_entries(mem, &lang.actent_store, &lang.actent_all);
    let lfnames = place_strings(mem, &lang.lfnames, false);
    let dictfile = mem.strdup(&lang.dictfile);

    let codepoints = mem.alloc((lang.codepoints.len() + 1) * codepoint::SIZE as usize);
    for (index, &(cp, byte)) in lang.codepoints.iter().enumerate() {
        let c = codepoints + index as i32 * codepoint::SIZE;
        mem.set_u32(c + codepoint::CP, cp);
        mem.set_u8(c + codepoint::BYTE, byte);
    }

    LangImage {
        sym_ref,
        stores,
        strings,
        stmtbl,
        nstmts: lang.stmts.len() as i32,
        globals,
        globals_n: lang.globals.len() as i32,
        compounds,
        compounds_n: lang.compounds.len() as i32,
        setent_store,
        setent_all,
        actent_store,
        actent_all,
        lfnames,
        dictfile,
        codepoints,
        codepoints_n: lang.codepoints.len() as i32,
        tag: mem.strdup(lang.tag.as_bytes()),
        name: mem.strdup(lang.name.as_bytes()),
        library_name: mem.strdup(lang.library_name.as_bytes()),
    }
}
