//! The layer that takes a text to the machine of its language, in order with its marks and settings. Translated from
//! `src/eci/synth` of OpenEVV.

use crate::bridge::layout::index_queue;
use crate::bridge::*;
use crate::eci::romanizer::{self as rz, RomCall, RomanizerManager};
use crate::engine::engsyn::*;
use crate::engine::pcm;
use crate::engine::{fnv, record, Message, DATA_ABORT};
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `APP_INDEX`.
pub const APP_INDEX: i32 = 0x00;
/// `APP_SAMPLES`.
pub const APP_SAMPLES: i32 = 0x01;
/// `APP_PHONEME_INDEX`.
pub const APP_PHONEME_INDEX: i32 = 0x03;
/// `APP_ENGINE_ERROR`.
pub const APP_ENGINE_ERROR: i32 = 0x04;
/// `APP_INDEX_LOST`.
pub const APP_INDEX_LOST: i32 = 0x06;
/// `APP_SPEAKING_DONE`.
pub const APP_SPEAKING_DONE: i32 = 0x07;
/// `APP_WORD_INDEX`.
pub const APP_WORD_INDEX: i32 = 0x08;
/// `APP_ROM_ERROR`.
pub const APP_ROM_ERROR: i32 = 0x09;
/// `APP_ROM_LANG_ERROR`.
pub const APP_ROM_LANG_ERROR: i32 = 0x0a;
/// `APP_STRING_INDEX`.
pub const APP_STRING_INDEX: i32 = 0x0d;
/// `APP_AUDIO_INDEX`.
pub const APP_AUDIO_INDEX: i32 = 0x0e;

/// `MARK_PLAIN`.
pub const MARK_PLAIN: i32 = 0;
/// `MARK_PHONEME`.
pub const MARK_PHONEME: i32 = 1;
/// `MARK_SYNCHRONISE`.
pub const MARK_SYNCHRONISE: i32 = 2;
/// `MARK_WORD`.
pub const MARK_WORD: i32 = 3;
/// `MARK_STRING`.
pub const MARK_STRING: i32 = 4;
/// `MARK_AUDIO`.
pub const MARK_AUDIO: i32 = 5;

pub const STF_WORD_MARKS: u32 = 0x100;
pub const STF_ROMANIZING: u32 = 0x200;
pub const STF_WORD_STARTS: u32 = 0x001;

pub const OK: i32 = 0;
/// `ERR_REFUSED`.
pub const ERR_REFUSED: i32 = -9;
/// `ERR_BAD_RATE`.
pub const ERR_BAD_RATE: i32 = -4;
/// `ERR_ENGINE` (`eci_synthbuf.c`, `eci_synthlife.c`).
pub const ERR_ENGINE_ST: i32 = -3;
/// `ERR_BAD_ARG`.
pub const ERR_BAD_ARG: i32 = -1;
/// `ERR_BAD_FORMAT`.
pub const ERR_BAD_FORMAT: i32 = -6;
/// `ERR_NO_LANG`.
pub const ERR_NO_LANG: i32 = -5;

/// `RATE_8000`.
const RATE_8000: i32 = 0x1f40;
/// `RATE_11025`.
const RATE_11025: i32 = 0x2b11;

/// `CMD_RATE_8000`.
const CMD_RATE_8000: &[u8] = b"`esr0";
/// `CMD_RATE_11025`.
const CMD_RATE_11025: &[u8] = b"`esr1";
/// `CMD_SAMPLES` (`eci_synthbuf.c`).
const CMD_SAMPLES: &[u8] = b"`esp1";
/// `CMD_DEFAULTS` (`eci_synthlife.c`)
const CMD_DEFAULTS: &[u8] = b"`v1 `ts0 `da1 `ty1 `pp1";
/// `CMD_NORMALISE` (`eci_synthlife.c`).
const CMD_NORMALISE: &[u8] = b"`nor";

const THIS: Ref = 1;

#[derive(Debug, Default, Clone, Copy)]
struct Block {
    prev: i32,
    next: i32,
    inuse: i32,
    kind: i32,
    payload: i32,
}

/// `IndexManager`
#[derive(Debug, Default, Clone)]
pub struct IndexManager {
    blocks: Vec<Block>,
    free_head: i32,
    free_tail: i32,
    free_count: i32,
    used_head: i32,
    used_tail: i32,
    used_count: i32,
}

/// `stride` (`INDEX_BLOCK + LINKS`).
const IDX_STRIDE: i32 = 8 + 0x0c;

impl IndexManager {
    fn b(&mut self, h: i32) -> &mut Block {
        &mut self.blocks[(h - 1) as usize]
    }

    /// C: `src/eci/util/eci_memmgr.c`, `mm_thread`.
    fn mm_thread(&mut self, first: i32) -> i32 {
        let cap = self.blocks.len() as i32;
        let mut i = first;
        while i <= cap {
            let b = self.b(i);
            b.prev = i - 1;
            b.next = i + 1;
            i += 1;
        }
        i
    }

    /// C: `src/eci/util/eci_memmgr.c`, `mm_ensureFreeMemory`.
    fn mm_ensureFreeMemory(&mut self) -> bool {
        if self.free_count != 0 {
            return true;
        }
        let cap = self.blocks.len() as i32;
        let per_k = (0x400u32 / IDX_STRIDE as u32) as i32;
        let wanted = if per_k > cap * 2 { per_k } else { cap * 2 };
        self.blocks.resize(wanted as usize, Block::default());
        let first = cap + 1;
        let mut after = self.mm_thread(first);
        self.free_count = after - first;
        after -= 1;
        self.b(after).next = 0;
        if self.free_tail != 0 {
            let t = self.free_tail;
            self.b(t).next = first;
        }
        self.free_tail = after;
        if self.free_head == 0 {
            self.free_head = first;
        }
        true
    }

