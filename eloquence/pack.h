/* What pack.c is told of the arrays of a language: their lengths are known only
   in the files they are in (`sizeof`), so packs.py writes a small file around
   each, which tells them by these names. */

#ifndef AURI_PACK_H
#define AURI_PACK_H

#include <stddef.h>
#include <stdint.h>

typedef struct {
    const unsigned char *p;
    unsigned             n;
} of_span;

/* delta_rules_LANGUAGE.c */
extern const unsigned of_rule_code_bytes;
extern const unsigned of_rule_imm_n;
extern const unsigned of_rule_map_bytes;
extern const unsigned of_rule_entry_n;
extern const unsigned of_rule_argmask_n;
extern const unsigned of_rule_name_n;
extern const unsigned of_rule_sym_n;
extern const unsigned of_rule_n;

/* delta_link_LANGUAGE.c */
extern const unsigned of_nstmt;
extern const of_span of_variants[];   /* ends with {0,0} */
extern const of_span of_deflts[];     /* ends with {0,0} */

/* delta_sets_LANGUAGE.c */
extern const of_span              of_set_table;
extern const of_span              of_act_table;
extern const of_span              of_setent_store;
extern const of_span              of_actent_store;
extern const unsigned char *const *of_setent_all;
extern const unsigned              of_setent_all_n;
extern const unsigned char *const *of_actent_all;
extern const unsigned              of_actent_all_n;
extern const char *const          *of_lfnames;
extern const unsigned              of_lfnames_n;
extern const char                 *of_dictfile;
extern const unsigned              of_dictfile_bytes;

#endif
