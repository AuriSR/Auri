//! Translated from `src/delta/delta.h`.

/// `delta_tpos` (delta.h)
pub mod tpos {
    /// `int32_t node`
    pub const NODE: i32 = 0x0000;
    /// `int8_t field`
    pub const FIELD: i32 = 0x0004;
    /// `int32_t offset`
    pub const OFFSET: i32 = 0x0008;
    /// `uint8_t flags`
    pub const FLAGS: i32 = 0x000c;
    pub const SIZE: i32 = 0x0010;
}

/// `delta_actrec` (delta.h)
pub mod actrec {
    /// `int32_t unknown_00`
    pub const UNKNOWN_00: i32 = 0x0000;
    /// `uint8_t[8] tags`
    pub const TAGS: i32 = 0x0010;
    pub const TAGS_LEN: i32 = 8;
    /// `uint8_t testing`
    pub const TESTING: i32 = 0x0018;
    /// `evv_ref back`
    pub const BACK: i32 = 0x001c;
    /// `evv_ref top`
    pub const TOP: i32 = 0x0020;
    /// `evv_ref vbot`
    pub const VBOT: i32 = 0x0024;
    /// `uint8_t fence_count`
    pub const FENCE_COUNT: i32 = 0x0028;
    /// `evv_ref err_jmp`
    pub const ERR_JMP: i32 = 0x002c;
    /// `uint8_t[8] scan`
    pub const SCAN: i32 = 0x0030;
    pub const SCAN_LEN: i32 = 8;
    /// `delta_tpos lpta`
    pub const LPTA: i32 = 0x0038;
    /// `delta_tpos rpta`
    pub const RPTA: i32 = 0x0048;
    /// `uint8_t compared_equal`
    pub const COMPARED_EQUAL: i32 = 0x0058;
    /// `uint8_t names_depth`
    pub const NAMES_DEPTH: i32 = 0x0059;
    pub const SIZE: i32 = 0x005c;
}

/// `delta_rule_block` (delta.h)
pub mod rule_block {
    /// `delta_actrec rec`
    pub const REC: i32 = 0x0000;
    /// `uint8_t[64] landing`
    pub const LANDING: i32 = 0x005c;
    pub const LANDING_LEN: i32 = 64;
    /// `uint8_t[3][12] fence`
    pub const FENCE: i32 = 0x009c;
    pub const FENCE_LEN: i32 = 36;
    pub const SIZE: i32 = 0x00c0;
}

/// `delta_operand` (delta.h)
pub mod operand {
    /// `void * ptr`
    pub const PTR: i32 = 0x0000;
    /// `int16_t kind`
    pub const KIND: i32 = 0x0004;
    /// `int8_t flag`
    pub const FLAG: i32 = 0x0006;
    pub const SIZE: i32 = 0x0008;
}

/// `delta_gencell` (delta.h)
pub mod gencell {
    /// `int32_t value`
    pub const VALUE: i32 = 0x0000;
    /// `uint8_t time`
    pub const TIME: i32 = 0x0004;
    /// `uint8_t nparams`
    pub const NPARAMS: i32 = 0x0005;
    /// `evv_ref params`
    pub const PARAMS: i32 = 0x0008;
    /// `uint8_t flags`
    pub const FLAGS: i32 = 0x000c;
    pub const SIZE: i32 = 0x0010;
}

/// `delta_seqctl` (delta.h)
pub mod seqctl {
    /// `int8_t kind`
    pub const KIND: i32 = 0x0000;
    /// `int32_t flag`
    pub const FLAG: i32 = 0x0004;
    /// `int32_t start`
    pub const START: i32 = 0x0008;
    /// `int32_t cur`
    pub const CUR: i32 = 0x000c;
    pub const SIZE: i32 = 0x0010;
}

/// `delta_seg` (delta.h)
pub mod seg {
    /// `evv_ref prev`
    pub const PREV: i32 = 0x0000;
    /// `int32_t used`
    pub const USED: i32 = 0x0004;
    /// `int32_t live`
    pub const LIVE: i32 = 0x0008;
    /// `evv_ref block`
    pub const BLOCK: i32 = 0x000c;
    /// `evv_ref end`
    pub const END: i32 = 0x0010;
    /// `evv_ref next`
    pub const NEXT: i32 = 0x0014;
    pub const SIZE: i32 = 0x0018;
}

/// `delta_mark` (delta.h)
pub mod mark {
    /// `evv_ref pos`
    pub const POS: i32 = 0x0000;
    /// `evv_ref seg`
    pub const SEG: i32 = 0x0004;
    /// `int32_t unused`
    pub const UNUSED: i32 = 0x0008;
    /// `int32_t used`
    pub const USED: i32 = 0x000c;
    /// `int32_t live`
    pub const LIVE: i32 = 0x0010;
    pub const SIZE: i32 = 0x0014;
}