    /// C: `src/eci/util/eci_memmgr.c`, `mm_newMemory`.
    pub fn sti_newIndex(&mut self) -> u32 {
        if !self.mm_ensureFreeMemory() {
            return 0;
        }
        let h = self.free_head;
        self.free_head = self.b(h).next;
        if self.free_head == 0 {
            self.free_tail = 0;
        } else {
            let f = self.free_head;
            self.b(f).prev = 0;
        }
        self.free_count -= 1;

        let used = self.used_head;
        let b = self.b(h);
        b.inuse = 1;
        b.next = used;
        if self.used_head == 0 {
            self.used_tail = h;
        } else {
            let u = self.used_head;
            self.b(u).prev = h;
        }
        self.b(h).prev = 0;
        self.used_head = h;
        self.used_count += 1;
        h as u32
    }

    pub fn get(&self, id: u32) -> (i32, i32) {
        let b = self.blocks[(id - 1) as usize];
        (b.kind, b.payload)
    }

    /// `ix->kind = kind; ix->payload = payload;`
    pub fn set(&mut self, id: u32, kind: i32, payload: i32) {
        let b = self.b(id as i32);
        b.kind = kind;
        b.payload = payload;
    }

    /// C: `src/eci/util/eci_memmgr.c`, `mm_deleteMemory`.
    pub fn sti_deleteIndex(&mut self, id: u32) {
        let h = id as i32;
        let (prev, next) = {
            let b = self.b(h);
            (b.prev, b.next)
        };
        if h == self.used_head {
            self.used_head = next;
        } else {
            self.b(prev).next = next;
        }
        if h == self.used_tail {
            self.used_tail = prev;
        } else {
            self.b(next).prev = prev;
        }
        self.used_count -= 1;

        let fh = self.free_head;
        *self.b(h) = Block { prev: 0, next: fh, ..Block::default() };
        if self.free_head != 0 {
            self.b(fh).prev = h;
        } else {
            self.free_tail = h;
        }
        self.free_head = h;
        self.free_count += 1;
    }
}

/// `SampleFormat` (`layout`, `rate`, `width`).
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct SampleFormat {
    pub layout: i32,
    pub rate: i32,
    pub width: i32,
}

/// `LAYOUT_PCM`.
const LAYOUT_PCM: i32 = 1;
/// `WIDTH_16`.
const WIDTH_16: i32 = 16;

/// `SynthThread` (`eci_synththread.h`)
#[derive(Debug, Clone)]
pub struct SynthThread {
    pub engine: bool,
    /// `ST_ENGINE_ID`
    pub engine_id: u32,
    /// `ST_FLAGS` (`ea_getCallbackFnFlag`).
    pub flags: u32,
    /// `ST_CORPORA` (`ea_getCorporaVersion`).
    pub corpora: u32,
    /// `ST_POSTED`.
    pub posted: i32,
    /// `ST_SAMPLES`
    pub samples: i32,
    /// `ST_PENDING`
    pub pending: i32,
    /// `ST_LASTMARK`.
    pub lastmark: i32,
    /// `ST_INDEXQ`
    pub indexq: Ref,
    /// `ST_INDEXMGR`.
    pub indexmgr: IndexManager,
    /// `ST_SAMPBUF`
    pub sampbuf: Option<Vec<i16>>,
    /// `ST_SAMPROOM`
    pub samproom: i32,
    /// `ST_SAMPHELD`
    pub sampheld: i32,
    scratch: Vec<i32>,
    /// `ST_ENGERR`.
    pub engerr: i32,
    /// `ST_ROMERR`.
    pub romerr: i32,
    /// `ST_SILENT`.
    pub silent: i32,
    /// `ST_STATUS`.
    pub status: i32,
    /// `ST_STOPPED`.
    pub stopped: i32,
    /// `ST_DIRECT`.
    pub direct: i32,
    /// `ST_OLD_ENGINE`
    pub old_engine: i32,
    /// `ST_FRESH`.
    pub fresh: i32,
    /// `ST_TOLD_CAT`.
    pub told_cat: i32,
    /// `ST_FORMAT`.
    pub format: SampleFormat,
    pub from_engine: [i32; 32],
    pub seq: i32,
    /// `ST_ROMAN`
    pub roman: RomanizerManager,
    /// `ST_OUTFMT`
    pub outfmt: Option<SampleFormat>,
    pub from_engine_log: Vec<(i32, i32)>,
    pub names: Vec<Vec<u8>>,
    /// `ST_CONVERTER`
    pub converter: Option<pcm::PcmResampler>,
}

impl Default for SynthThread {
    /// C: `src/eci/synth/eci_synthlife.c`, `stl_build`.
    fn default() -> Self {
        Self {
            engine: false,
            engine_id: 0,
            flags: 0,
            corpora: 0,
            posted: 0,
            samples: 0,
            pending: 0,
            lastmark: 0,
            indexq: 0,
            indexmgr: IndexManager::default(),
            sampbuf: None,
            samproom: 0,
            sampheld: 0,
            scratch: Vec::new(),
            engerr: 0,
            romerr: 0,
            silent: 0,
            status: 0,
            stopped: 0,
            direct: 0,
            old_engine: -1,
            fresh: 0,
            told_cat: 0,
            format: SampleFormat::default(),
            from_engine: [0; 32],
            seq: 0,
            roman: rz::rz_ctor(true, 0, true),
            outfmt: None,
            from_engine_log: Vec::new(),
            names: Vec::new(),
            converter: None,
        }
    }
}

/// `es_paramFromEngine(ST_STATE(t), param, value)`
pub fn es_paramFromEngine(m: &mut Machine, param: i32, value: i32) {
    if let Some(slot) = usize::try_from(param).ok().and_then(|p| m.host.st.from_engine.get_mut(p)) {
        *slot = value;
    }
    m.host.st.from_engine_log.push((param, value));
}

/// `ROM_LANGUAGE`.
const ROM_LANGUAGE: i32 = 2;
/// `ROM_CONCATENATIVE`.
const ROM_CONCATENATIVE: i32 = 0x3e8;
/// `ERR_ROM_LANG` (`eci_synthlife.c`).
const ERR_ROM_LANG: i32 = -7;

