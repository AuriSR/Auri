/* Writes a language of OpenEVV into one file, a pack, that Auri's engine reads
 * (crates/auri-eloquence-engine/src/lang/pack.rs). packs.py compiles it with the
 * C files of the language and runs it: the C compiler is what reads them, and
 * everything is taken from the language's own table, delta_language.
 *
 * What the table has functions for is found out by calling them:
 * - the readers and writers of the fields of a statement are each an offset in
 *   the record, and a writer's width: told by the address one gives, and by the
 *   bytes one changes;
 * - what sets a machine up for the language (link_new, set_dict_new,
 *   act_dict_new) runs on a small arena here, and what it wrote and asked for is
 *   read. The engine does it the way this program checks it is done.
 *
 * A pack is the mark "AURIELQ", the version (1), then sections: four letters, the
 * length, the contents. Numbers are little-endian; a text or an array has its
 * length before it. INFO the names, the number and the settings; RULE the
 * bytecode of the rules; SYMS the constants the rules name; STMT the statements;
 * GLOB the global variables; SETS the sets and the dictionaries; CODP the
 * characters; DICT whether there is a built-in dictionary (never); END.
 *
 *   -DTAG=enus        the language
 *   -DBASE=1          a language of the older source, from before the machine's
 *                     references were offsets, and without argument masks
 */

#define _GNU_SOURCE
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/mman.h>

#include "delta.h"
#include "delta_rules_c.h"
#include "pack.h"

/* evv_arena.h sends these to the arena. This file's own memory is the C library's. */
#undef malloc
#undef calloc
#undef realloc
#undef free
#undef strdup

#define CAT2(a, b) a##b
#define CAT(a, b)  CAT2(a, b)

extern delta_language CAT(delta_lang_, TAG);
void CAT(delta_lang_bind_, TAG)(void);

static void pack_fail(const char *what)
{
    fprintf(stderr, "pack: %s\n", what);
    exit(2);
}

/* ---- in place of what a language calls in the engine ------------------ */

unsigned char *evv_arena_base;
size_t         evv_arena_size;

#define ARENA_BYTES (1u << 22)
#ifdef BASE
/* In the older source a reference (32 bits) is an address itself, so the arena
   has to be below 4 GB. */
static unsigned char *arena;
static uintptr_t      arena_origin;

static void arena_open(void)
{
    uintptr_t at;

    for (at = 0x10000000u; at < 0x80000000u && arena == 0; at += 0x01000000u) {
        void *got = mmap((void *)at, ARENA_BYTES, PROT_READ | PROT_WRITE,
                         MAP_PRIVATE | MAP_ANONYMOUS | MAP_FIXED_NOREPLACE, -1, 0);

        if (got == (void *)at)
            arena = got;
        else if (got != MAP_FAILED)
            munmap(got, ARENA_BYTES);
    }
    if (arena == 0)
        pack_fail("no arena below 4 GB");
    arena_origin = 0;
}
#else
/* A reference is how far it is from the beginning of the arena. */
static unsigned char arena[ARENA_BYTES];
#define arena_origin ((uintptr_t)arena)
#endif
static size_t        arena_top = 16;

/* The byte a reference is to. */
static unsigned char *ref_at(int32_t ref)
{
    return (unsigned char *)(arena_origin + (uint32_t)ref);
}

/* The reference to a place in the arena. */
static size_t ref_of(const void *p)
{
    return (size_t)((uintptr_t)p - arena_origin);
}

typedef struct {
    size_t at;
    size_t bytes;
} alloc_rec;

static alloc_rec allocs[256];
static int       nallocs;
static size_t    frees[256];
static int       nfrees;

void *evv_arena_alloc(size_t n)
{
    size_t at = (arena_top + 15u) & ~(size_t)15u;

    if (at + n > ARENA_BYTES || nallocs >= 256)
        pack_fail("the arena is full");
    allocs[nallocs].at = ref_of(arena + at);
    allocs[nallocs].bytes = n;
    nallocs++;
    arena_top = at + (n ? n : 1);
    memset(arena + at, 0, n);
    return arena + at;
}

void evv_arena_free(void *p)
{
    if (p == 0)
        return;
    if (nfrees >= 256)
        pack_fail("too much is freed");
    frees[nfrees++] = ref_of(p);
}