/// `delta_stack` (delta.h)
pub mod stack {
    /// `int32_t spine_l`
    pub const SPINE_L: i32 = 0x0000;
    /// `int32_t spine_r`
    pub const SPINE_R: i32 = 0x0004;
    /// `delta_seqctl[3] runs`
    pub const RUNS: i32 = 0x0008;
    pub const RUNS_LEN: i32 = 3;
    /// `evv_ref mark_fld`
    pub const MARK_FLD: i32 = 0x0038;
    /// `int16_t mark_kind`
    pub const MARK_KIND: i32 = 0x003c;
    /// `uint8_t mark_flag`
    pub const MARK_FLAG: i32 = 0x003e;
    /// `int32_t del_from`
    pub const DEL_FROM: i32 = 0x0040;
    /// `int32_t del_to`
    pub const DEL_TO: i32 = 0x0044;
    /// `int32_t del_left`
    pub const DEL_LEFT: i32 = 0x0048;
    /// `int32_t del_right`
    pub const DEL_RIGHT: i32 = 0x004c;
    /// `int8_t del_field`
    pub const DEL_FIELD: i32 = 0x0050;
    /// `evv_ref nsq_fields`
    pub const NSQ_FIELDS: i32 = 0x005c;
    /// `evv_ref sync_map`
    pub const SYNC_MAP: i32 = 0x006c;
    /// `int32_t sync_next`
    pub const SYNC_NEXT: i32 = 0x0070;
    /// `int32_t ctxt_arg`
    pub const CTXT_ARG: i32 = 0x0084;
    /// `int32_t ctxt_cleared`
    pub const CTXT_CLEARED: i32 = 0x0088;
    /// `int32_t sync_size`
    pub const SYNC_SIZE: i32 = 0x0094;
    /// `int32_t unknown_98`
    pub const UNKNOWN_98: i32 = 0x0098;
    /// `int32_t unknown_9c`
    pub const UNKNOWN_9C: i32 = 0x009c;
    /// `evv_ref names`
    pub const NAMES: i32 = 0x00a0;
    /// `int8_t names_depth`
    pub const NAMES_DEPTH: i32 = 0x00a4;
    /// `int32_t size_a8`
    pub const SIZE_A8: i32 = 0x00a8;
    /// `int32_t size_ac`
    pub const SIZE_AC: i32 = 0x00ac;
    /// `int32_t size_b0`
    pub const SIZE_B0: i32 = 0x00b0;
    /// `int32_t ca_size`
    pub const CA_SIZE: i32 = 0x00b4;
    /// `int32_t size_b8`
    pub const SIZE_B8: i32 = 0x00b8;
    /// `int32_t boa_size`
    pub const BOA_SIZE: i32 = 0x00bc;
    /// `int32_t list_fld`
    pub const LIST_FLD: i32 = 0x00c0;
    /// `int32_t list_val`
    pub const LIST_VAL: i32 = 0x00c4;
    /// `int8_t vals_stm`
    pub const VALS_STM: i32 = 0x00c8;
    /// `int32_t vals_fld`
    pub const VALS_FLD: i32 = 0x00cc;
    /// `evv_ref vals_str`
    pub const VALS_STR: i32 = 0x00d0;
    /// `int32_t vals_at`
    pub const VALS_AT: i32 = 0x00d4;
    /// `int32_t vals_dashes`
    pub const VALS_DASHES: i32 = 0x00d8;
    /// `evv_ref undefined_text`
    pub const UNDEFINED_TEXT: i32 = 0x00dc;
    /// `int32_t ctxt_done`
    pub const CTXT_DONE: i32 = 0x00e0;
    /// `evv_ref ctxt_a`
    pub const CTXT_A: i32 = 0x00e4;
    /// `evv_ref ctxt_b`
    pub const CTXT_B: i32 = 0x00e8;
    /// `evv_ref ctxt_c`
    pub const CTXT_C: i32 = 0x00ec;
    /// `evv_ref ctxt_d`
    pub const CTXT_D: i32 = 0x00f0;
    /// `evv_ref ctxt_e`
    pub const CTXT_E: i32 = 0x00f4;
    /// `evv_ref ctxt_f`
    pub const CTXT_F: i32 = 0x00f8;
    /// `evv_ref saved_spine`
    pub const SAVED_SPINE: i32 = 0x00fc;
    /// `char[70] line`
    pub const LINE: i32 = 0x0100;
    pub const LINE_LEN: i32 = 70;
    /// `uint8_t save_stream`
    pub const SAVE_STREAM: i32 = 0x0146;
    /// `evv_ref save_file`
    pub const SAVE_FILE: i32 = 0x0148;
    /// `char[100] save_name`
    pub const SAVE_NAME: i32 = 0x0150;
    pub const SAVE_NAME_LEN: i32 = 100;
    /// `evv_ref expr_l`
    pub const EXPR_L: i32 = 0x01bc;
    /// `evv_ref expr_r`
    pub const EXPR_R: i32 = 0x01c0;
    /// `evv_ref dur_cache_a`
    pub const DUR_CACHE_A: i32 = 0x01c4;
    /// `evv_ref dur_cache_b`
    pub const DUR_CACHE_B: i32 = 0x01c8;
    /// `evv_ref dur_cache_c`
    pub const DUR_CACHE_C: i32 = 0x01cc;
    /// `int32_t left_stamp`
    pub const LEFT_STAMP: i32 = 0x01d0;
    /// `int32_t left_next`
    pub const LEFT_NEXT: i32 = 0x01d4;
    /// `int32_t[50] left_a`
    pub const LEFT_A: i32 = 0x01d8;
    pub const LEFT_A_LEN: i32 = 50;
    /// `int32_t[50] left_b`
    pub const LEFT_B: i32 = 0x02a0;
    pub const LEFT_B_LEN: i32 = 50;
    /// `int32_t[50] left_ans`
    pub const LEFT_ANS: i32 = 0x0368;
    pub const LEFT_ANS_LEN: i32 = 50;
    /// `int32_t[50] left_hits`
    pub const LEFT_HITS: i32 = 0x0430;
    pub const LEFT_HITS_LEN: i32 = 50;
    /// `evv_ref top`
    pub const TOP: i32 = 0x04f8;
    /// `evv_ref limit`
    pub const LIMIT: i32 = 0x04fc;
    /// `evv_ref heap_first`
    pub const HEAP_FIRST: i32 = 0x0500;
    /// `evv_ref seg`
    pub const SEG: i32 = 0x0504;
    /// `evv_ref heap_cur`
    pub const HEAP_CUR: i32 = 0x0508;
    /// `evv_ref vbot`
    pub const VBOT: i32 = 0x050c;
    /// `evv_ref walk`
    pub const WALK: i32 = 0x0510;
    /// `int32_t seg_size`
    pub const SEG_SIZE: i32 = 0x0514;
    /// `evv_ref base`
    pub const BASE: i32 = 0x0518;
    /// `delta_mark[10] marks`
    pub const MARKS: i32 = 0x051c;
    pub const MARKS_LEN: i32 = 10;
    /// `int32_t free_count`
    pub const FREE_COUNT: i32 = 0x05e4;
    /// `evv_ref free_segs`
    pub const FREE_SEGS: i32 = 0x05e8;
    pub const SIZE: i32 = 0x0664;
}