fn rom_calls(m: &mut Machine, calls: Vec<RomCall>) -> R<()> {
    for c in calls {
        match c {
            RomCall::AddTextToEngine(text) => stw_addTextToEngine(m, &text)?,
            RomCall::ProcessRemaining => stw_processRemaining(m)?,
        }
    }
    Ok(())
}

fn rz_oldEngineQueries(m: &mut Machine) -> R<()> {
    let r = &m.host.st.roman;
    if !r.has_thread || r.stopped != 0 || r.pending_len == 0 {
        return Ok(());
    }
    let mut n = 0;
    let mut i = 0;
    let s = &r.pending;
    while i < s.len() && s[i] != 0 {
        if s[i] == b'|' {
            n += 2;
        } else if s[i] == b'\\' {
            i += 1;
        }
        i += 1;
    }
    for _ in 0..n {
        stw_isOldEngine(m)?;
    }
    Ok(())
}

/// `rz_setParam(ST_ROMAN(t), which, value)`.
pub fn rz_setParam(m: &mut Machine, which: i32, value: i32) -> R<i32> {
    let mut calls = Vec::new();
    let rc = rz::rz_setParam(&mut m.host.st.roman, which, value, &mut calls);
    rom_calls(m, calls)?;
    Ok(rc)
}

/// `ew_machine(ST_ENGINE(t))`.
fn machine_of(m: &Machine) -> Ref {
    if m.host.st.engine {
        m.host.ew.machine
    } else {
        0
    }
}

/// `APP_LISTENING(ST_APP(t))`
fn listening(m: &Machine) -> bool {
    m.host.receiver.is_some()
}

fn deliver(m: &mut Machine, msg: Message<'_>) {
    if let Some(r) = m.host.receiver.as_mut() {
        if r(msg) == DATA_ABORT {
            m.host.abort_requested = true;
        }
    }
}

/// C: `src/eci/queue/eci_appqueue.c`, `aq_postUser`.
pub fn aq_postUser(m: &mut Machine, what: i32, value: i32) -> i32 {
    record(m, format_args!("deliver post {what} {value}"));
    let msg = match what {
        APP_INDEX => Message::Index(value),
        APP_WORD_INDEX => Message::WordIndex(value),
        APP_PHONEME_INDEX => Message::PhonemeIndex(value),
        APP_SPEAKING_DONE => Message::Done,
        _ => Message::Other(what, value),
    };
    deliver(m, msg);
    1
}

/// C: `src/eci/queue/eci_appqueue.c`, `aq_sendUser`.
fn aq_sendSamples(m: &mut Machine, bytes: i32) {
    let n = (bytes / 2) as usize;
    if m.host.recording {
        let h = m.host.st.sampbuf.as_ref().map_or(0, |b| fnv(&b[..n]));
        record(m, format_args!("samples {n} {h:08x}"));
        record(m, format_args!("deliver send {APP_SAMPLES} {bytes}"));
    }
    let host = &mut m.host;
    if let (Some(r), Some(buf)) = (host.receiver.as_mut(), host.st.sampbuf.as_ref()) {
        if r(Message::Waveform(&buf[..n])) == DATA_ABORT {
            host.abort_requested = true;
        }
    }
}

// ---- eci_synthback.c -------------------------------------------------------------------------