int32_t evv_ref_checked(const void *p)
{
    const unsigned char *c = p;

    if (p == 0)
        return 0;
    if (c < arena || c >= arena + ARENA_BYTES)
        pack_fail("an address out of the arena");
    return (int32_t)ref_of(c);
}

static size_t alloc_bytes(int32_t ref)
{
    int i;

    for (i = 0; i < nallocs; i++)
        if (allocs[i].at == (size_t)ref)
            return allocs[i].bytes;
    pack_fail("an address that was not asked for");
    return 0;
}

typedef struct {
    const void *at;
    size_t      bytes;
} region_rec;

static region_rec regions[64];
static int        nregions;

void delta_low_region(const void *at, size_t bytes)
{
    if (nregions >= 64)
        pack_fail("too many regions");
    regions[nregions].at = at;
    regions[nregions].bytes = bytes;
    nregions++;
}

typedef struct {
    const void *what;
    size_t      bytes;
    int32_t     copy;
} copy_rec;

static copy_rec copies[64];
static int      ncopies;

void *delta_low_copy(const void *what, size_t bytes)
{
    void *p = evv_arena_alloc(bytes);

    memcpy(p, what, bytes);
    if (ncopies >= 64)
        pack_fail("too many copies");
    copies[ncopies].what = what;
    copies[ncopies].bytes = bytes;
    copies[ncopies].copy = evv_ref_checked(p);
    ncopies++;
    /* The copy does not count as memory asked for. */
    nallocs--;
    return p;
}

static const copy_rec *copy_of(int32_t ref)
{
    int i;

    for (i = 0; i < ncopies; i++)
        if (copies[i].copy == ref)
            return &copies[i];
    pack_fail("a table that was not copied");
    return 0;
}

void delta_delete(delta_state *d)
{
    (void)d;
    pack_fail("link_new called delta_delete");
}

/* ---- writing --------------------------------------------------------- */

static unsigned char *out;
static size_t         out_n, out_room;

static void put(const void *p, size_t n)
{
    if (out_n + n > out_room) {
        out_room = (out_n + n) * 2 + 65536;
        out = realloc(out, out_room);
        if (out == 0)
            pack_fail("no memory");
    }
    if (n)
        memcpy(out + out_n, p, n);
    out_n += n;
}

static void put_u8(unsigned v)
{
    unsigned char b = (unsigned char)v;

    put(&b, 1);
}

static void put_u32(uint32_t v)
{
    unsigned char b[4];

    b[0] = (unsigned char)v;
    b[1] = (unsigned char)(v >> 8);
    b[2] = (unsigned char)(v >> 16);
    b[3] = (unsigned char)(v >> 24);
    put(b, 4);
}

static void put_i32(int32_t v)
{
    put_u32((uint32_t)v);
}

static void put_i16(int v)
{
    unsigned char b[2];

    b[0] = (unsigned char)v;
    b[1] = (unsigned char)((unsigned)v >> 8);
    put(b, 2);
}

static void put_bytes(const void *p, size_t n)
{
    put_u32((uint32_t)n);
    put(p, n);
}

static void put_str(const char *s)
{
    if (s == 0)
        pack_fail("a text that is none");
    put_bytes(s, strlen(s));
}

/* A section: four letters, its length (written when it ends), its contents. */
static size_t section_at;

static void pack_begin(const char *tag)
{
    put(tag, 4);
    put_u32(0);
    section_at = out_n;
}

static void pack_end(void)
{
    uint32_t n = (uint32_t)(out_n - section_at);

    out[section_at - 4] = (unsigned char)n;
    out[section_at - 3] = (unsigned char)(n >> 8);
    out[section_at - 2] = (unsigned char)(n >> 16);
    out[section_at - 1] = (unsigned char)(n >> 24);
}

/* ---- the texts of the statements -------------------------------------- */

#define NO_STRING 0xffffffffu

static const char *strs[65536];
static unsigned    nstrs;

/* One pointer gets one number: fields that share a name in C share it in the pack. */
static uint32_t sid(const char *s)
{
    unsigned i;

    if (s == 0)
        return NO_STRING;
    for (i = 0; i < nstrs; i++)
        if (strs[i] == s)
            return i;
    if (nstrs >= 65536)
        pack_fail("too many texts");
    strs[nstrs] = s;
    return nstrs++;
}

/* ---- the sections ----------------------------------------------------- */

static const delta_language *L;