/// `delta_vars` (delta.h)
pub mod vars {
    /// `int32_t ptr_count`
    pub const PTR_COUNT: i32 = 0x0000;
    /// `int32_t[999] ptr_stack`
    pub const PTR_STACK: i32 = 0x0004;
    pub const PTR_STACK_LEN: i32 = 999;
    /// `int32_t active_record`
    pub const ACTIVE_RECORD: i32 = 0x0fa4;
    /// `int32_t error_thrown`
    pub const ERROR_THROWN: i32 = 0x0fa8;
    /// `evv_ref err_jmp`
    pub const ERR_JMP: i32 = 0x0fac;
    /// `uint8_t return_code`
    pub const RETURN_CODE: i32 = 0x0fb0;
    /// `evv_ref gen_stmt`
    pub const GEN_STMT: i32 = 0x0fb4;
    /// `int32_t loop_tag`
    pub const LOOP_TAG: i32 = 0x0fc0;
    /// `int32_t test_tag`
    pub const TEST_TAG: i32 = 0x0fc4;
    /// `int32_t scan_ptr`
    pub const SCAN_PTR: i32 = 0x0fcc;
    /// `uint8_t scan_field`
    pub const SCAN_FIELD: i32 = 0x0fd0;
    /// `uint8_t scan_rev`
    pub const SCAN_REV: i32 = 0x0fd1;
    /// `uint8_t scan_held`
    pub const SCAN_HELD: i32 = 0x0fd2;
    /// `int8_t testing`
    pub const TESTING: i32 = 0x0fd4;
    /// `int32_t running`
    pub const RUNNING: i32 = 0x0fd8;
    /// `evv_ref back`
    pub const BACK: i32 = 0x0fdc;
    /// `int8_t compared_equal`
    pub const COMPARED_EQUAL: i32 = 0x0fe0;
    /// `int8_t fence_count`
    pub const FENCE_COUNT: i32 = 0x0fe1;
    /// `delta_gencell gen_now`
    pub const GEN_NOW: i32 = 0x0fe4;
    /// `delta_gencell gen_done`
    pub const GEN_DONE: i32 = 0x0ff4;
    /// `uint8_t gen_len`
    pub const GEN_LEN: i32 = 0x1004;
    /// `uint8_t gen_nparams`
    pub const GEN_NPARAMS: i32 = 0x1005;
    /// `uint8_t scratch_b`
    pub const SCRATCH_B: i32 = 0x1006;
    /// `int32_t scratch_l`
    pub const SCRATCH_L: i32 = 0x100c;
    /// `int16_t scratch_s`
    pub const SCRATCH_S: i32 = 0x1022;
    /// `evv_ref gen_at`
    pub const GEN_AT: i32 = 0x1030;
    /// `delta_operand_at gen_src`
    pub const GEN_SRC: i32 = 0x106c;
    /// `delta_operand_at gen_dst`
    pub const GEN_DST: i32 = 0x1074;
    /// `int32_t ctx_both`
    pub const CTX_BOTH: i32 = 0x1120;
    /// `int32_t relink`
    pub const RELINK: i32 = 0x1124;
    /// `evv_ref nsq_marks`
    pub const NSQ_MARKS: i32 = 0x116c;
    /// `int32_t unknown_1170`
    pub const UNKNOWN_1170: i32 = 0x1170;
    /// `int32_t fence_base`
    pub const FENCE_BASE: i32 = 0x1174;
    /// `int32_t unknown_11e8`
    pub const UNKNOWN_11E8: i32 = 0x11e8;
    /// `int16_t unknown_11ec`
    pub const UNKNOWN_11EC: i32 = 0x11ec;
    pub const SIZE: i32 = 0x11f0;
}