/// C: `src/eci/synth/eci_synthback.c`, `stb_postEngineError`.
pub fn stb_postEngineError(m: &mut Machine) {
    if m.host.st.engerr != 0 {
        return;
    }
    if !listening(m) {
        return;
    }
    aq_postUser(m, APP_ENGINE_ERROR, 0);
    m.host.st.engerr = 1;
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_postRomanizerError`.
pub fn stb_postRomanizerError(m: &mut Machine, language: i32) {
    if m.host.st.romerr != 0 {
        return;
    }
    if !listening(m) {
        return;
    }
    let what = if language != 0 { APP_ROM_LANG_ERROR } else { APP_ROM_ERROR };
    aq_postUser(m, what, 0);
    m.host.st.romerr = 1;
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_sendSamplesToUser`.
pub fn stb_sendSamplesToUser(m: &mut Machine, count: i32, samples: Ref) {
    let block = take_samples(m, count, samples);
    stb_sendSliceToUser(m, &block);
    m.host.st.scratch = block;
}

fn take_samples(m: &mut Machine, count: i32, samples: Ref) -> Vec<i32> {
    let mut block = std::mem::take(&mut m.host.st.scratch);
    block.clear();
    let bytes = m.mem.slice(samples, 4 * count.max(0) as usize);
    block.extend(bytes.chunks_exact(4).map(|b| i32::from_le_bytes([b[0], b[1], b[2], b[3]])));
    block
}

fn stb_sendSliceToUser(m: &mut Machine, samples: &[i32]) {
    let mut rest = samples;
    while !rest.is_empty() {
        let st = &mut m.host.st;
        let held = st.sampheld as usize;
        let room = (st.samproom / 2).saturating_sub(st.sampheld);
        let take = if st.samproom % 2 == 0 && room > 0 { rest.len().min(room as usize) } else { rest.len() };
        let (now, later) = rest.split_at(take);
        if let Some(buf) = st.sampbuf.as_mut() {
            for (to, from) in buf[held..held + take].iter_mut().zip(now) {
                *to = *from as i16;
            }
        }
        st.sampheld += take as i32;
        rest = later;
        if st.sampheld * 2 == st.samproom {
            if listening(m) {
                let bytes = m.host.st.sampheld * 2;
                aq_sendSamples(m, bytes);
            }
            m.host.st.sampheld = 0;
        }
    }
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_sendRemainingSamplesToUser`.
pub fn stb_sendRemainingSamplesToUser(m: &mut Machine) {
    if m.host.st.sampheld <= 0 {
        return;
    }
    if listening(m) {
        let bytes = m.host.st.sampheld * 2;
        aq_sendSamples(m, bytes);
    }
    m.host.st.sampheld = 0;
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_postIndexToUser`.
pub fn stb_postIndexToUser(m: &mut Machine, id: i32) {
    if id == 0 {
        return;
    }
    let (kind, payload) = m.host.st.indexmgr.get(id as u32);
    match kind {
        MARK_PLAIN => {
            if listening(m) {
                aq_postUser(m, APP_INDEX, payload);
            }
        }
        MARK_SYNCHRONISE => {}
        MARK_STRING | MARK_AUDIO => {
            if listening(m) {
                let what = if kind == MARK_STRING { APP_STRING_INDEX } else { APP_AUDIO_INDEX };
                record(m, format_args!("deliver post {what} {payload}"));
                let host = &mut m.host;
                let name = usize::try_from(payload - 1).ok().and_then(|i| host.st.names.get(i)).map_or(&[][..], |n| &n[..]);
                let msg = if kind == MARK_STRING { Message::StringIndex(name) } else { Message::AudioIndex(name) };
                if let Some(r) = host.receiver.as_mut() {
                    if r(msg) == DATA_ABORT {
                        host.abort_requested = true;
                    }
                }
            }
        }
        MARK_WORD => {
            if listening(m) {
                aq_postUser(m, APP_WORD_INDEX, payload);
            }
        }
        MARK_PHONEME => {}
        _ => {}
    }
    m.host.st.indexmgr.sti_deleteIndex(id as u32);
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_synthCallback`.
pub fn stb_synthCallback(m: &mut Machine, count: i32, samples: Ref) {
    let block = take_samples(m, count, samples);
    stb_synthSlice(m, &block);
    m.host.st.scratch = block;
}

fn stb_synthSlice(m: &mut Machine, samples: &[i32]) {
    let converted = m.host.st.converter.as_mut().and_then(|c| pcm_cvt_convert(c, samples));
    let out: &[i32] = converted.as_deref().unwrap_or(samples);
    if m.host.st.sampbuf.is_some() {
        stb_sendSliceToUser(m, out);
    }
}

/// C: `src/eci/sound/eci_pcm.c`, `pcm_cvt_convert`.
fn pcm_cvt_convert(c: &mut pcm::PcmResampler, src: &[i32]) -> Option<Vec<i32>> {
    if src.is_empty() || c.to == c.from {
        return None;
    }
    let want = pcm::pcm_resample_count(c, src.len() as u32);
    let mut out = vec![0i32; want as usize];
    let made = pcm::pcm_resample(c, src, &mut out);
    out.truncate(made as usize);
    Some(out)
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_synthIndexCallback`.
pub fn stb_synthIndexCallback(m: &mut Machine, id: i32) {
    if m.host.st.sampbuf.is_some() {
        stb_sendRemainingSamplesToUser(m);
    }
    stb_postIndexToUser(m, id);
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_phonemeCallback`.
pub fn stb_phonemeCallback(m: &mut Machine, phoneme: i32, k: u32) -> R<()> {
    if stw_isOldEngine(m)? == 0 {
        return Ok(());
    }
    let id = m.host.st.indexmgr.sti_newIndex();
    if id != 0 {
        m.host.st.indexmgr.set(id, MARK_PHONEME, phoneme);
        if ew_insertDelayedSynthesisIndex(m, id as i32, k)? != 0 {
            stb_postEngineError(m);
        }
    } else if listening(m) {
        aq_postUser(m, APP_INDEX_LOST, 0);
    }
    Ok(())
}

/// `stb_queueIsEmpty(ST_INDEXQ(t))`
fn indexq_is_empty(m: &mut Machine) -> R<bool> {
    let q = m.host.st.indexq;
    let is_empty = m.mem.i32(m.mem.i32(q + index_queue::VT));
    Ok(m.call_handle(is_empty, &[q])? != 0)
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_wordCallback`.
pub fn stb_wordCallback(m: &mut Machine, n: i32) -> R<()> {
    let mut n = n;
    let mut done = false;

    if n > m.host.st.samples {
        n = m.host.st.samples;
    }
    m.host.st.samples -= n;
    m.host.st.lastmark -= n;
    if m.host.st.lastmark < 0 {
        m.host.st.lastmark = 0;
    }

    while !indexq_is_empty(m)? && !done {
        let q = m.host.st.indexq;
        n -= iq_reduceLeadTime(m, q, n as u32)? as i32;
        if sti_indexDue(m, q)? != 0 {
            let id = iq_remove(m, q)?;
            if ew_insertSynthesisIndex(m, id)? != 0 {
                stb_postEngineError(m);
            }
        } else {
            done = n == 0;
        }
    }
    Ok(())
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_wordIndexCallback`.
pub fn stb_wordIndexCallback(m: &mut Machine, place: i32) -> R<()> {
    let id = m.host.st.indexmgr.sti_newIndex();
    if id != 0 {
        m.host.st.indexmgr.set(id, MARK_WORD, place);
        if ew_insertSynthesisIndex(m, id as i32)? != 0 {
            stb_postEngineError(m);
        }
    }
    Ok(())
}

/// C: `src/eci/synth/eci_synthback.c`, `stb_annoCallback`.
pub fn stb_annoCallback(m: &mut Machine, param: i32, value: i32) {
    es_paramFromEngine(m, param, value);
}

/// `stb_staticSynthCallback(int32_t count, int32_t *samples, void *self)`
pub fn h_stb_staticSynthCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    stb_synthCallback(m, a[0], a[1]);
    Ok(0)
}

/// `stb_staticSynthIndexCallback(int32_t id, void *self)`
pub fn h_stb_staticSynthIndexCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    stb_synthIndexCallback(m, a[0]);
    Ok(0)
}

/// `stb_staticWordCallback(int32_t n, void *self)`
pub fn h_stb_staticWordCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    stb_wordCallback(m, a[0])?;
    Ok(0)
}

/// `stb_staticWordIndexCallback(int32_t where, void *self)`
pub fn h_stb_staticWordIndexCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    stb_wordIndexCallback(m, a[0])?;
    Ok(0)
}

/// `stb_staticPhonemeCallback(int32_t phoneme, uint32_t k, void *self)`
pub fn h_stb_staticPhonemeCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    stb_phonemeCallback(m, a[0], a[1] as u32)?;
    Ok(0)
}

/// `stb_staticAnnoCallback(int32_t param, int32_t value, void *self)`
pub fn h_stb_staticAnnoCallback(m: &mut Machine, a: &[i32]) -> R<i32> {
    stb_annoCallback(m, a[0], a[1]);
    Ok(0)
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_clearErrors`.
pub fn stw_clearErrors(m: &mut Machine) -> i32 {
    m.host.st.engerr = 0;
    m.host.st.romerr = 0;
    m.host.st.silent = 0;
    OK
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_filterText`.
pub fn stw_filterText(text: &[u8]) -> &[u8] {
    text
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_isOldEngine`.
pub fn stw_isOldEngine(m: &mut Machine) -> R<i32> {
    if !m.host.st.engine {
        return Ok(1);
    }
    let old = (ew_queryInterface(m, 3)? == 0) as i32;
    m.host.st.old_engine = old;
    Ok(old)
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_addTextToEngine`.
pub fn stw_addTextToEngine(m: &mut Machine, text: &[u8]) -> R<()> {
    if text.last() != Some(&b' ') {
        m.host.st.samples += 1;
    }
    m.host.st.samples += text.len() as i32;

    let mut escaped = false;
    for &c in text.iter().take_while(|&&c| c != 0) {
        if !escaped && c == b'\\' {
            m.host.st.samples -= 1;
            escaped = true;
        } else {
            escaped = false;
        }
    }

    if ew_processSentences(m, Some(text))? != 0 {
        stb_postEngineError(m);
    }
    Ok(())
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_processRemaining`.
pub fn stw_processRemaining(m: &mut Machine) -> R<()> {
    let mut left: Option<Vec<u8>> = None;
    rz_oldEngineQueries(m)?;
    let n = rz::rz_processRemaining(&mut m.host.st.roman, &mut left);
    if n == -1 {
        stb_postRomanizerError(m, 0);
    } else if n == 0 {
        left = None;
    }

    if ew_processRemaining(m, left.as_deref())? != 0 {
        stb_postEngineError(m);
    }

    if m.host.st.samples > 0 {
        let n = m.host.st.samples;
        stb_wordCallback(m, n)?;
    }
    Ok(())
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_removeCharsFromEngine`.
pub fn stw_removeCharsFromEngine(m: &mut Machine, n: i32) -> R<()> {
    stb_wordCallback(m, n)
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_shutDown`.
pub fn stw_shutDown(m: &mut Machine) {
    if m.host.st.pending != 0 {
        return;
    }
    m.host.st.samples = 0;
    m.host.st.lastmark = 0;
    if m.host.st.sampbuf.is_some() {
        stb_sendRemainingSamplesToUser(m);
    }
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_stopSynthesis`.
pub fn stw_stopSynthesis(m: &mut Machine, seq: i32) {
    if m.host.st.pending == 0 {
        aq_postUser(m, APP_SPEAKING_DONE, seq);
    }
}

use crate::eci::env::ev_engineHz;

/// C: `src/eci/synth/eci_synthwork.c`, `stw_createAudioConverter`.
pub fn stw_createAudioConverter(m: &mut Machine, fmt: SampleFormat) -> R<i32> {
    let wanted = fmt.rate;
    let native = ev_engineHz(wanted);
    if native == 0 {
        return Ok(ERR_BAD_RATE);
    }

    let mut rc;
    if native == wanted {
        rc = OK;
        m.host.st.converter = None;
    } else {
        let c = m.host.st.converter.get_or_insert_with(|| {
            let mut r = pcm::PcmResampler::default();
            pcm::pcm_resample_start(&mut r, 1, 1, pcm::cvt_method());
            r
        });
        c.from = native;
        let to = wanted;
        rc = if c.from <= 0 || to < c.from {
            -1
        } else {
            let from = c.from;
            pcm::pcm_resample_end(c);
            if pcm::pcm_resample_start(c, from, to, pcm::cvt_method()) != 0 {
                OK
            } else {
                -1
            }
        };
    }

    if rc == OK {
        m.host.st.direct = 1;
        let line = if native == RATE_8000 { CMD_RATE_8000 } else { CMD_RATE_11025 };
        rc = ew_processRemaining(m, Some(line))?;
        m.host.st.direct = 0;

        if rc == OK {
            let d = machine_of(m);
            let hz = if native == RATE_8000 || native == RATE_11025 { 0 } else { native };
            setNativeSampleRate(m, d, hz)?;
            m.host.st.format = fmt;
        }
    }
    if rc != OK {
        m.host.st.converter = None;
    }
    Ok(rc)
}

/// C: `src/eci/synth/eci_synthwork.c`, `stw_engineInitialize`.
pub fn stw_engineInitialize(m: &mut Machine) -> R<bool> {
    if m.host.st.flags & STF_ROMANIZING != 0 {
        return Err(m.fault("STF_ROMANIZING: a language that needs a romanizer is not supported"));
    } else if m.host.st.flags & STF_WORD_STARTS != 0 {
        let f = m.handle_of(h_stb_staticWordCallback);
        ew_registerWordCallback(m, f, THIS)?;
    }
    if m.host.st.flags & STF_WORD_MARKS != 0 {
        ew_registerWordIndexCallback(m, 0, THIS)?;
    }

    let f = m.handle_of(h_stb_staticSynthIndexCallback);
    ew_registerIndexCallback(m, f, THIS)?;
    let f = m.handle_of(h_stb_staticPhonemeCallback);
    ew_registerPhonemeCallback(m, f, THIS)?;
    let f = m.handle_of(h_stb_staticAnnoCallback);
    ew_registerAnnoCallback(m, f, THIS)?;

    let f = m.handle_of(h_stb_staticSynthCallback);
    let ok = !(ew_setSynthToCallback(m, f, THIS)? != 0 || ew_clearInput(m)? != 0 || ew_flush(m, 0)? != 0);
    Ok(ok)
}

// ---- eci_synthrun.c ----------------------------------------------------------------------------

fn finished(m: &mut Machine) {
    m.host.st.pending -= 1;
}

fn toldConcat(m: &mut Machine) -> R<()> {
    stw_processRemaining(m)?;
    finished(m);
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeEmphasisRun`.
pub fn changeEmphasisRun(m: &mut Machine) -> R<()> {
    record(m, format_args!("run changeEmphasisRun"));
    toldConcat(m)
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeSpeedRun`.
pub fn changeSpeedRun(m: &mut Machine, v: i32) -> R<()> {
    record(m, format_args!("run changeSpeedRun {v}"));
    toldConcat(m)
}

/// C: `src/eci/synth/eci_synthrun.c`, `changePitchRun`.
pub fn changePitchRun(m: &mut Machine, v: i32) -> R<()> {
    record(m, format_args!("run changePitchRun {v}"));
    toldConcat(m)
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeFluctuationRun`.
pub fn changeFluctuationRun(m: &mut Machine, v: i32) -> R<()> {
    record(m, format_args!("run changeFluctuationRun {v}"));
    toldConcat(m)
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeVolumeRun`.
pub fn changeVolumeRun(m: &mut Machine, v: i32) -> R<()> {
    record(m, format_args!("run changeVolumeRun {v}"));
    stw_processRemaining(m)?;
    finished(m);
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `setPhonemeIndiciesRun`.
pub fn setPhonemeIndiciesRun(m: &mut Machine, on: i32) -> R<()> {
    record(m, format_args!("run setPhonemeIndiciesRun {on}"));
    stw_processRemaining(m)?;
    ew_wantPhonemeIndices(m, on)?;
    es_paramFromEngine(m, 4, on);
    finished(m);
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeVoiceRun`.
pub fn changeVoiceRun(m: &mut Machine, voice: i32) -> R<()> {
    record(m, format_args!("run changeVoiceRun {voice}"));
    stw_processRemaining(m)?;
    es_paramFromEngine(m, 16, voice);
    let fmt = m.host.st.format;
    stw_createAudioConverter(m, fmt)?;
    finished(m);
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeRomParamRun`.
pub fn changeRomParamRun(m: &mut Machine, param: i32, value: i32) -> R<()> {
    record(m, format_args!("run changeRomParamRun {param} {value}"));
    if param == 14 && (m.host.st.flags & STF_WORD_MARKS) != 0 {
        let f = if value == 1 { m.handle_of(h_stb_staticWordIndexCallback) } else { 0 };
        ew_registerWordIndexCallback(m, f, THIS)?;
    }
    if rz_setParam(m, param, value)? == -1 {
        stb_postRomanizerError(m, 0);
        return Ok(());
    }
    finished(m);
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `markRun`.
fn markRun(m: &mut Machine, kind: i32, payload: i32) -> R<()> {
    if m.host.st.flags & STF_ROMANIZING != 0 {
        return Err(m.fault("STF_ROMANIZING: a language that needs a romanizer is not supported"));
    }
    let id = m.host.st.indexmgr.sti_newIndex();
    if id != 0 {
        m.host.st.indexmgr.set(id, kind, payload);
        if m.host.st.samples == 0 {
            if ew_insertSynthesisIndex(m, id as i32)? != 0 {
                stb_postEngineError(m);
            }
        } else {
            let q = m.host.st.indexq;
            let off = m.host.st.samples - m.host.st.lastmark;
            if iq_addOffsetFromLast(m, q, id as i32, off as u32)? == 0 {
                aq_postUser(m, APP_INDEX_LOST, 0);
            }
        }
        m.host.st.lastmark = m.host.st.samples;
    } else if listening(m) {
        aq_postUser(m, APP_INDEX_LOST, 0);
    }
    finished(m);
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `insertIndexRun`.
pub fn insertIndexRun(m: &mut Machine, index: i32) -> R<()> {
    record(m, format_args!("run insertIndexRun {index}"));
    markRun(m, MARK_PLAIN, index)
}

/// C: `src/eci/synth/eci_synthrun.c`, `insertStringIndexRun`.
pub fn insertNamedIndexRun(m: &mut Machine, name: &[u8], audio: bool) -> R<()> {
    m.host.st.names.push(name.to_vec());
    let payload = m.host.st.names.len() as i32;
    markRun(m, if audio { MARK_AUDIO } else { MARK_STRING }, payload)
}

/// C: `src/eci/synth/eci_synthrun.c`, `changeSpeedStringRun`, `changePitchStringRun`, `changeFluctuationStringRun`.
pub fn changeNamedRun(m: &mut Machine) -> R<()> {
    toldConcat(m)
}

/// C: `src/eci/synth/eci_synthrun.c`, `addParamRun`.
pub fn addParamRun(m: &mut Machine, text: &[u8]) -> R<()> {
    record(m, format_args!("run addParamRun {} {}", super::hex(Some(text)), text.len()));
    let mut calls = Vec::new();
    if rz::rz_addParam(&mut m.host.st.roman, text, text.len() as i32, &mut calls) == -1 {
        stb_postRomanizerError(m, 0);
        return Ok(());
    }
    rom_calls(m, calls)?;
    m.host.st.pending -= text.len() as i32;
    Ok(())
}

/// C: `src/eci/synth/eci_synthrun.c`, `synthesizeRun`.
pub fn synthesizeRun(m: &mut Machine, seq: i32) -> R<()> {
    record(m, format_args!("run synthesizeRun"));
    m.host.st.pending -= 1;
    let was_last = m.host.st.pending == 0;

    if was_last {
        stw_processRemaining(m)?;
    }
    stw_shutDown(m);
    stw_stopSynthesis(m, seq);
    Ok(())
}

// ---- eci_synthtext.c ---------------------------------------------------------------------------

/// C: `src/eci/synth/eci_synthtext.c`, `addTextRun`.
pub fn addTextRun(m: &mut Machine, text: &[u8], last: i32) -> R<()> {
    record(m, format_args!("run addTextRun {} {} {last}", super::hex(Some(text)), text.len()));
    let asked = text.len() as i32;

    if text.len() >= 2 && text[0] == b'`' && text[1] == b'*' {
        stw_isOldEngine(m)?;
        m.host.st.pending -= asked;
        return Ok(());
    }

    let source = &text[..text.iter().position(|&c| c == 0).unwrap_or(text.len())];
    let filtered = stw_filterText(source);
    let len = filtered.len() as i32;
    if len < asked {
        m.host.st.pending -= asked - len;
    } else if len > asked {
        m.host.st.pending += len - asked;
    }

    let mut calls = Vec::new();
    if rz::rz_addText(&mut m.host.st.roman, filtered, len, last, &mut calls) == -1 {
        stb_postRomanizerError(m, 0);
        return Ok(());
    }
    rom_calls(m, calls)?;

    loop {
        let mut sentence = None;
        rz_oldEngineQueries(m)?;
        let n = rz::rz_processSentence(&mut m.host.st.roman, &mut sentence, 0);
        if n == -1 {
            stb_postRomanizerError(m, 0);
            return Ok(());
        }
        if n == 0 {
            break;
        }
        let s = sentence.unwrap_or_default();
        let n = (n as usize).min(s.len());
        stw_addTextToEngine(m, &s[..n])?;
    }

    m.host.st.pending -= len;
    Ok(())
}

// ---- eci_synthbuf.c ----------------------------------------------------------------------------

/// `stf_reportingOff`.
fn stf_reportingOff(m: &mut Machine) -> R<()> {
    if m.host.st.flags & STF_ROMANIZING != 0 {
        ew_registerUserIndexCallback(m, 0, THIS)?;
    } else if m.host.st.flags & STF_WORD_STARTS != 0 {
        ew_registerWordCallback(m, 0, THIS)?;
    }
    Ok(())
}

/// `stf_reportingOn`.
fn stf_reportingOn(m: &mut Machine) -> R<()> {
    if m.host.st.flags & STF_ROMANIZING != 0 {
        return Err(m.fault("STF_ROMANIZING: a language that needs a romanizer is not supported"));
    } else if m.host.st.flags & STF_WORD_STARTS != 0 {
        let f = m.handle_of(h_stb_staticWordCallback);
        ew_registerWordCallback(m, f, THIS)?;
    }
    Ok(())
}

/// C: `src/eci/synth/eci_synthbuf.c`, `stf_registerSampleBuffer`.
pub fn stf_registerSampleBuffer(m: &mut Machine, samples: Option<usize>, fmt: &mut SampleFormat) -> R<i32> {
    let bytes = samples.map_or(0, |n| 2 * n as i32);
    record(m, format_args!("run stf_registerSampleBuffer {} {bytes} 1", samples.is_some() as i32));
    if m.host.st.posted != 0 {
        return Ok(ERR_REFUSED);
    }
    if m.host.st.outfmt.is_some() {
        return Ok(ERR_HAVE_FILE);
    }
    let Some(n) = samples else {
        m.host.st.sampbuf = None;
        m.host.st.sampheld = 0;
        return Ok(OK);
    };
    if bytes == 0 || (bytes & 1) != 0 {
        return Ok(ERR_BAD_ARG);
    }
    if fmt.layout == 0 {
        fmt.layout = LAYOUT_PCM;
    }
    if fmt.width == 0 {
        fmt.width = WIDTH_16;
    }
    if fmt.rate == 0 {
        fmt.rate = RATE_11025;
    }
    if fmt.layout != LAYOUT_PCM || fmt.width != WIDTH_16 || ev_engineHz(fmt.rate) == 0 {
        return Ok(ERR_BAD_FORMAT);
    }

    stf_reportingOff(m)?;
    let mut rc = OK;
    m.host.st.direct = 1;
    let f = m.handle_of(h_stb_staticSynthCallback);
    if ew_setSynthToCallback(m, f, THIS)? != 0 || ew_processRemaining(m, Some(CMD_SAMPLES))? != 0 {
        rc = ERR_ENGINE_ST;
    }
    if rc == OK {
        rz_setParam(m, ROM_CONCATENATIVE, 0)?;
    }
    m.host.st.direct = 0;

    m.host.st.sampbuf = Some(vec![0; n]);
    m.host.st.samproom = bytes;
    m.host.st.sampheld = 0;
    let rc = if stw_createAudioConverter(m, *fmt)? != 0 { ERR_ENGINE_ST } else { OK };

    stf_reportingOn(m)?;
    Ok(rc)
}

/// `ERR_HAVE_FILE`.
pub const ERR_HAVE_FILE: i32 = -10;
/// `ERR_HAVE_SAMP`.
pub const ERR_HAVE_SAMP: i32 = -11;
/// `CMD_PHONEMES_OFF`.
const CMD_PHONEMES_OFF: &[u8] = b"`espr0 `esp1";

/// C: `src/eci/synth/eci_synthbuf.c`, `stf_deleteAudioFormat`.
pub fn stf_deleteAudioFormat(m: &mut Machine) -> i32 {
    if m.host.st.posted != 0 {
        return ERR_REFUSED;
    }
    m.host.st.outfmt = None;
    m.host.st.silent = 0;
    OK
}

/// C: `src/eci/synth/eci_synthbuf.c`, `stf_newAudioFormat`.
pub fn stf_newAudioFormat(m: &mut Machine, want: SampleFormat) -> R<i32> {
    if m.host.st.posted != 0 {
        return Ok(ERR_REFUSED);
    }
    if m.host.st.sampbuf.is_some() {
        return Ok(ERR_HAVE_SAMP);
    }
    // `sm_replaceDefaultFieldsWithValues`.
    let mut want = want;
    if want.layout == 0 {
        want.layout = LAYOUT_PCM;
    }
    if want.width == 0 {
        want.width = WIDTH_16;
    }
    if want.rate == 0 {
        want.rate = RATE_11025;
    }
    if m.host.st.outfmt == Some(want) {
        return Ok(OK);
    }
    if m.host.st.outfmt.is_some() {
        stf_deleteAudioFormat(m);
    }
    m.host.st.outfmt = Some(want);
    let mut rc = OK;

    stf_reportingOff(m)?;
    if m.host.st.flags & STF_ROMANIZING != 0 {
        return Err(m.fault("STF_ROMANIZING: a language that needs a romanizer is not supported"));
    } else if m.host.st.flags & STF_WORD_STARTS != 0 {
        let f = m.handle_of(h_stb_staticWordCallback);
        ew_registerWordCallback(m, f, THIS)?;
    }
    if stw_createAudioConverter(m, want)? != 0 {
        rc = ERR_ENGINE_ST;
    }
    rz_setParam(m, ROM_CONCATENATIVE, 1)?;
    if ew_processRemaining(m, Some(CMD_PHONEMES_OFF))? != 0 {
        stb_postEngineError(m);
    }
    Ok(rc)
}

// ---- eci_synthlife.c ---------------------------------------------------------------------------

/// C: `src/eci/synth/eci_synthlife.c`, `stl_initialize`.
pub fn stl_initialize(m: &mut Machine, language: u32, flags: u32, corpora: u32) -> R<i32> {
    record(m, format_args!("run stl_initialize 1"));
    m.host.st.engine = false;
    m.host.st.engine_id = 0;

    if m.host.ew.machine == 0 {
        ew_ctor(m)?;
        ew_addRef(m)?;
        if ew_start(m)? != 0 {
            return Ok(ERR_NO_LANG);
        }
    }
    if m.host.st.indexq == 0 {
        let q = m.mem.calloc(index_queue::SIZE as usize, 1);
        sti_indexQueueCtor(m, q)?;
        m.host.st.indexq = q;
    }

    m.host.st.flags = flags;
    m.host.st.corpora = corpora;
    let mut rc = OK;

    ew_wantPhonemeIndices(m, 0)?;
    es_paramFromEngine(m, 4, 0);
    let f = m.handle_of(h_stb_staticAnnoCallback);
    ew_registerAnnoCallback(m, f, THIS)?;

    if flags & STF_ROMANIZING != 0 {
        ew_registerUserIndexCallback(m, 0, THIS)?;
    } else if flags & STF_WORD_STARTS != 0 {
        ew_registerWordCallback(m, 0, THIS)?;
    }

    m.host.st.direct = 1;
    if ew_processRemaining(m, Some(CMD_DEFAULTS))? != 0 {
        rc = ERR_ENGINE_ST;
    }
    if corpora > 0 && ew_processRemaining(m, Some(CMD_NORMALISE))? != 0 {
        rc = ERR_ENGINE_ST;
    }
    m.host.st.direct = 0;

    m.host.st.engine = true;
    if rc != OK || !stw_engineInitialize(m)? {
        m.host.st.engine = false;
        return Ok(rc);
    }

    stw_isOldEngine(m)?;

    m.host.st.engine_id = language;
    es_paramFromEngine(m, 2, language as i32);
    if rz_setParam(m, ROM_LANGUAGE, language as i32)? == -1 {
        rc = ERR_ROM_LANG;
    }
    Ok(rc)
}

/// C: `src/eci/synth/eci_synthlife.c`, `stl_stop`.
pub fn stl_stop(m: &mut Machine) -> R<i32> {
    record(m, format_args!("run stl_stop"));
    let mut rc = OK;

    if m.host.st.engine && ew_flush(m, 1)? != 0 {
        rc = ERR_ENGINE_ST;
    }
    rz::rz_stop(&mut m.host.st.roman);
    rz::rz_clear(&mut m.host.st.roman);

    if m.host.st.engine && ew_flush(m, 0)? != 0 {
        rc = ERR_ENGINE_ST;
    }

    let q = m.host.st.indexq;
    if q != 0 {
        m.mem.set_u32(q + index_queue::TOTAL, 0);
        el_listReset(m, q)?;
    }

    let st = &mut m.host.st;
    st.sampheld = 0;
    st.samples = 0;
    st.lastmark = 0;
    st.pending = 0;
    st.stopped = 0;
    st.posted = 0;
    st.seq = 0;
    st.names.clear();
    rz::rz_resume(&mut st.roman);
    m.host.abort_requested = false;
    Ok(rc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_index_goes_through_its_handle_and_back() {
        let mut im = IndexManager::default();
        assert_eq!(im.sti_newIndex(), 1);
        assert_eq!(im.sti_newIndex(), 2);
        im.sti_deleteIndex(1);
        assert_eq!(im.sti_newIndex(), 1);
        im.sti_deleteIndex(2);
        im.sti_deleteIndex(1);
        assert_eq!(im.sti_newIndex(), 1);
        assert_eq!(im.sti_newIndex(), 2);
        for _ in 0..60 {
            im.sti_newIndex();
        }
        assert_eq!(im.sti_newIndex(), 63);
    }

    #[test]
    fn samples_are_handed_over_whenever_the_buffer_fills() {
        use std::sync::{Arc, Mutex};

        let taken: Arc<Mutex<Vec<Vec<i16>>>> = Arc::default();
        let mut m = Machine::new();
        let log = Arc::clone(&taken);
        m.host.receiver = Some(Box::new(move |message| {
            if let Message::Waveform(samples) = message {
                log.lock().unwrap().push(samples.to_vec());
            }
            0
        }));
        m.host.st.sampbuf = Some(vec![0; 7]);
        m.host.st.samproom = 14;
        let samples: Vec<i32> = (1..=20).collect();
        stb_sendSliceToUser(&mut m, &samples[..5]);
        stb_sendSliceToUser(&mut m, &[]);
        stb_sendSliceToUser(&mut m, &samples[5..]);
        stb_sendRemainingSamplesToUser(&mut m);
        let taken = taken.lock().unwrap();
        assert_eq!(taken.iter().map(Vec::len).collect::<Vec<_>>(), [7, 7, 6]);
        assert_eq!(taken.concat(), (1..=20).collect::<Vec<i16>>());
    }
}