static void dump_info(void)
{
    pack_begin("INFO");
    put_str(L->tag);
    put_str(L->name);
    put_i32(L->id);
    put_str(L->library_name);
    put_i32(L->state_bytes);
#ifdef BASE
    put_u8(0);
#else
    put_u8(L->settings_on_change ? 1 : 0);
#endif
    put_bytes(L->ini, (size_t)L->ini_size);
    pack_end();
}

static void dump_rules(void)
{
    unsigned i;

    if (of_rule_entry_n != of_rule_argmask_n || of_rule_entry_n != of_rule_name_n)
        pack_fail("the tables of the entries differ in length");
    if ((int)of_rule_sym_n != L->rule_sym_count || (int)of_rule_n != L->rule_count)
        pack_fail("the number of rules or symbols");

    pack_begin("RULE");
    put_i32(L->rule_setjmp);
    put_i32(L->frame_max);
    put_bytes(L->rule_code, of_rule_code_bytes);
    put_u32(of_rule_imm_n);
    for (i = 0; i < of_rule_imm_n; i++)
        put_i32(L->rule_imm[i]);
    put_bytes(L->rule_map, of_rule_map_bytes);
    put_u32(of_rule_entry_n);
    for (i = 0; i < of_rule_entry_n; i++) {
        put_str(L->rule_entry_name[i]);
#ifdef BASE
        put_u32(0);
#else
        put_u32(L->rule_argmask[i]);
#endif
    }
    put_u32((uint32_t)L->rule_count);
    for (i = 0; i < (unsigned)L->rule_count; i++) {
        const delta_rule *r = &L->rules[i];

        put_str(r->name);
        put_str(r->object);
        put_i32(r->offset);
        put_i32(r->length);
        put_i32(r->frame);
        put_i32(r->pbase);
        put_i32(r->params);
        if (r->offset < 0 || r->length < 0
            || (unsigned)(r->offset + r->length) > of_rule_code_bytes)
            pack_fail("a rule reaches out of the bytecode");
    }
    pack_end();
}

typedef struct {
    const uint8_t *at;
    uint32_t       bytes;
} store_rec;

static store_rec stores[4096];
static unsigned  nstores;

static void dump_syms(void)
{
    const delta_store *s;
    unsigned           authored = 0, i, k;

    pack_begin("SYMS");
    for (s = L->const_store; s->at != 0; s++) {
        if (nstores >= 4096)
            pack_fail("too many stores");
        stores[nstores].at = s->at;
        stores[nstores].bytes = s->bytes;
        nstores++;
    }
    authored = nstores;
    for (s = L->authored_store; s->at != 0; s++) {
        if (nstores >= 4096)
            pack_fail("too many stores");
        stores[nstores].at = s->at;
        stores[nstores].bytes = s->bytes;
        nstores++;
    }

    put_u32(nstores);
    for (i = 0; i < nstores; i++) {
        put_u8(i >= authored);
        put_bytes(stores[i].at, stores[i].bytes);
    }

    /* Which store a symbol is in, as delta_low_at looks for it: the one it is within,
       or else one that ends there. */
    put_u32((uint32_t)L->rule_sym_count);
    for (i = 0; i < (unsigned)L->rule_sym_count; i++) {
        const uint8_t *p = L->rule_sym[i];
        int            found = -1;

        for (k = 0; k < nstores && found < 0; k++)
            if (p >= stores[k].at && p < stores[k].at + stores[k].bytes)
                found = (int)k;
        for (k = 0; k < nstores && found < 0; k++)
            if (p == stores[k].at + stores[k].bytes)
                found = (int)k;
        if (found < 0)
            pack_fail("a symbol is in no store");
        put_u32((uint32_t)found);
        put_u32((uint32_t)(p - stores[found].at));
    }
    pack_end();
}

static unsigned span_bytes(const of_span *list, const unsigned char *p)
{
    for (; list->p != 0; list++)
        if (list->p == p)
            return list->n;
    pack_fail("an array of unknown length");
    return 0;
}