/// `delta_varinfo` (delta.h)
pub mod varinfo {
    /// `const char * name`
    pub const NAME: i32 = 0x0000;
    /// `int32_t unknown_04`
    pub const UNKNOWN_04: i32 = 0x0004;
    /// `int16_t kind`
    pub const KIND: i32 = 0x0008;
    /// `int8_t flag`
    pub const FLAG: i32 = 0x000a;
    pub const SIZE: i32 = 0x000c;
}

/// `delta_actdesc` (delta.h)
pub mod actdesc {
    /// `const delta_varinfo * locals`
    pub const LOCALS: i32 = 0x0008;
    /// `int16_t nlocals`
    pub const NLOCALS: i32 = 0x0022;
    pub const SIZE: i32 = 0x0024;
}

/// `delta_compound_decl` (delta.h)
pub mod compound_decl {
    /// `int32_t init`
    pub const INIT: i32 = 0x0000;
    /// `int32_t bytes`
    pub const BYTES: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `delta_compound` (delta.h)
pub mod compound {
    /// `unsigned char * at`
    pub const AT: i32 = 0x0000;
    /// `int32_t init`
    pub const INIT: i32 = 0x0004;
    /// `int32_t bytes`
    pub const BYTES: i32 = 0x0008;
    pub const SIZE: i32 = 0x000c;
}

/// `delta_state` (delta.h)
pub mod state {
    /// `int32_t ncompound`
    pub const NCOMPOUND: i32 = 0x0000;
    /// `int32_t nlong`
    pub const NLONG: i32 = 0x0004;
    /// `int32_t nshort`
    pub const NSHORT: i32 = 0x0008;
    /// `int32_t nfixed`
    pub const NFIXED: i32 = 0x000c;
    /// `int32_t nword`
    pub const NWORD: i32 = 0x0010;
    /// `evv_ref word`
    pub const WORD: i32 = 0x0014;
    /// `evv_ref compound`
    pub const COMPOUND: i32 = 0x0018;
    /// `evv_ref lng`
    pub const LNG: i32 = 0x001c;
    /// `evv_ref shrt`
    pub const SHRT: i32 = 0x0020;
    /// `evv_ref fixed`
    pub const FIXED: i32 = 0x0024;
    /// `evv_ref sets`
    pub const SETS: i32 = 0x0028;
    /// `evv_ref act_table`
    pub const ACT_TABLE: i32 = 0x002c;
    /// `evv_ref set_store`
    pub const SET_STORE: i32 = 0x0030;
    /// `evv_ref direct_a`
    pub const DIRECT_A: i32 = 0x0034;
    /// `evv_ref direct_b`
    pub const DIRECT_B: i32 = 0x0038;
    /// `int32_t unknown_3c`
    pub const UNKNOWN_3C: i32 = 0x003c;
    /// `delta_tpos lpta`
    pub const LPTA: i32 = 0x0040;
    /// `delta_tpos rpta`
    pub const RPTA: i32 = 0x0050;
    /// `evv_ref act_store`
    pub const ACT_STORE: i32 = 0x0060;
    /// `evv_ref owner`
    pub const OWNER: i32 = 0x0064;
    /// `evv_ref vars`
    pub const VARS: i32 = 0x0068;
    /// `evv_ref stack`
    pub const STACK: i32 = 0x006c;
    /// `evv_ref dlang`
    pub const DLANG: i32 = 0x0070;
    /// `evv_ref logio`
    pub const LOGIO: i32 = 0x0074;
    /// `evv_ref eloqc`
    pub const ELOQC: i32 = 0x0078;
    /// `uint8_t fence_room`
    pub const FENCE_ROOM: i32 = 0x007c;
    /// `evv_ref fence_chars_base`
    pub const FENCE_CHARS_BASE: i32 = 0x0080;
    /// `evv_ref fence_chars`
    pub const FENCE_CHARS: i32 = 0x0084;
    /// `evv_ref fence_index_base`
    pub const FENCE_INDEX_BASE: i32 = 0x0088;
    /// `evv_ref fence_index`
    pub const FENCE_INDEX: i32 = 0x008c;
    /// `evv_ref fence_marks_base`
    pub const FENCE_MARKS_BASE: i32 = 0x0090;
    /// `evv_ref fence_marks`
    pub const FENCE_MARKS: i32 = 0x0094;
    /// `uint8_t nstmts`
    pub const NSTMTS: i32 = 0x0098;
    /// `int16_t lang_a`
    pub const LANG_A: i32 = 0x009a;
    /// `int16_t lang_b`
    pub const LANG_B: i32 = 0x009c;
    /// `evv_ref lfnames`
    pub const LFNAMES: i32 = 0x00a0;
    /// `uint8_t nlfnames`
    pub const NLFNAMES: i32 = 0x00a4;
    /// `int16_t nsets`
    pub const NSETS: i32 = 0x00a6;
    /// `evv_ref dictfile`
    pub const DICTFILE: i32 = 0x00a8;
    /// `int16_t nactions`
    pub const NACTIONS: i32 = 0x00ac;
    pub const SIZE: i32 = 0x00b0;
}

/// `delta_token` (delta.h)
pub mod token {
    /// `int32_t unknown_00`
    pub const UNKNOWN_00: i32 = 0x0000;
    /// `int32_t value`
    pub const VALUE: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `delta_loc` (delta.h)
pub mod loc {
    /// `int16_t kind`
    pub const KIND: i32 = 0x0000;
    /// `int16_t field`
    pub const FIELD: i32 = 0x0002;
    /// `int32_t value`
    pub const VALUE: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `delta_fielddesc` (delta.h)
pub mod fielddesc {
    /// `const char * name`
    pub const NAME: i32 = 0x0000;
    /// `const char * format`
    pub const FORMAT: i32 = 0x0004;
    /// `const void * values`
    pub const VALUES: i32 = 0x0008;
    /// `int32_t unknown_0c`
    pub const UNKNOWN_0C: i32 = 0x000c;
    /// `int16_t nvalues`
    pub const NVALUES: i32 = 0x0010;
    /// `int16_t kind`
    pub const KIND: i32 = 0x0012;
    /// `int8_t flag`
    pub const FLAG: i32 = 0x0014;
    pub const SIZE: i32 = 0x0018;
}

/// `delta_stmt` (delta.h)
pub mod stmt {
    /// `const char * name`
    pub const NAME: i32 = 0x0000;
    /// `const delta_fielddesc * fields`
    pub const FIELDS: i32 = 0x0004;
    /// `void *(*const *)(void *) get`
    pub const GET: i32 = 0x0008;
    /// `void (*const *)(void *, const void *) put`
    pub const PUT: i32 = 0x000c;
    /// `const uint8_t * variants`
    pub const VARIANTS: i32 = 0x0010;
    /// `const uint8_t * deflt`
    pub const DEFLT: i32 = 0x0014;
    /// `int32_t unknown_18`
    pub const UNKNOWN_18: i32 = 0x0018;
    /// `int32_t unknown_1c`
    pub const UNKNOWN_1C: i32 = 0x001c;
    /// `int32_t nfields`
    pub const NFIELDS: i32 = 0x0020;
    /// `int32_t length`
    pub const LENGTH: i32 = 0x0024;
    /// `int32_t stride`
    pub const STRIDE: i32 = 0x0028;
    /// `int32_t varlen`
    pub const VARLEN: i32 = 0x002c;
    /// `int32_t whole_token`
    pub const WHOLE_TOKEN: i32 = 0x0030;
    /// `uint8_t[2] marks`
    pub const MARKS: i32 = 0x0034;
    pub const MARKS_LEN: i32 = 2;
    /// `uint8_t walkable`
    pub const WALKABLE: i32 = 0x0036;
    /// `int32_t gen_sel`
    pub const GEN_SEL: i32 = 0x0038;
    /// `int32_t unknown_3c`
    pub const UNKNOWN_3C: i32 = 0x003c;
    pub const SIZE: i32 = 0x0040;
}

/// `delta_node` (delta.h)
pub mod node {
    /// `int32_t flags0`
    pub const FLAGS0: i32 = 0x0000;
    /// `int32_t link`
    pub const LINK: i32 = 0x0004;
    /// `int32_t flags8`
    pub const FLAGS8: i32 = 0x0008;
    /// `int32_t[8] syncs`
    pub const SYNCS: i32 = 0x000c;
    pub const SYNCS_LEN: i32 = 8;
    pub const SIZE: i32 = 0x002c;
}

/// `delta_frame` (delta.h)
pub mod frame {
    /// `int8_t kind`
    pub const KIND: i32 = 0x0000;
    /// `int32_t value`
    pub const VALUE: i32 = 0x0004;
    /// `int32_t length`
    pub const LENGTH: i32 = 0x0008;
    pub const SIZE: i32 = 0x000c;
}

/// `delta_field` (delta.h)
pub mod field {
    /// `int16_t a`
    pub const A: i32 = 0x0000;
    /// `int16_t b`
    pub const B: i32 = 0x0002;
    pub const SIZE: i32 = 0x0004;
}

/// `delta_owner` (delta.h)
pub mod owner {
    /// `const char ** names`
    pub const NAMES: i32 = 0x0000;
    /// `int32_t unknown_04`
    pub const UNKNOWN_04: i32 = 0x0004;
    /// `int32_t unknown_10`
    pub const UNKNOWN_10: i32 = 0x0008;
    /// `int8_t unknown_14`
    pub const UNKNOWN_14: i32 = 0x000c;
    /// `int32_t code`
    pub const CODE: i32 = 0x0010;
    /// `int32_t unknown_1a8`
    pub const UNKNOWN_1A8: i32 = 0x0014;
    /// `int8_t unknown_1b0`
    pub const UNKNOWN_1B0: i32 = 0x0018;
    /// `int32_t changed`
    pub const CHANGED: i32 = 0x001c;
    /// `int32_t unknown_1cc`
    pub const UNKNOWN_1CC: i32 = 0x0020;
    /// `int32_t unknown_1d0`
    pub const UNKNOWN_1D0: i32 = 0x0024;
    /// `int32_t unknown_1b4`
    pub const UNKNOWN_1B4: i32 = 0x0028;
    /// `int32_t unknown_1dc`
    pub const UNKNOWN_1DC: i32 = 0x002c;
    /// `int32_t argc`
    pub const ARGC: i32 = 0x0030;
    /// `char ** argv`
    pub const ARGV: i32 = 0x0034;
    /// `const char * unknown_1ec`
    pub const UNKNOWN_1EC: i32 = 0x0038;
    pub const SIZE: i32 = 0x003c;
}

/// `delta_codepoint` (delta_lang.h)
pub mod codepoint {
    /// `uint32_t cp`
    pub const CP: i32 = 0x0000;
    /// `uint8_t byte`
    pub const BYTE: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `delta_store` (delta_lang.h)
pub mod store {
    /// `uint8_t * at`
    pub const AT: i32 = 0x0000;
    /// `uint32_t bytes`
    pub const BYTES: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `delta_rule` (delta_lang.h)
pub mod rule {
    /// `const char * name`
    pub const NAME: i32 = 0x0000;
    /// `const char * object`
    pub const OBJECT: i32 = 0x0004;
    /// `int32_t offset`
    pub const OFFSET: i32 = 0x0008;
    /// `int32_t length`
    pub const LENGTH: i32 = 0x000c;
    /// `int32_t frame`
    pub const FRAME: i32 = 0x0010;
    /// `int32_t pbase`
    pub const PBASE: i32 = 0x0014;
    /// `int32_t params`
    pub const PARAMS: i32 = 0x0018;
    pub const SIZE: i32 = 0x001c;
}

/// `delta_language` (delta_lang.h)
pub mod language {
    /// `const char * tag`
    pub const TAG: i32 = 0x0000;
    /// `const char * name`
    pub const NAME: i32 = 0x0004;
    /// `int32_t id`
    pub const ID: i32 = 0x0008;
    /// `const char * library_name`
    pub const LIBRARY_NAME: i32 = 0x000c;
    /// `int32_t state_bytes`
    pub const STATE_BYTES: i32 = 0x0010;
    /// `const uint8_t * rule_code`
    pub const RULE_CODE: i32 = 0x0014;
    /// `const int32_t * rule_imm`
    pub const RULE_IMM: i32 = 0x0018;
    /// `const uint8_t * rule_map`
    pub const RULE_MAP: i32 = 0x001c;
    /// `const delta_rule_fn * rule_entry`
    pub const RULE_ENTRY: i32 = 0x0020;
    /// `const uint32_t * rule_argmask`
    pub const RULE_ARGMASK: i32 = 0x0024;
    /// `const char *const * rule_entry_name`
    pub const RULE_ENTRY_NAME: i32 = 0x0028;
    /// `const void *const * rule_sym`
    pub const RULE_SYM: i32 = 0x002c;
    /// `int32_t rule_sym_count`
    pub const RULE_SYM_COUNT: i32 = 0x0030;
    /// `const delta_rule * rules`
    pub const RULES: i32 = 0x0034;
    /// `int32_t rule_count`
    pub const RULE_COUNT: i32 = 0x0038;
    /// `int32_t rule_setjmp`
    pub const RULE_SETJMP: i32 = 0x003c;
    /// `int32_t frame_max`
    pub const FRAME_MAX: i32 = 0x0040;
    /// `const struct delta_rule_c *const * rule_native`
    pub const RULE_NATIVE: i32 = 0x0044;
    /// `delta_rule_cfn ** rule_native_by_number`
    pub const RULE_NATIVE_BY_NUMBER: i32 = 0x0048;
    /// `const delta_store * const_store`
    pub const CONST_STORE: i32 = 0x004c;
    /// `const delta_store * authored_store`
    pub const AUTHORED_STORE: i32 = 0x0050;
    /// `const delta_codepoint * codepoints`
    pub const CODEPOINTS: i32 = 0x0054;
    /// `int32_t codepoints_n`
    pub const CODEPOINTS_N: i32 = 0x0058;
    /// `const int32_t ** sym_ref`
    pub const SYM_REF: i32 = 0x005c;
    /// `struct delta_stmt * stmtbl`
    pub const STMTBL: i32 = 0x0060;
    /// `void (*)(void) sizes`
    pub const SIZES: i32 = 0x0064;
    /// `const int8_t * globals`
    pub const GLOBALS: i32 = 0x0068;
    /// `int32_t globals_n`
    pub const GLOBALS_N: i32 = 0x006c;
    /// `const struct delta_compound_decl * compounds`
    pub const COMPOUNDS: i32 = 0x0070;
    /// `void (*)(struct delta_state *) link_new`
    pub const LINK_NEW: i32 = 0x0074;
    /// `void (*)(struct delta_state *) link_delete`
    pub const LINK_DELETE: i32 = 0x0078;
    /// `void (*)(struct delta_state *) set_dict_new`
    pub const SET_DICT_NEW: i32 = 0x007c;
    /// `void (*)(struct delta_state *) set_dict_delete`
    pub const SET_DICT_DELETE: i32 = 0x0080;
    /// `void (*)(struct delta_state *) act_dict_new`
    pub const ACT_DICT_NEW: i32 = 0x0084;
    /// `void (*)(struct delta_state *) act_dict_delete`
    pub const ACT_DICT_DELETE: i32 = 0x0088;
    /// `int32_t (*)(struct delta_state *) proc_start`
    pub const PROC_START: i32 = 0x008c;
    /// `int32_t (*)(struct delta_state *) proc_end`
    pub const PROC_END: i32 = 0x0090;
    /// `int32_t (*)(struct delta_state *) proc_flush`
    pub const PROC_FLUSH: i32 = 0x0094;
    /// `int32_t (*)(struct delta_state *) proc_process_sentences`
    pub const PROC_PROCESS_SENTENCES: i32 = 0x0098;
    /// `int32_t (*)(struct delta_state *) proc_process_remaining`
    pub const PROC_PROCESS_REMAINING: i32 = 0x009c;
    /// `int32_t (*)(struct delta_state *) proc_main`
    pub const PROC_MAIN: i32 = 0x00a0;
    /// `const char * ini`
    pub const INI: i32 = 0x00a4;
    /// `int32_t ini_size`
    pub const INI_SIZE: i32 = 0x00a8;
    /// `int32_t settings_on_change`
    pub const SETTINGS_ON_CHANGE: i32 = 0x00ac;
    pub const SIZE: i32 = 0x00b0;
}

pub const DELTA_MARKS: i32 = 10;

pub const DELTA_FENCE_BYTES: i32 = 12;

pub const DG_WORD: i8 = -6;
pub const DG_LONG: i8 = -3;
pub const DG_SHORT: i8 = -4;
pub const DG_COMPOUND: i8 = -9;
pub const DG_FIXED: i8 = -5;

pub const DELTA_FIXED_ONE: i32 = 10000;
pub const DELTA_FIXED_UNSET: i32 = 1;

pub const DG_BASE: i32 = (state::SIZE + 3) & !3;
pub const DG_BASE_IBM: i32 = 0xb0;

/// `DELTA_STATE_BYTES(n)`
pub const fn DELTA_STATE_BYTES(n: i32) -> i32 {
    DG_BASE + (n - DG_BASE_IBM)
}

pub const DK_UBYTE: i16 = -1;
pub const DK_SHORT: i16 = -2;
pub const DK_LONG: i16 = -3;
pub const DK_SHORT2: i16 = -4;
pub const DK_FIXED: i16 = -5;
pub const DK_SYNC: i16 = -6;

pub const EVV_WALK_MAX: i32 = 200_000;

/// `delta_fixed_int`
pub const fn delta_fixed_int(v: i32) -> i32 {
    v / DELTA_FIXED_ONE
}

/// `delta_int_fixed`
pub const fn delta_int_fixed(v: i32) -> i32 {
    v.wrapping_mul(DELTA_FIXED_ONE)
}

/// `delta_muldiv`
pub const fn delta_muldiv(a: i32, b: i32, c: i32, round: i32) -> i32 {
    let n = a as i64 * b as i64;
    let an = if n < 0 { -n } else { n };
    let ad = if c < 0 { -(c as i64) } else { c as i64 };
    if ad == 0 {
        return 0;
    }
    let q = if round != 0 { (an + ad / 2) / ad } else { an / ad };
    (if (n < 0) != (c < 0) { -q } else { q }) as i32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_the_rules_were_compiled_against() {
        assert_eq!(state::SETS, 0x28);
        assert_eq!(state::UNKNOWN_3C, 0x3c);
        assert_eq!(state::LPTA, 0x40);
        assert_eq!(state::RPTA, 0x50);
        assert_eq!(state::VARS, 0x68);
        assert_eq!(state::STACK, 0x6c);
        assert_eq!(DG_BASE, 0xb0);
        assert_eq!(DG_BASE % 4, 0);
        assert_eq!(rule_block::SIZE, 192);
        assert_eq!(rule_block::REC, 0);
        assert_eq!(rule_block::LANDING, 92);
        assert_eq!(rule_block::FENCE, 156);
        assert_eq!(rule_block::FENCE_LEN, 36);
        assert_eq!(loc::KIND, 0);
        assert_eq!(loc::FIELD, 2);
        assert_eq!(loc::VALUE, 4);
        assert_eq!(token::UNKNOWN_00, 0);
        assert_eq!(token::VALUE, 4);
        assert_eq!(tpos::SIZE, 16);
        assert_eq!(stmt::SIZE, 0x40);
        assert_eq!(fielddesc::SIZE, 0x18);
        assert_eq!(frame::SIZE, 12);
        assert_eq!(frame::VALUE, 4);
        assert_eq!(frame::LENGTH, 8);
        assert_eq!(stack::SIZE, 0x664);
        assert_eq!(vars::SIZE, 0x11f0);
        assert_eq!(vars::ACTIVE_RECORD, 0x0fa4);
        assert_eq!(stack::TOP, 0x04f8);
    }

    #[test]
    fn fixed_point_helpers_round_like_the_original() {
        assert_eq!(delta_fixed_int(25_000), 2);
        assert_eq!(delta_fixed_int(-25_000), -2);
        assert_eq!(delta_int_fixed(3), 30_000);
        assert_eq!(delta_muldiv(7, 5, 10, 0), 3);
        assert_eq!(delta_muldiv(7, 5, 10, 1), 4);
        assert_eq!(delta_muldiv(-7, 5, 10, 1), -4);
        assert_eq!(delta_muldiv(7, 5, -10, 0), -3);
        assert_eq!(delta_muldiv(1, 1, 0, 1), 0);
        assert_eq!(delta_muldiv(2_000_000, 3_000, 1_000, 0), 6_000_000);
    }
}
