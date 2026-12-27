//! Translated from `src/eci/util/eci_eloqc.h`.

/// `Cell`
pub mod cell {
    /// `int16_t w`
    pub const W: i32 = 0x0002;
    /// `int32_t l`
    pub const L: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `DeltaLang`
pub mod delta_lang {
    /// `void * set_a`
    pub const SET_A: i32 = 0x0000;
    /// `int32_t at`
    pub const AT: i32 = 0x0004;
    /// `const char * extension`
    pub const EXTENSION: i32 = 0x0008;
    /// `const char * voice_file`
    pub const VOICE_FILE: i32 = 0x000c;
    /// `SynthDevice * device`
    pub const DEVICE: i32 = 0x0010;
    /// `void * buf_100`
    pub const BUF_100: i32 = 0x0014;
    /// `int32_t flag_18`
    pub const FLAG_18: i32 = 0x0018;
    /// `void * buf_140`
    pub const BUF_140: i32 = 0x001c;
    /// `void * klatt`
    pub const KLATT: i32 = 0x0020;
    /// `void * list`
    pub const LIST: i32 = 0x0024;
    /// `uint32_t zero`
    pub const ZERO: i32 = 0x0028;
    /// `void * set_b`
    pub const SET_B: i32 = 0x002c;
    /// `void * buf_4`
    pub const BUF_4: i32 = 0x0030;
    /// `uint8_t[4] unknown_34`
    pub const UNKNOWN_34: i32 = 0x0034;
    pub const UNKNOWN_34_LEN: i32 = 4;
    /// `struct DictionarySet * current`
    pub const CURRENT: i32 = 0x0038;
    /// `int8_t stream`
    pub const STREAM: i32 = 0x003c;
    /// `uint8_t[7] unknown_3d`
    pub const UNKNOWN_3D: i32 = 0x003d;
    pub const UNKNOWN_3D_LEN: i32 = 7;
    /// `int32_t spoken`
    pub const SPOKEN: i32 = 0x0044;
    /// `int32_t marked`
    pub const MARKED: i32 = 0x0048;
    /// `int32_t queued`
    pub const QUEUED: i32 = 0x004c;
    /// `int32_t rate`
    pub const RATE: i32 = 0x0050;
    /// `int32_t native_rate`
    pub const NATIVE_RATE: i32 = 0x0054;
    /// `int32_t built_rate`
    pub const BUILT_RATE: i32 = 0x0058;
    /// `int16_t * built_ex`
    pub const BUILT_EX: i32 = 0x005c;
    /// `int16_t * built_co`
    pub const BUILT_CO: i32 = 0x0060;
    pub const SIZE: i32 = 0x0064;
}

/// `DynaBuf`
pub mod dyna_buf {
    /// `char * base`
    pub const BASE: i32 = 0x0000;
    /// `uint32_t room`
    pub const ROOM: i32 = 0x0004;
    /// `uint32_t used`
    pub const USED: i32 = 0x0008;
    /// `uint32_t at`
    pub const AT: i32 = 0x000c;
    pub const SIZE: i32 = 0x0010;
}

/// `ETImessageQueue`
pub mod etimessage_queue {
    /// `const struct QueueVtbl * vt`
    pub const VT: i32 = 0x0000;
    /// `struct ETIqueue queue`
    pub const QUEUE: i32 = 0x0004;
    /// `uint8_t[12] lock`
    pub const LOCK: i32 = 0x0018;
    pub const LOCK_LEN: i32 = 12;
    /// `uint8_t[12] ready`
    pub const READY: i32 = 0x0024;
    pub const READY_LEN: i32 = 12;
    /// `int32_t suspended`
    pub const SUSPENDED: i32 = 0x0030;
    /// `uint8_t[12] done`
    pub const DONE: i32 = 0x0034;
    pub const DONE_LEN: i32 = 12;
    /// `uint8_t[12] send_lock`
    pub const SEND_LOCK: i32 = 0x0040;
    pub const SEND_LOCK_LEN: i32 = 12;
    pub const SIZE: i32 = 0x004c;
}

/// `ETImessageQueueThread`
pub mod etimessage_queue_thread {
    /// `const struct ETImqThreadVtbl * vt`
    pub const VT: i32 = 0x0000;
    /// `void * th_done`
    pub const TH_DONE: i32 = 0x0004;
    /// `void * th_may_finish`
    pub const TH_MAY_FINISH: i32 = 0x0008;
    /// `void * th_gate`
    pub const TH_GATE: i32 = 0x000c;
    /// `void * th_finished`
    pub const TH_FINISHED: i32 = 0x0010;
    /// `int32_t th_task`
    pub const TH_TASK: i32 = 0x0014;
    /// `int32_t th_status`
    pub const TH_STATUS: i32 = 0x0018;
    /// `int32_t th_asked_to_stop`
    pub const TH_ASKED_TO_STOP: i32 = 0x001c;
    /// `struct ETImessageQueue queue`
    pub const QUEUE: i32 = 0x0020;
    /// `uint8_t[12] turn`
    pub const TURN: i32 = 0x006c;
    pub const TURN_LEN: i32 = 12;
    /// `uint8_t[12] gate`
    pub const GATE: i32 = 0x0078;
    pub const GATE_LEN: i32 = 12;
    /// `int32_t asked_to_stop`
    pub const ASKED_TO_STOP: i32 = 0x0084;
    pub const SIZE: i32 = 0x0088;
}

/// `ETIqueue`
pub mod etiqueue {
    /// `const struct ETIqueueVtbl * vt`
    pub const VT: i32 = 0x0000;
    /// `void ** array`
    pub const ARRAY: i32 = 0x0004;
    /// `uint32_t capacity`
    pub const CAPACITY: i32 = 0x0008;
    /// `uint32_t head`
    pub const HEAD: i32 = 0x000c;
    /// `uint32_t tail`
    pub const TAIL: i32 = 0x0010;
    pub const SIZE: i32 = 0x0014;
}

/// `EciLink`
pub mod eci_link {
    /// `DynaBuf * in`
    pub const IN: i32 = 0x0000;
    /// `DynaBuf * out`
    pub const OUT: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `Eloqc`
pub mod eloqc {
    /// `int32_t want_phonemes`
    pub const WANT_PHONEMES: i32 = 0x0000;
    /// `int32_t started`
    pub const STARTED: i32 = 0x0004;
    /// `int32_t ended`
    pub const ENDED: i32 = 0x0008;
    /// `int32_t flushing`
    pub const FLUSHING: i32 = 0x000c;
    /// `int32_t busy`
    pub const BUSY: i32 = 0x0010;
    /// `void *[12] cb`
    pub const CB: i32 = 0x0014;
    pub const CB_LEN: i32 = 12;
    /// `struct PhysicalFile link_class`
    pub const LINK_CLASS: i32 = 0x0044;
    /// `struct PhysicalFile dialog_class`
    pub const DIALOG_CLASS: i32 = 0x0064;
    /// `int32_t error_from`
    pub const ERROR_FROM: i32 = 0x0088;
    /// `int32_t error_to`
    pub const ERROR_TO: i32 = 0x008c;
    /// `int32_t error_code`
    pub const ERROR_CODE: i32 = 0x0090;
    /// `int32_t streams`
    pub const STREAMS: i32 = 0x0094;
    /// `int8_t unknown_98`
    pub const UNKNOWN_98: i32 = 0x0098;
    /// `EciLink * main_link`
    pub const MAIN_LINK: i32 = 0x00a0;
    /// `EciLink * error_link`
    pub const ERROR_LINK: i32 = 0x00a4;
    /// `EciLink * cons_link`
    pub const CONS_LINK: i32 = 0x00a8;
    /// `int32_t io_done`
    pub const IO_DONE: i32 = 0x00ac;
    pub const SIZE: i32 = 0x00b0;
}

/// `EngineList`
pub mod engine_list {
    /// `void ** data`
    pub const DATA: i32 = 0x0000;
    /// `uint8_t langs`
    pub const LANGS: i32 = 0x0004;
    /// `uint8_t dialects`
    pub const DIALECTS: i32 = 0x0005;
    /// `struct IniFileReader ini`
    pub const INI: i32 = 0x0008;
    pub const SIZE: i32 = 0x012c;
}

/// `InFile`
pub mod in_file {
    /// `char * name`
    pub const NAME: i32 = 0x0000;
    /// `struct PhysicalFile f`
    pub const F: i32 = 0x0004;
    /// `InFile * next`
    pub const NEXT: i32 = 0x0024;
    pub const SIZE: i32 = 0x0028;
}

/// `IndexQueue`
pub mod index_queue {
    /// `const void * vt`
    pub const VT: i32 = 0x0000;
    /// `void * head`
    pub const HEAD: i32 = 0x0004;
    /// `void * tail`
    pub const TAIL: i32 = 0x0008;
    /// `uint32_t total`
    pub const TOTAL: i32 = 0x000c;
    pub const SIZE: i32 = 0x0010;
}

/// `IniFileReader`
pub mod ini_file_reader {
    /// `const char * text`
    pub const TEXT: i32 = 0x0000;
    /// `int32_t room`
    pub const ROOM: i32 = 0x0004;
    /// `int32_t unused_08`
    pub const UNUSED_08: i32 = 0x0008;
    /// `char[272] gap`
    pub const GAP: i32 = 0x000c;
    pub const GAP_LEN: i32 = 272;
    /// `int32_t at`
    pub const AT: i32 = 0x011c;
    /// `int32_t size`
    pub const SIZE_: i32 = 0x0120;
    pub const SIZE: i32 = 0x0124;
}

/// `KlattConstParms`
pub mod klatt_const_parms {
    /// `int32_t unknown_00`
    pub const UNKNOWN_00: i32 = 0x0000;
    /// `int32_t sample_rate`
    pub const SAMPLE_RATE: i32 = 0x0004;
    /// `int32_t unknown_08`
    pub const UNKNOWN_08: i32 = 0x0008;
    /// `int32_t n_formants`
    pub const N_FORMANTS: i32 = 0x000c;
    /// `int16_t unknown_10`
    pub const UNKNOWN_10: i32 = 0x0010;
    /// `int16_t unknown_12`
    pub const UNKNOWN_12: i32 = 0x0012;
    /// `int32_t unknown_14`
    pub const UNKNOWN_14: i32 = 0x0014;
    /// `int32_t unknown_18`
    pub const UNKNOWN_18: i32 = 0x0018;
    /// `int32_t unknown_1c`
    pub const UNKNOWN_1C: i32 = 0x001c;
    /// `int32_t unknown_20`
    pub const UNKNOWN_20: i32 = 0x0020;
    /// `int32_t unknown_24`
    pub const UNKNOWN_24: i32 = 0x0024;
    /// `int32_t unknown_28`
    pub const UNKNOWN_28: i32 = 0x0028;
    /// `int32_t unknown_2c`
    pub const UNKNOWN_2C: i32 = 0x002c;
    /// `int32_t unknown_30`
    pub const UNKNOWN_30: i32 = 0x0030;
    /// `int32_t unknown_34`
    pub const UNKNOWN_34: i32 = 0x0034;
    /// `klatt_error_fn error_fn`
    pub const ERROR_FN: i32 = 0x0038;
    /// `int32_t callback_mode`
    pub const CALLBACK_MODE: i32 = 0x003c;
    /// `klatt_samples_fn samples_fn`
    pub const SAMPLES_FN: i32 = 0x0040;
    pub const SIZE: i32 = 0x0044;
}

/// `KlattSamples`
pub mod klatt_samples {
    /// `int32_t count`
    pub const COUNT: i32 = 0x0000;
    /// `int32_t * samples`
    pub const SAMPLES: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}

/// `LastGlob`
pub mod last_glob {
    /// `KlattConstParms cp`
    pub const CP: i32 = 0x0000;
    /// `int32_t volume`
    pub const VOLUME: i32 = 0x0044;
    /// `int32_t[62] frame`
    pub const FRAME: i32 = 0x0048;
    pub const FRAME_LEN: i32 = 62;
    pub const SIZE: i32 = 0x0140;
}

/// `LogIO`
pub mod log_io {
    /// `int8_t pgmin`
    pub const PGMIN: i32 = 0x0000;
    /// `int8_t cmdin`
    pub const CMDIN: i32 = 0x0001;
    /// `int8_t prompt`
    pub const PROMPT: i32 = 0x0002;
    /// `int8_t prmout`
    pub const PRMOUT: i32 = 0x0003;
    /// `int8_t cmdout`
    pub const CMDOUT: i32 = 0x0004;
    /// `int8_t pgmout`
    pub const PGMOUT: i32 = 0x0005;
    /// `LogicalFile * files`
    pub const FILES: i32 = 0x0008;
    /// `int32_t room`
    pub const ROOM: i32 = 0x000c;
    /// `int32_t builtin`
    pub const BUILTIN: i32 = 0x0010;
    /// `OutFile * out_files`
    pub const OUT_FILES: i32 = 0x0014;
    /// `ReportFn report`
    pub const REPORT: i32 = 0x0018;
    /// `int32_t interrupt`
    pub const INTERRUPT: i32 = 0x001c;
    /// `struct PhysicalFile disk`
    pub const DISK: i32 = 0x0020;
    /// `struct PhysicalFile dyna`
    pub const DYNA: i32 = 0x0040;
    /// `struct PhysicalFile term`
    pub const TERM: i32 = 0x0060;
    /// `struct PhysicalFile none`
    pub const NONE: i32 = 0x0080;
    /// `struct PhysicalFile err`
    pub const ERR: i32 = 0x00a0;
    /// `void * error_cb`
    pub const ERROR_CB: i32 = 0x00c0;
    pub const SIZE: i32 = 0x00c4;
}

/// `LogicalFile`
pub mod logical_file {
    /// `char[20] name`
    pub const NAME: i32 = 0x0000;
    pub const NAME_LEN: i32 = 20;
    /// `int32_t state`
    pub const STATE: i32 = 0x0014;
    /// `InFile * in_head`
    pub const IN_HEAD: i32 = 0x0018;
    /// `InFile * in_cur`
    pub const IN_CUR: i32 = 0x001c;
    /// `OutElem * out_head`
    pub const OUT_HEAD: i32 = 0x0020;
    /// `DynaBuf * line`
    pub const LINE: i32 = 0x0024;
    /// `int32_t complained`
    pub const COMPLAINED: i32 = 0x0028;
    pub const SIZE: i32 = 0x002c;
}

/// `OutElem`
pub mod out_elem {
    /// `int32_t flush`
    pub const FLUSH: i32 = 0x0000;
    /// `OutFile * file`
    pub const FILE: i32 = 0x0004;
    /// `OutElem * next`
    pub const NEXT: i32 = 0x0008;
    pub const SIZE: i32 = 0x000c;
}

/// `OutFile`
pub mod out_file {
    /// `char * name`
    pub const NAME: i32 = 0x0000;
    /// `int32_t opened`
    pub const OPENED: i32 = 0x0004;
    /// `struct PhysicalFile f`
    pub const F: i32 = 0x000c;
    /// `OutFile * next`
    pub const NEXT: i32 = 0x002c;
    pub const SIZE: i32 = 0x0030;
}

/// `ParmAssignments`
pub mod parm_assignments {
    /// `int32_t kind`
    pub const KIND: i32 = 0x0000;
    /// `int32_t[63] slot`
    pub const SLOT: i32 = 0x0004;
    pub const SLOT_LEN: i32 = 63;
    pub const SIZE: i32 = 0x0100;
}

/// `PhysicalFile`
pub mod physical_file {
    /// `struct delta_state * d`
    pub const D: i32 = 0x0000;
    /// `char * name`
    pub const NAME: i32 = 0x0004;
    /// `void * handle`
    pub const HANDLE: i32 = 0x0008;
    /// `int (*)(struct delta_state *, PhysicalFile *, int) open`
    pub const OPEN: i32 = 0x000c;
    /// `int (*)(PhysicalFile *, DynaBuf *, const char *) read`
    pub const READ: i32 = 0x0010;
    /// `int (*)(PhysicalFile *, const char *, int) write`
    pub const WRITE: i32 = 0x0014;
    /// `int (*)(PhysicalFile *) eof`
    pub const EOF: i32 = 0x0018;
    /// `int (*)(PhysicalFile *) close`
    pub const CLOSE: i32 = 0x001c;
    pub const SIZE: i32 = 0x0020;
}

/// `StreamArray`
pub mod stream_array {
    /// `TimeValueQueue queue`
    pub const QUEUE: i32 = 0x0000;
    /// `char * name`
    pub const NAME: i32 = 0x000c;
    /// `uint32_t written`
    pub const WRITTEN: i32 = 0x0010;
    /// `uint32_t read`
    pub const READ: i32 = 0x0014;
    pub const SIZE: i32 = 0x0018;
}

/// `StreamArrayList`
pub mod stream_array_list {
    /// `StreamArray * streams`
    pub const STREAMS: i32 = 0x0000;
    /// `int16_t count`
    pub const COUNT: i32 = 0x0004;
    /// `int16_t named`
    pub const NAMED: i32 = 0x0006;
    pub const SIZE: i32 = 0x0008;
}

/// `SynthDevice`
pub mod synth_device {
    /// `void * sample_cb`
    pub const SAMPLE_CB: i32 = 0x0000;
    /// `void * sample_data`
    pub const SAMPLE_DATA: i32 = 0x0004;
    /// `void * dur_cb`
    pub const DUR_CB: i32 = 0x0008;
    /// `void * dur_data`
    pub const DUR_DATA: i32 = 0x000c;
    /// `char * filename`
    pub const FILENAME: i32 = 0x0010;
    /// `struct IndexQueue queue`
    pub const QUEUE: i32 = 0x0014;
    /// `int32_t sleepcycle`
    pub const SLEEPCYCLE: i32 = 0x0024;
    /// `int32_t playing`
    pub const PLAYING: i32 = 0x0028;
    /// `int32_t open`
    pub const OPEN: i32 = 0x002c;
    /// `int32_t interrupted`
    pub const INTERRUPTED: i32 = 0x0030;
    /// `int32_t lazy_write`
    pub const LAZY_WRITE: i32 = 0x0034;
    /// `int32_t pending`
    pub const PENDING: i32 = 0x0038;
    /// `int32_t last_clock`
    pub const LAST_CLOCK: i32 = 0x003c;
    /// `int32_t hold`
    pub const HOLD: i32 = 0x0040;
    /// `void * index_cb`
    pub const INDEX_CB: i32 = 0x0044;
    /// `void * index_data`
    pub const INDEX_DATA: i32 = 0x0048;
    /// `void * phoneme_cb`
    pub const PHONEME_CB: i32 = 0x004c;
    /// `void * phoneme_data`
    pub const PHONEME_DATA: i32 = 0x0050;
    pub const SIZE: i32 = 0x0054;
}

/// `TimeValuePair`
pub mod time_value_pair {
    /// `int16_t time`
    pub const TIME: i32 = 0x0000;
    /// `int16_t value`
    pub const VALUE: i32 = 0x0002;
    pub const SIZE: i32 = 0x0004;
}

/// `TimeValueQueue`
pub mod time_value_queue {
    /// `TimeValuePair * buf`
    pub const BUF: i32 = 0x0000;
    /// `uint16_t room`
    pub const ROOM: i32 = 0x0004;
    /// `uint16_t head`
    pub const HEAD: i32 = 0x0006;
    /// `uint16_t tail`
    pub const TAIL: i32 = 0x0008;
    /// `uint16_t want`
    pub const WANT: i32 = 0x000a;
    pub const SIZE: i32 = 0x000c;
}

/// `ValueSet`
pub mod value_set {
    /// `Cursor * cursors`
    pub const CURSORS: i32 = 0x0000;
    /// `int32_t from`
    pub const FROM: i32 = 0x0004;
    /// `int32_t to`
    pub const TO: i32 = 0x0008;
    pub const SIZE: i32 = 0x000c;
}

pub mod filter_parms {
    /// `int16_t sa`
    pub const SA: i32 = 0x0000;
    /// `int16_t sb`
    pub const SB: i32 = 0x0002;
    /// `int16_t sc`
    pub const SC: i32 = 0x0004;
    /// `int8_t sa_scale`
    pub const SA_SCALE: i32 = 0x0006;
    /// `int8_t sb_scale`
    pub const SB_SCALE: i32 = 0x0007;
    /// `int32_t unknown_08`
    pub const UNKNOWN_08: i32 = 0x0008;
    /// `int16_t[3] a`
    pub const A: i32 = 0x000c;
    pub const A_LEN: i32 = 3;
    /// `int16_t[3] b`
    pub const B: i32 = 0x0012;
    pub const B_LEN: i32 = 3;
    /// `int16_t[3] c`
    pub const C: i32 = 0x0018;
    pub const C_LEN: i32 = 3;
    /// `int16_t[3] unknown_1e`
    pub const UNKNOWN_1E: i32 = 0x001e;
    pub const UNKNOWN_1E_LEN: i32 = 3;
    /// `int32_t d1`
    pub const D1: i32 = 0x0024;
    /// `int32_t d2`
    pub const D2: i32 = 0x0028;
    /// `int32_t prev_freq`
    pub const PREV_FREQ: i32 = 0x002c;
    /// `int32_t prev_bw`
    pub const PREV_BW: i32 = 0x0030;
    /// `int32_t unknown_34`
    pub const UNKNOWN_34: i32 = 0x0034;
    /// `int32_t unknown_38`
    pub const UNKNOWN_38: i32 = 0x0038;
    /// `int16_t old_sa`
    pub const OLD_SA: i32 = 0x003c;
    /// `int16_t old_sb`
    pub const OLD_SB: i32 = 0x003e;
    /// `int16_t old_sc`
    pub const OLD_SC: i32 = 0x0040;
    /// `int8_t old_sa_scale`
    pub const OLD_SA_SCALE: i32 = 0x0042;
    /// `int8_t old_sb_scale`
    pub const OLD_SB_SCALE: i32 = 0x0043;
    /// `int32_t old_unknown_08`
    pub const OLD_UNKNOWN_08: i32 = 0x0044;
    /// `int32_t enabled`
    pub const ENABLED: i32 = 0x0048;
    /// `int32_t ramp`
    pub const RAMP: i32 = 0x004c;
    /// `int32_t frames`
    pub const FRAMES: i32 = 0x0050;
    pub const SIZE: i32 = 0x0054;
}

pub mod stream_list {
    /// `int32_t n`
    pub const N: i32 = 0x0000;
    /// `stream_entry * e`
    pub const E: i32 = 0x0004;
    pub const SIZE: i32 = 0x0008;
}