static void dump_stmts(void)
{
    static unsigned char rec[4096];
    static unsigned char src[64];
    delta_stmt          *tab = L->stmtbl;
    unsigned             i, k;
    int                  f;
    size_t               strings_at, body_at, body_n;
    unsigned char       *body;
    int32_t             *after;

    after = malloc(sizeof(int32_t) * 2 * (of_nstmt + 1));
    if (after == 0)
        pack_fail("no memory");

    /* What `sizes` does: the stride and the length of the variants before it is
       called, and after. It may touch nothing else. */
    {
        delta_stmt *copy = malloc(sizeof(delta_stmt) * of_nstmt);

        if (copy == 0)
            pack_fail("no memory");
        memcpy(copy, tab, sizeof(delta_stmt) * of_nstmt);
        L->sizes();
        for (i = 0; i < of_nstmt; i++) {
            int32_t s = tab[i].stride, v = tab[i].varlen;

            tab[i].stride = copy[i].stride;
            tab[i].varlen = copy[i].varlen;
            if (memcmp(&tab[i], &copy[i], sizeof(delta_stmt)) != 0)
                pack_fail("`sizes` changed something else");
            after[2 * i] = s;
            after[2 * i + 1] = v;
        }
        free(copy);
    }

    /* The texts come before the statements, but are known only after them: the
       statements are written first and moved behind. */
    pack_begin("STMT");
    strings_at = out_n;
    body_at = out_n;

    put_u32(of_nstmt);
    for (i = 0; i < of_nstmt; i++) {
        const delta_stmt *e = &tab[i];

        put_u32(sid(e->name));
        put_i32(e->unknown_18);
        put_i32(e->unknown_1c);
        put_i32(e->nfields);
        put_i32(e->length);
        put_i32(e->stride);
        put_i32(e->varlen);
        put_i32(e->whole_token);
        put_u8(e->marks[0]);
        put_u8(e->marks[1]);
        put_u8(e->walkable);
        put_u8(e->pad_37);
        put_i32(e->gen_sel);
        put_i32(e->unknown_3c);
        put_i32(after[2 * i]);
        put_i32(after[2 * i + 1]);

        if (e->deflt == 0)
            pack_fail("a statement without a default");
        put_bytes(e->deflt, span_bytes(of_deflts, e->deflt));
        if (e->variants != 0) {
            put_u8(1);
            put_bytes(e->variants, span_bytes(of_variants, e->variants));
        } else {
            put_u8(0);
            put_u32(0);
        }

        if (e->fields == 0 || e->get == 0 || e->put == 0)
            pack_fail("a statement without fields");
        for (f = 0; f < e->nfields; f++) {
            const delta_fielddesc *d = &e->fields[f];
            unsigned               off = 0, width = 0, first = 0;
            int                    seen = 0;

            put_u32(sid(d->name));
            put_u32(sid(d->format));
            put_u8(d->values != 0);
            put_i32(d->unknown_0c);
            put_i16(d->nvalues);
            put_i16(d->kind);
            put_u8((unsigned char)d->flag);
            put_u8((unsigned char)d->pad_15[0]);
            put_u8((unsigned char)d->pad_15[1]);
            put_u8((unsigned char)d->pad_15[2]);
            if (d->values != 0)
                for (k = 0; k < (unsigned)d->nvalues; k++)
                    put_u32(sid(((const char *const *)d->values)[k]));

            /* The reader: an offset in the record. */
            off = (unsigned)((unsigned char *)e->get[f](rec) - rec);
            if (off >= sizeof rec)
                pack_fail("a reader points out of the record");
            put_u32(off);

            /* The writer: which bytes it changes. */
            memset(rec, 0xaa, sizeof rec);
            memset(src, 0x55, sizeof src);
            e->put[f](rec, src);
            for (k = 0; k < sizeof rec; k++)
                if (rec[k] == 0x55) {
                    if (!seen) {
                        first = k;
                        seen = 1;
                    } else if (k != first + width) {
                        pack_fail("a writer wrote bytes apart");
                    }
                    width++;
                } else if (rec[k] != 0xaa) {
                    pack_fail("a writer wrote something else");
                }
            if (!seen)
                pack_fail("a writer wrote nothing");
            put_u32(first);
            put_u32(width);
        }
    }

    /* Now the texts, before the statements. */
    body_n = out_n - body_at;
    body = malloc(body_n ? body_n : 1);
    if (body == 0)
        pack_fail("no memory");
    memcpy(body, out + body_at, body_n);
    out_n = strings_at;
    put_u32(nstrs);
    for (i = 0; i < nstrs; i++)
        put_str(strs[i]);
    put(body, body_n);
    free(body);
    free(after);
    pack_end();
}

static void dump_globals(void)
{
    int32_t i, ncompound = 0;

    pack_begin("GLOB");
    put_u32((uint32_t)L->globals_n);
    for (i = 0; i < L->globals_n; i++) {
        put_u8((unsigned char)L->globals[i]);
        if (L->globals[i] == DG_COMPOUND)
            ncompound++;
    }
    put_u32((uint32_t)ncompound);
    for (i = 0; i < ncompound; i++) {
        put_i32(L->compounds[i].init);
        put_i32(L->compounds[i].bytes);
    }
    pack_end();
}

static int region_seen(const void *at, size_t bytes)
{
    int i;

    for (i = 0; i < nregions; i++)
        if (regions[i].at == at && regions[i].bytes == bytes)
            return 1;
    return 0;
}

static void dump_sets(void)
{
    delta_state     st, want;
    const copy_rec *c;
    unsigned        i;
    size_t          fence_chars, fence_index, fence_marks, sets, act;

    memset(&st, 0, sizeof st);
    evv_arena_base = arena;
    evv_arena_size = ARENA_BYTES;

    L->link_new(&st);
    L->set_dict_new(&st);
    L->act_dict_new(&st);

    if (nallocs != 5)
        pack_fail("link_new asked for memory other than five times");
    if (st.fence_chars != st.fence_chars_base || st.fence_index != st.fence_index_base
        || st.fence_marks != st.fence_marks_base)
        pack_fail("the bases of the fences differ");
    fence_chars = alloc_bytes(st.fence_chars);
    fence_index = alloc_bytes(st.fence_index);
    fence_marks = alloc_bytes(st.fence_marks);
    sets = alloc_bytes(st.sets);
    act = alloc_bytes(st.act_table);
    /* The engine asks in this order too. */
    if (allocs[0].at != (size_t)st.fence_chars || allocs[1].at != (size_t)st.fence_index
        || allocs[2].at != (size_t)st.fence_marks || allocs[3].at != (size_t)st.sets
        || allocs[4].at != (size_t)st.act_table)
        pack_fail("link_new asked for memory in another order");

    /* Nothing may be written but the fields that are known. */
    memset(&want, 0, sizeof want);
    want.fence_room = st.fence_room;
    want.fence_chars = want.fence_chars_base = st.fence_chars;
    want.fence_index = want.fence_index_base = st.fence_index;
    want.fence_marks = want.fence_marks_base = st.fence_marks;
    want.nstmts = st.nstmts;
    want.lang_a = st.lang_a;
    want.lang_b = st.lang_b;
    want.lfnames = st.lfnames;
    want.nlfnames = st.nlfnames;
    want.nsets = st.nsets;
    want.dictfile = st.dictfile;
    want.nactions = st.nactions;
    want.sets = st.sets;
    want.act_table = st.act_table;
    want.set_store = st.set_store;
    want.act_store = st.act_store;
    if (memcmp(&st, &want, sizeof st) != 0)
        pack_fail("a field that is not known was written");

    /* The tables have to be this language's own. */
    c = copy_of(st.lfnames);
    if (c->what != (const void *)of_lfnames
        || c->bytes != of_lfnames_n * sizeof(const char *)
        || st.nlfnames != of_lfnames_n)
        pack_fail("lfnames is another array");
    c = copy_of(st.dictfile);
    if (c->what != (const void *)of_dictfile || c->bytes != of_dictfile_bytes)
        pack_fail("dictfile is another text");
    c = copy_of(st.set_store);
    if (c->what != (const void *)of_setent_all
        || c->bytes != of_setent_all_n * sizeof(const unsigned char *))
        pack_fail("set_store is another array");
    c = copy_of(st.act_store);
    if (c->what != (const void *)of_actent_all
        || c->bytes != of_actent_all_n * sizeof(const unsigned char *))
        pack_fail("act_store is another array");
    if (!region_seen(of_setent_store.p, of_setent_store.n)
        || !region_seen(of_actent_store.p, of_actent_store.n) || nregions != 2)
        pack_fail("the stores of the sets and actions");
    if (memcmp(ref_at(st.sets), of_set_table.p, of_set_table.n) != 0 || sets < of_set_table.n
        || memcmp(ref_at(st.act_table), of_act_table.p, of_act_table.n) != 0
        || act < of_act_table.n)
        pack_fail("the tables of the sets and actions were not copied");
    if ((unsigned)st.nsets != of_setent_all_n || (unsigned)st.nactions != of_actent_all_n)
        pack_fail("the number of sets or actions");
    if (of_set_table.n != (unsigned)st.nsets * 0x24
        || of_act_table.n != (unsigned)st.nactions * 0x28)
        pack_fail("the size of a set (0x24) or an action (0x28)");
    if (st.nstmts != of_nstmt)
        pack_fail("the number of statements");

    pack_begin("SETS");
    put_u8(st.fence_room);
    put_u32((uint32_t)fence_chars);
    put_u32((uint32_t)fence_index);
    put_u32((uint32_t)fence_marks);
    put_u8(st.nstmts);
    put_i16(st.lang_a);
    put_i16(st.lang_b);
    put_u8(st.nlfnames);
    put_i16(st.nsets);
    put_i16(st.nactions);
    put_u32((uint32_t)sets);
    put_u32((uint32_t)act);
    put_bytes(of_set_table.p, of_set_table.n);
    put_bytes(of_act_table.p, of_act_table.n);
    put_bytes(of_setent_store.p, of_setent_store.n);
    put_u32(of_setent_all_n);
    for (i = 0; i < of_setent_all_n; i++) {
        size_t off = (size_t)(of_setent_all[i] - of_setent_store.p);

        if (off > of_setent_store.n)
            pack_fail("a set points out of its store");
        put_u32((uint32_t)off);
    }
    put_bytes(of_actent_store.p, of_actent_store.n);
    put_u32(of_actent_all_n);
    for (i = 0; i < of_actent_all_n; i++) {
        size_t off = (size_t)(of_actent_all[i] - of_actent_store.p);

        if (off > of_actent_store.n)
            pack_fail("an action points out of its store");
        put_u32((uint32_t)off);
    }
    put_u32(of_lfnames_n);
    for (i = 0; i < of_lfnames_n; i++)
        put_str(of_lfnames[i]);
    put_str(of_dictfile);
    pack_end();

    /* What takes it down, as the engine does it. */
    want = st;
    L->act_dict_delete(&st);
    want.act_store = 0;
    if (memcmp(&st, &want, sizeof st) != 0)
        pack_fail("act_dict_delete did something else");
    L->set_dict_delete(&st);
    want.set_store = 0;
    if (memcmp(&st, &want, sizeof st) != 0)
        pack_fail("set_dict_delete did something else");
    {
        size_t order[5];

        order[0] = (size_t)st.fence_index_base;
        order[1] = (size_t)st.fence_chars_base;
        order[2] = (size_t)st.fence_marks_base;
        order[3] = (size_t)st.sets;
        order[4] = (size_t)st.act_table;
        L->link_delete(&st);
        want.fence_index_base = 0;
        want.fence_chars_base = 0;
        want.fence_marks_base = 0;
        want.sets = 0;
        want.act_table = 0;
        if (memcmp(&st, &want, sizeof st) != 0)
            pack_fail("link_delete wrote something else");
        if (nfrees != 5 || memcmp(frees, order, sizeof order) != 0)
            pack_fail("link_delete freed in another order");
    }
}

static void dump_codepoints(void)
{
    int32_t i;

    pack_begin("CODP");
    put_u32((uint32_t)L->codepoints_n);
    for (i = 0; i < L->codepoints_n; i++) {
        put_u32(L->codepoints[i].cp);
        put_u8(L->codepoints[i].byte);
    }
    pack_end();
}

static void dump_dict(void)
{
#ifndef BASE
    const delta_builtin_dict *b = L->builtin_dict;

    /* Every language has one since then; those taken from there, an empty one. */
    if (b != 0 && (b->count[0] != 0 || b->count[1] != 0 || b->count[2] != 0 || b->split != 0))
        pack_fail("words in the built-in dictionary, which the engine does not read");
#endif
    pack_begin("DICT");
    put_u8(0);
    pack_end();
}

int main(int argc, char **argv)
{
    FILE *f;

    if (argc != 2) {
        fprintf(stderr, "usage: pack FILE\n");
        return 2;
    }

#ifdef BASE
    arena_open();
#endif
    CAT(delta_lang_bind_, TAG)();
    L = &CAT(delta_lang_, TAG);

    put("AURIELQ\001", 8);
    dump_info();
    dump_rules();
    dump_syms();
    dump_stmts();
    dump_globals();
    dump_sets();
    dump_codepoints();
    dump_dict();
    pack_begin("END\0");
    pack_end();

    f = fopen(argv[1], "wb");
    if (f == 0 || fwrite(out, 1, out_n, f) != out_n || fclose(f) != 0)
        pack_fail("the pack could not be written");
    return 0;
}
