//! Translated from `src/klatt/klatt_run.c`.

use std::sync::Arc;

use crate::klatt::rates::{klatt_buildRateTables, KLATT_CO_COUNT, KLATT_EX_COUNT, KLATT_RATE_MAX, KLATT_RATE_MIN};
use crate::klatt::{
    klattSetVolumeMultiplier, klatt_delete, klatt_new, KlattClose, KlattConstParms, KlattOpen, KlattSetConstParms, KlattSetRateTables, KlattState,
    KlattSynth,
};

use crate::bridge::layout::{cell, delta_lang, index_queue, klatt_const_parms, klatt_samples, last_glob, parm_assignments, synth_device};
use crate::bridge::*;
use crate::delta::deltaHeapCleanup;
use crate::delta::layout::{delta_fixed_int, state, vars, DELTA_FIXED_ONE, DG_FIXED};
use crate::delta::libc::{cpp_delete, cpp_new, ralStrIcmp};
use crate::machine::{Jump, Machine, R};
use crate::mem::Ref;

/// `Cell.pad`
const CELL_PAD: i32 = 0x0000;

const FRAME_WORDS: i32 = 62;
/// `BUF_100_BYTES`.
const BUF_100_BYTES: i32 = 0x100;
/// `BUF_140_BYTES` (`sizeof(LastGlob)`).
const BUF_140_BYTES: i32 = last_glob::SIZE;
/// `BUF_4_BYTES`.
const BUF_4_BYTES: i32 = 0x004;
/// `MS_PER_SECOND`.
const MS_PER_SECOND: i32 = 1000;
const IDLE_HOLD: i32 = 2000;
/// `DELTA_NO_ROOM`.
const DELTA_NO_ROOM: i32 = -2;
/// `PARM_NAMES_COUNT`.
const PARM_NAMES_COUNT: usize = (FRAME_WORDS + 1) as usize;
const PARM_MS: i32 = FRAME_WORDS;
/// `SLOT_NONE`.
const SLOT_NONE: i8 = -10;

const DEFAULT_FRAME: [i32; FRAME_WORDS as usize] = [
    5, 1000, 60, 50, 0, 0, 0, 0, 0, 500, 60, 0, 0, 1500, 90, 2500, 150, 3250, 200, 3700, 200, 5000, 500, 6300, 500, 7500, 600, 280, 90, 280, 90, 250,
    90, 250, 90, 0, 0, 0, 0, 0, 0, 0, 0, 0, 80, 200, 350, 1000, 800, 1000, 1500, 1500, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
];

/// `parmNames`
const PARM_NAMES: [&[u8]; PARM_NAMES_COUNT] = [
    b"ui", b"f0", b"av", b"oq", b"tl", b"fl", b"di", b"ah", b"af", b"f1", b"b1", b"df1", b"db1", b"f2", b"b2", b"f3", b"b3", b"f4", b"b4", b"f5",
    b"b5", b"f6", b"b6", b"f7", b"b7", b"f8", b"b8", b"fnp", b"bnp", b"fnz", b"bnz", b"ftp", b"btp", b"ftz", b"btz", b"a1f", b"a2f", b"a3f", b"a4f",
    b"a5f", b"a6f", b"a7f", b"a8f", b"ab", b"b1f", b"b2f", b"b3f", b"b4f", b"b5f", b"b6f", b"b7f", b"b8f", b"anv", b"a1v", b"a2v", b"a3v", b"a4v",
    b"a5v", b"a6v", b"a7v", b"a8v", b"atv", b"ms",
];

/// `DT_LANG(d)`.
fn dt_lang(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::DLANG)
}

/// `DL_DEVICE(DT_LANG(d))`.
fn dt_device(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(dt_lang(m, d) + delta_lang::DEVICE)
}

fn with_klatt<T>(m: &mut Machine, h: Ref, none: T, f: impl FnOnce(&mut KlattState) -> T) -> R<T> {
    if h == 0 {
        return Ok(none);
    }
    let mut k: Box<KlattState> = m.obj_take(h)?;
    let v = f(&mut k);
    m.obj_restore(h, k)?;
    Ok(v)
}

fn built_table(m: &mut Machine, h: Ref) -> R<Arc<[i16]>> {
    let t: Box<Arc<[i16]>> = m.obj_take(h)?;
    let v = Arc::clone(&t);
    m.obj_restore(h, t)?;
    Ok(v)
}

/// `last->cp = cp`
fn store_cp(m: &mut Machine, at: Ref, cp: &KlattConstParms) {
    use klatt_const_parms as k;
    m.mem.set_i32(at + k::UNKNOWN_00, cp.unknown_00);
    m.mem.set_i32(at + k::SAMPLE_RATE, cp.sample_rate);
    m.mem.set_i32(at + k::UNKNOWN_08, cp.unknown_08);
    m.mem.set_i32(at + k::N_FORMANTS, cp.n_formants);
    m.mem.set_i16(at + k::UNKNOWN_10, cp.unknown_10);
    m.mem.set_i16(at + k::UNKNOWN_12, cp.unknown_12);
    m.mem.set_i32(at + k::UNKNOWN_14, cp.unknown_14);
    m.mem.set_i32(at + k::UNKNOWN_18, cp.unknown_18);
    m.mem.set_i32(at + k::UNKNOWN_1C, cp.unknown_1c);
    m.mem.set_i32(at + k::UNKNOWN_20, cp.unknown_20);
    m.mem.set_i32(at + k::UNKNOWN_24, cp.unknown_24);
    m.mem.set_i32(at + k::UNKNOWN_28, cp.unknown_28);
    m.mem.set_i32(at + k::UNKNOWN_2C, cp.unknown_2c);
    m.mem.set_i32(at + k::UNKNOWN_30, cp.unknown_30);
    m.mem.set_i32(at + k::UNKNOWN_34, cp.unknown_34);
    let error_fn = m.handle_of(h_errorIgnore);
    m.mem.set_i32(at + k::ERROR_FN, error_fn);
    m.mem.set_i32(at + k::CALLBACK_MODE, cp.callback_mode);
    let samples_fn = m.handle_of(h_ourKlattCallback);
    m.mem.set_i32(at + k::SAMPLES_FN, samples_fn);
}

fn h_errorIgnore(m: &mut Machine, _args: &[i32]) -> R<i32> {
    errorIgnore(m)
}

pub fn h_ourKlattCallback(m: &mut Machine, args: &[i32]) -> R<i32> {
    ourKlattCallback(m, args[0], args[1])
}

fn deliver_samples(m: &mut Machine, d: Ref, samples: &[i32]) -> R<i32> {
    let mark = m.mem.stack_mark();
    let n = samples.len() as i32;
    let s = m.mem.stack_alloc((klatt_samples::SIZE + 4 * n) as usize);
    let at = s + klatt_samples::SIZE;
    m.mem.set_i32(s + klatt_samples::COUNT, n);
    m.mem.set_i32(s + klatt_samples::SAMPLES, at);
    for (i, &v) in samples.iter().enumerate() {
        m.mem.set_i32(at + 4 * i as i32, v);
    }
    let rc = ourKlattCallback(m, d, s)?;
    m.mem.stack_release(mark);
    Ok(rc)
}

fn read_frame(m: &Machine, frame: Ref) -> [i32; FRAME_WORDS as usize] {
    let mut f = [0i32; FRAME_WORDS as usize];
    for (i, v) in f.iter_mut().enumerate() {
        *v = m.mem.i32(frame + 4 * i as i32);
    }
    f
}

/// C: `src/klatt/klatt_run.c`, `finishSynthesis`.
pub fn finishSynthesis(m: &mut Machine, d: Ref) -> R<()> {
    let lang = dt_lang(m, d);
    let dev = m.mem.i32(lang + delta_lang::DEVICE);

    let k = m.mem.i32(lang + delta_lang::KLATT);
    with_klatt(m, k, (), KlattClose)?;
    m.mem.set_i32(dev + synth_device::OPEN, 0);
    let now = clock(m)?;
    m.mem.set_i32(dev + synth_device::LAST_CLOCK, now);
    m.mem.set_i32(dev + synth_device::PLAYING, 0);
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `sleepCycleCallback`.
pub fn sleepCycleCallback(m: &mut Machine, dev: Ref, letGo: i32) -> R<i32> {
    if letGo != 0 {
        return Ok(0);
    }
    if m.mem.i32(dev + synth_device::PLAYING) != 0 {
        return Ok(1);
    }
    let last = m.mem.i32(dev + synth_device::LAST_CLOCK);
    if last.wrapping_add(IDLE_HOLD) >= clock(m)? {
        return Ok(1);
    }
    Ok(0)
}

/// C: `src/klatt/klatt_run.c`, `deleteOutputDevice`.
pub fn deleteOutputDevice(m: &mut Machine, d: Ref) -> R<()> {
    let dev = dt_device(m, d);

    if m.mem.i32(dev + synth_device::SLEEPCYCLE) != -1 {
        let h = deleteSleepCycle(m, m.mem.i32(dev + synth_device::SLEEPCYCLE))?;
        m.mem.set_i32(dev + synth_device::SLEEPCYCLE, h);
    }
    sleepCycleCallback(m, dev, 1)?;
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `synthDevicePlaying`.
pub fn synthDevicePlaying(m: &mut Machine, d: Ref) -> R<i32> {
    let dev = dt_device(m, d);
    Ok(m.mem.i32(dev + synth_device::PLAYING))
}

/// C: `src/klatt/klatt_run.c`, `holdSynthDevice`.
pub fn holdSynthDevice(_m: &mut Machine, _d: Ref, _on: i32) -> R<i32> {
    Ok(1)
}

/// C: `src/klatt/klatt_run.c`, `stopSynthesizing`.
pub fn stopSynthesizing(m: &mut Machine, d: Ref) -> R<i32> {
    let dev = dt_device(m, d);

    if m.mem.i32(dev + synth_device::INTERRUPTED) != 0 {
        setInterrupt(m, d, 1)?;
        return Ok(1);
    }
    if m.mem.i32(dev + synth_device::PLAYING) != 0 {
        m.mem.set_i32(dev + synth_device::PENDING, 0);
        finishSynthesis(m, d)?;
        return Ok(1);
    }
    Ok(0)
}

/// C: `src/klatt/klatt_run.c`, `turnLazyWriteOn`.
pub fn turnLazyWriteOn(m: &mut Machine, d: Ref) -> R<i32> {
    let dev = dt_device(m, d);
    m.mem.set_i32(dev + synth_device::LAZY_WRITE, 1);
    Ok(0)
}

/// C: `src/klatt/klatt_run.c`, `turnLazyWriteOff`.
pub fn turnLazyWriteOff(m: &mut Machine, d: Ref) -> R<i32> {
    let dev = dt_device(m, d);
    m.mem.set_i32(dev + synth_device::LAZY_WRITE, 0);
    Ok(0)
}

/// C: `src/klatt/klatt_run.c`, `setSynthToNamedFile`.
pub fn setSynthToNamedFile(m: &mut Machine, d: Ref, name: Ref) -> R<i32> {
    if synthDevicePlaying(m, d)? != 0 {
        return Ok(0);
    }

    let dev = dt_device(m, d);
    if m.mem.i32(dev + synth_device::SAMPLE_CB) != 0 {
        m.mem.set_i32(dev + synth_device::SAMPLE_CB, 0);
    }

    if name != 0 && m.mem.i8(name) != 0 {
        let copy = dupstr(m, name)?;
        m.mem.set_i32(dev + synth_device::FILENAME, copy);
        if m.mem.i32(dev + synth_device::FILENAME) == 0 {
            return Ok(0);
        }
        return Ok(1);
    }

    if m.mem.i32(dev + synth_device::FILENAME) != 0 {
        let f = m.mem.i32(dev + synth_device::FILENAME);
        m.mem.free(f);
        m.mem.set_i32(dev + synth_device::FILENAME, 0);
    }
    Ok(1)
}

/// C: `src/klatt/klatt_run.c`, `setSynthToCallback`.
pub fn setSynthToCallback(m: &mut Machine, d: Ref, cb: Ref, data: Ref) -> R<i32> {
    if synthDevicePlaying(m, d)? != 0 {
        return Ok(0);
    }

    let dev = dt_device(m, d);
    if m.mem.i32(dev + synth_device::FILENAME) != 0 {
        setSynthToNamedFile(m, d, 0)?;
    }

    m.mem.set_i32(dev + synth_device::SAMPLE_CB, cb);
    m.mem.set_i32(dev + synth_device::SAMPLE_DATA, data);
    Ok(1)
}

/// C: `src/klatt/klatt_run.c`, `setSynthDurationCallback`.
pub fn setSynthDurationCallback(m: &mut Machine, d: Ref, cb: Ref, data: Ref) -> R<()> {
    let dev = dt_device(m, d);
    m.mem.set_i32(dev + synth_device::DUR_CB, cb);
    m.mem.set_i32(dev + synth_device::DUR_DATA, data);
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `registerSynthIndexCallback`.
pub fn registerSynthIndexCallback(m: &mut Machine, d: Ref, cb: Ref, data: Ref) -> R<()> {
    let dev = dt_device(m, d);
    m.mem.set_i32(dev + synth_device::INDEX_CB, cb);
    m.mem.set_i32(dev + synth_device::INDEX_DATA, data);
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `registerPhonemeCallback`.
pub fn registerPhonemeCallback(m: &mut Machine, d: Ref, cb: Ref, data: Ref) -> R<()> {
    let dev = dt_device(m, d);
    m.mem.set_i32(dev + synth_device::PHONEME_CB, cb);
    m.mem.set_i32(dev + synth_device::PHONEME_DATA, data);
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `insertSynthIndex`.
pub fn insertSynthIndex(m: &mut Machine, d: Ref, index: i32) -> R<i32> {
    let dev = dt_device(m, d);

    if m.mem.i32(dev + synth_device::SAMPLE_CB) == 0 {
        return Ok(0);
    }
    let cb = m.mem.i32(dev + synth_device::INDEX_CB);
    if cb != 0 {
        let data = m.mem.i32(dev + synth_device::INDEX_DATA);
        m.call_handle(cb, &[index, data])?;
    }
    Ok(1)
}

/// C: `src/klatt/klatt_run.c`, `insertDelayedSynthIndex`.
pub fn insertDelayedSynthIndex(m: &mut Machine, d: Ref, index: i32) -> R<i32> {
    use delta_lang::{MARKED, QUEUED, RATE, SPOKEN};
    let lang = dt_lang(m, d);

    if m.mem.i32(lang + MARKED) <= m.mem.i32(lang + SPOKEN) {
        m.mem.set_i32(lang + MARKED, m.mem.i32(lang + SPOKEN));
    }
    if m.mem.i32(lang + QUEUED) <= m.mem.i32(lang + MARKED) {
        m.mem.set_i32(lang + QUEUED, m.mem.i32(lang + MARKED));
    }

    if m.mem.i32(lang + MARKED) == m.mem.i32(lang + QUEUED) && m.mem.i32(lang + MARKED) == m.mem.i32(lang + SPOKEN) {
        return insertSynthIndex(m, d, index);
    }

    let q = m.mem.i32(lang + delta_lang::DEVICE) + synth_device::QUEUE;
    let offset = m.mem.i32(lang + QUEUED).wrapping_sub(m.mem.i32(lang + MARKED)).wrapping_mul(m.mem.i32(lang + RATE)) / MS_PER_SECOND;
    let rc = iq_addOffsetFromLast(m, q, index, offset as u32)?;
    m.mem.set_i32(lang + MARKED, m.mem.i32(lang + QUEUED));
    Ok(rc)
}

/// C: `src/klatt/klatt_run.c`, `insertPhoneme`.
pub fn insertPhoneme(m: &mut Machine, d: Ref, a: i32, b: i32) -> R<i32> {
    let dev = dt_device(m, d);

    let cb = m.mem.i32(dev + synth_device::PHONEME_CB);
    if cb != 0 {
        let data = m.mem.i32(dev + synth_device::PHONEME_DATA);
        m.call_handle(cb, &[a, b, data])?;
        return Ok(1);
    }
    insertDelayedSynthIndex(m, d, a)
}

/// C: `src/klatt/klatt_run.c`, `resetDelayedSynthQueue`.
pub fn resetDelayedSynthQueue(m: &mut Machine, d: Ref) -> R<()> {
    let q = dt_device(m, d) + synth_device::QUEUE;

    m.mem.set_u32(q + index_queue::TOTAL, 0);
    el_listReset(m, q)
}

/// C: `src/klatt/klatt_run.c`, `flushDelayedSynthQueue`.
pub fn flushDelayedSynthQueue(m: &mut Machine, d: Ref) -> R<i32> {
    loop {
        let q = dt_device(m, d) + synth_device::QUEUE;
        let is_empty = m.mem.i32(m.mem.i32(q + index_queue::VT));

        if m.call_handle(is_empty, &[q])? != 0 {
            return Ok(1);
        }
        let index = iq_remove(m, q)?;
        if insertSynthIndex(m, d, index)? == 0 {
            return Ok(0);
        }
    }
}

/// C: `src/klatt/klatt_run.c`, `dlang_delete`.
pub fn dlang_delete(m: &mut Machine, d: Ref) -> R<()> {
    use delta_lang as dl;

    if d == 0 || dt_lang(m, d) == 0 {
        return Ok(());
    }

    let lang = dt_lang(m, d);
    deleteOutputDevice(m, d)?;
    let k = m.mem.i32(lang + dl::KLATT);
    if k != 0 {
        let k: Box<KlattState> = m.obj_take(k)?;
        klatt_delete(k);
    }
    stmarray_delete(m, d)?;

    if m.mem.i32(lang + dl::DEVICE) != 0 {
        cpp_delete(m, m.mem.i32(lang + dl::DEVICE))?;
        m.mem.set_i32(lang + dl::DEVICE, 0);
    }
    if m.mem.i32(lang + dl::BUF_140) != 0 {
        let b = m.mem.i32(lang + dl::BUF_140);
        m.mem.fill(b, 0, BUF_140_BYTES as usize);
        m.mem.free(b);
        m.mem.set_i32(lang + dl::BUF_140, 0);
    }
    if m.mem.i32(lang + dl::BUF_100) != 0 {
        let b = m.mem.i32(lang + dl::BUF_100);
        m.mem.fill(b, 0, BUF_100_BYTES as usize);
        m.mem.free(b);
        m.mem.set_i32(lang + dl::BUF_100, 0);
    }
    if m.mem.i32(lang + dl::BUF_4) != 0 {
        let b = m.mem.i32(lang + dl::BUF_4);
        m.mem.fill(b, 0, BUF_4_BYTES as usize);
        m.mem.free(b);
        m.mem.set_i32(lang + dl::BUF_4, 0);
    }
    m.obj_free(m.mem.i32(lang + dl::BUILT_EX));
    m.obj_free(m.mem.i32(lang + dl::BUILT_CO));
    m.mem.set_i32(lang + dl::BUILT_EX, 0);
    m.mem.set_i32(lang + dl::BUILT_CO, 0);
    m.mem.set_i32(lang + dl::BUILT_RATE, 0);

    m.mem.fill(lang, 0, delta_lang::SIZE as usize);
    m.mem.free(lang);
    m.mem.set_i32(d + state::DLANG, 0);
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `deltaCleanup`.
pub fn deltaCleanup(m: &mut Machine, d: Ref) -> R<()> {
    deltaHeapCleanup(m, d)?;
    dlangCleanup(m, d)?;
    vnstackCleanup(m, d)?;
    vdelCleanup(m, d)?;
    logicalIOCleanup(m, d)?;
    Ok(())
}

/// C: `src/klatt/klatt_run.c`, `cell_long`.
fn cell_long(m: &Machine, c: Ref) -> i32 {
    if m.mem.i16(c + CELL_PAD) as i32 == DG_FIXED as i32 {
        delta_fixed_int(m.mem.i32(c + cell::L))
    } else {
        m.mem.i32(c + cell::L)
    }
}

/// C: `src/klatt/klatt_run.c`, `cell_word`.
fn cell_word(m: &Machine, c: Ref) -> i32 {
    if m.mem.i16(c + CELL_PAD) as i32 == DG_FIXED as i32 {
        delta_fixed_int(m.mem.i32(c + cell::L))
    } else {
        m.mem.i16(c + cell::W) as i32
    }
}

/// C: `src/klatt/klatt_run.c`, `cell_hundredths`.
fn cell_hundredths(m: &Machine, c: Ref) -> i32 {
    if m.mem.i16(c + CELL_PAD) as i32 != DG_FIXED as i32 {
        return m.mem.i16(c + cell::W) as i32;
    }
    ((m.mem.i32(c + cell::L) as i64 * 100 + (DELTA_FIXED_ONE / 2) as i64) / DELTA_FIXED_ONE as i64) as i32
}

/// `last_glob`
fn store_last_glob(m: &mut Machine, at: Ref) {
    use klatt_const_parms as k;
    m.mem.fill(at, 0, BUF_140_BYTES as usize);
    let cp = at + last_glob::CP;
    m.mem.set_i32(cp + k::UNKNOWN_00, 1);
    m.mem.set_i32(cp + k::N_FORMANTS, 5);
    m.mem.set_i16(cp + k::UNKNOWN_10, 8);
    m.mem.set_i32(cp + k::UNKNOWN_14, 1);
}

/// C: `src/klatt/klatt_run.c`, `dlang_new`.
pub fn dlang_new(m: &mut Machine, d: Ref) -> R<i32> {
    use delta_lang as dl;

    let at = m.mem.alloc(dl::SIZE as usize);
    m.mem.set_i32(d + state::DLANG, at);
    if dt_lang(m, d) == 0 {
        return Ok(DELTA_NO_ROOM);
    }
    let lang = dt_lang(m, d);
    m.mem.fill(lang, 0, dl::SIZE as usize);

    let b = m.mem.alloc(BUF_100_BYTES as usize);
    m.mem.set_i32(lang + dl::BUF_100, b);
    if m.mem.i32(lang + dl::BUF_100) == 0 {
        m.mem.free(lang);
        m.mem.set_i32(d + state::DLANG, 0);
        return Ok(DELTA_NO_ROOM);
    }
    m.mem.fill(b, 0, BUF_100_BYTES as usize);

    let dev = cpp_new(m, synth_device::SIZE as u32)?;
    let dev = if dev != 0 { soundDeviceInfoCtor(m, dev)? } else { 0 };
    m.mem.set_i32(lang + dl::DEVICE, dev);
    if m.mem.i32(lang + dl::DEVICE) == 0 {
        m.mem.free(m.mem.i32(lang + dl::BUF_100));
        m.mem.set_i32(lang + dl::BUF_100, 0);
        m.mem.free(lang);
        m.mem.set_i32(d + state::DLANG, 0);
        return Ok(DELTA_NO_ROOM);
    }

    let wav = m.lit(b"wav");
    m.mem.set_i32(lang + dl::EXTENSION, wav);
    let cdv = m.lit(b"audio.cdv");
    m.mem.set_i32(lang + dl::VOICE_FILE, cdv);
    m.mem.set_i32(lang + dl::FLAG_18, 1);

    let b = m.mem.alloc(BUF_140_BYTES as usize);
    m.mem.set_i32(lang + dl::BUF_140, b);
    if m.mem.i32(lang + dl::BUF_140) == 0 {
        m.mem.free(m.mem.i32(lang + dl::BUF_100));
        m.mem.set_i32(lang + dl::BUF_100, 0);
        cpp_delete(m, m.mem.i32(lang + dl::DEVICE))?;
        m.mem.set_i32(lang + dl::DEVICE, 0);
        m.mem.free(lang);
        m.mem.set_i32(d + state::DLANG, 0);
        return Ok(DELTA_NO_ROOM);
    }
    store_last_glob(m, b);

    let b = m.mem.alloc(BUF_4_BYTES as usize);
    m.mem.set_i32(lang + dl::BUF_4, b);
    if m.mem.i32(lang + dl::BUF_4) == 0 {
        m.mem.free(m.mem.i32(lang + dl::BUF_100));
        m.mem.set_i32(lang + dl::BUF_100, 0);
        cpp_delete(m, m.mem.i32(lang + dl::DEVICE))?;
        m.mem.set_i32(lang + dl::DEVICE, 0);
        m.mem.free(m.mem.i32(lang + dl::BUF_140));
        m.mem.set_i32(lang + dl::BUF_140, 0);
        m.mem.free(lang);
        m.mem.set_i32(d + state::DLANG, 0);
        return Ok(DELTA_NO_ROOM);
    }
    m.mem.fill(b, 0, BUF_4_BYTES as usize);
    m.mem.set_i8(lang + dl::STREAM, -1);

    if stmarray_new(m, d)? != 0 {
        m.mem.free(m.mem.i32(lang + dl::BUF_100));
        m.mem.set_i32(lang + dl::BUF_100, 0);
        cpp_delete(m, m.mem.i32(lang + dl::DEVICE))?;
        m.mem.set_i32(lang + dl::DEVICE, 0);
        m.mem.free(m.mem.i32(lang + dl::BUF_140));
        m.mem.set_i32(lang + dl::BUF_140, 0);
        m.mem.free(m.mem.i32(lang + dl::BUF_4));
        m.mem.set_i32(lang + dl::BUF_4, 0);
        m.mem.free(lang);
        m.mem.set_i32(d + state::DLANG, 0);
        return Ok(DELTA_NO_ROOM);
    }

    let k = m.obj_put(*klatt_new());
    m.mem.set_i32(lang + dl::KLATT, k);
    Ok(0)
}

/// C: `src/klatt/klatt_run.c`, `callSynthesizeArray`.
pub fn callSynthesizeArray(
    m: &mut Machine,
    d: Ref,
    rate: Ref,
    c2: Ref,
    c3: Ref,
    c4: Ref,
    c5: Ref,
    c6: Ref,
    c7: Ref,
    c8: Ref,
    c9: Ref,
    c10: Ref,
    c11: Ref,
    c12: Ref,
    c13: Ref,
    va: &[i32],
) -> R<i32> {
    let _ = rate;

    let buf = cpp_new(m, 0x0d)?;
    if buf == 0 {
        return Ok(1);
    }

    let v2 = cell_long(m, c2);
    let v3 = cell_long(m, c3);
    let v4 = cell_long(m, c4);
    let v5 = cell_long(m, c5);
    let v6 = cell_word(m, c6);
    let v7 = cell_word(m, c7);
    let v8 = cell_word(m, c8);
    let v9 = cell_word(m, c9);
    let v10 = cell_word(m, c10);
    let v11 = cell_word(m, c11);
    let v12 = cell_word(m, c12);
    let v13 = cell_hundredths(m, c13);

    let mark = m.mem.stack_mark();
    let frame = m.mem.stack_alloc((4 * FRAME_WORDS) as usize);
    for i in 0..FRAME_WORDS {
        m.mem.set_i32(frame + 4 * i, 0);
    }
    for i in 0..FRAME_WORDS {
        m.mem.set_i32(frame + 4 * i, DEFAULT_FRAME[i as usize]);
    }

    let mut ap = 0usize;
    let mut va_arg = |m: &mut Machine| -> R<i32> {
        match va.get(ap) {
            Some(&v) => {
                ap += 1;
                Ok(v)
            }
            None => Err(m.fault("callSynthesizeArray: too few arguments")),
        }
    };
    let c = va_arg(m)?;
    let mut n = cell_word(m, c);
    while n != 0 {
        n -= 1;
        if n < 0 {
            m.mem.stack_release(mark);
            cpp_delete(m, buf)?;
            return Ok(1);
        }
        let c = va_arg(m)?;
        let v = cell_word(m, c);
        m.mem.set_i32(frame + 4 * n, v);
        let c = va_arg(m)?;
        n = cell_word(m, c);
    }

    let ok = if synthesize(m, d, buf, 1, 0, 0, v2, v3, v4, v5, v6, v7, v8, v9, v10, v11, v12, v13, frame)? != 0 { 0 } else { 1 };
    m.mem.stack_release(mark);
    cpp_delete(m, buf)?;
    Ok(ok)
}

/// C: `src/klatt/klatt_run.c`, `assignParameters`.
pub fn assignParameters(m: &mut Machine, d: Ref, kind: i32, pa: Ref) -> R<i32> {
    use parm_assignments::{KIND, SLOT};

    m.mem.set_i32(pa + KIND, kind);

    if kind != 0 {
        let mut any = 0;

        for i in 0..FRAME_WORDS {
            let name = m.lit(PARM_NAMES[i as usize]);
            let s = arrayStreamFind(m, d, name)?;
            m.mem.set_i32(pa + SLOT + 4 * i, s);
            if m.mem.i32(pa + SLOT + 4 * i) != -1 {
                any = 1;
            }
        }
        return Ok(any);
    }

    for i in 0..FRAME_WORDS {
        m.mem.set_i8(pa + SLOT + 4 * i, SLOT_NONE);
        let mut n: i8 = 0;
        while (n as i32) < num_streams(m, d)? {
            let name = m.lit(PARM_NAMES[i as usize]);
            let sn = stream_name(m, n)?;
            if ralStrIcmp(m, 0, name, sn)? == 0 && enum_field(m, n, 0)? == 0 {
                m.mem.set_i8(pa + SLOT + 4 * i, n);
            }
            n = n.wrapping_add(1);
        }
    }

    let mut n: i8 = 0;
    while (n as i32) < num_streams(m, d)? {
        let name = m.lit(PARM_NAMES[PARM_MS as usize]);
        let sn = stream_name(m, n)?;
        if ralStrIcmp(m, 0, name, sn)? == 0 && time_stream(m, n)? != 0 {
            m.mem.set_i8(pa + SLOT + 4 * PARM_MS, n);
        }
        n = n.wrapping_add(1);
    }

    Ok((m.mem.i8(pa + SLOT + 4 * PARM_MS) != SLOT_NONE) as i32)
}

/// C: `src/klatt/klatt_run.c`, `ourKlattCallback`.
pub fn ourKlattCallback(m: &mut Machine, user: Ref, s: Ref) -> R<i32> {
    let d = user;
    let lang = dt_lang(m, d);
    let dev = m.mem.i32(lang + delta_lang::DEVICE);
    let q = dev + synth_device::QUEUE;
    let mut done: i32 = 0;
    let mark = m.mem.stack_mark();

    while m.mem.i32(dev + synth_device::HOLD) != 0 {
        if checkInterrupt(m, d)? != 0 {
            return Ok(0);
        }
    }

    while done < m.mem.i32(s + klatt_samples::COUNT) {
        let is_empty = m.mem.i32(m.mem.i32(q + index_queue::VT));
        let left = m.mem.i32(s + klatt_samples::COUNT).wrapping_sub(done) as u32;

        let piece: u32 = if m.call_handle(is_empty, &[q])? != 0 { left } else { iq_reduceLeadTime(m, q, left)? };

        let cb = m.mem.i32(dev + synth_device::SAMPLE_CB);
        if cb != 0 {
            let samples = m.mem.i32(s + klatt_samples::SAMPLES);
            let data = m.mem.i32(dev + synth_device::SAMPLE_DATA);
            m.call_handle(cb, &[piece as i32, samples.wrapping_add(4 * done), data])?;
        }

        while sti_indexDue(m, q)? != 0 {
            let index = iq_remove(m, q)?;
            if insertSynthIndex(m, d, index)? == 0 {
                m.mem.stack_release(mark);
                return Ok(0);
            }
        }
        done = (done as u32).wrapping_add(piece) as i32;
    }
    m.mem.stack_release(mark);
    Ok(1)
}

/// C: `src/klatt/klatt_run.c`, `setNativeSampleRate`.
pub fn setNativeSampleRate(m: &mut Machine, d: Ref, hz: i32) -> R<i32> {
    if d == 0 || dt_lang(m, d) == 0 {
        return Ok(0);
    }
    if hz != 0 && (hz < KLATT_RATE_MIN || hz > KLATT_RATE_MAX) {
        return Ok(0);
    }

    let lang = dt_lang(m, d);
    m.mem.set_i32(lang + delta_lang::NATIVE_RATE, hz);
    Ok(1)
}

/// `KlattSynth(DL_KLATT(DT_LANG(d)), frame)`
pub fn klattSynthFrame(m: &mut Machine, d: Ref, frame: Ref) -> R<i32> {
    let lang = dt_lang(m, d);
    let f = read_frame(m, frame);

    let kh = m.mem.i32(lang + delta_lang::KLATT);
    if kh == 0 {
        return Ok(0);
    }
    let mut k: Box<KlattState> = m.obj_take(kh)?;
    let mut jumped: Option<Jump> = None;
    let rc = KlattSynth(&mut k, &f, &mut |samples: &[i32]| {
        if jumped.is_some() {
            return 0;
        }
        match deliver_samples(m, d, samples) {
            Ok(v) => v,
            Err(j) => {
                jumped = Some(j);
                0
            }
        }
    });
    m.obj_restore(kh, k)?;
    if let Some(j) = jumped {
        return Err(j);
    }
    Ok(rc)
}

/// C: `src/klatt/klatt_run.c`, `ensureRateTables`.
fn ensureRateTables(m: &mut Machine, lang: Ref, rate: i32) -> R<i32> {
    use delta_lang::{BUILT_CO, BUILT_EX, BUILT_RATE, KLATT};

    if rate == 8000 || rate == 11025 {
        return Ok(1);
    }

    if m.mem.i32(lang + BUILT_RATE) != rate || m.mem.i32(lang + BUILT_EX) == 0 {
        if m.mem.i32(lang + BUILT_EX) == 0 || m.mem.i32(lang + BUILT_CO) == 0 {
            m.obj_free(m.mem.i32(lang + BUILT_EX));
            m.obj_free(m.mem.i32(lang + BUILT_CO));
            let ex: Arc<[i16]> = vec![0i16; KLATT_EX_COUNT].into();
            let ex = m.obj_put(ex);
            m.mem.set_i32(lang + BUILT_EX, ex);
            let co: Arc<[i16]> = vec![0i16; KLATT_CO_COUNT].into();
            let co = m.obj_put(co);
            m.mem.set_i32(lang + BUILT_CO, co);
        }
        let mut ex = vec![0i16; KLATT_EX_COUNT];
        let mut co = vec![0i16; KLATT_CO_COUNT];
        if klatt_buildRateTables(rate, &mut ex, &mut co) == 0 {
            m.mem.set_i32(lang + BUILT_RATE, 0);
            return Ok(0);
        }
        let eh = m.mem.i32(lang + BUILT_EX);
        let old: Box<Arc<[i16]>> = m.obj_take(eh)?;
        drop(old);
        m.obj_restore(eh, Box::new(Arc::<[i16]>::from(ex)))?;
        let ch = m.mem.i32(lang + BUILT_CO);
        let old: Box<Arc<[i16]>> = m.obj_take(ch)?;
        drop(old);
        m.obj_restore(ch, Box::new(Arc::<[i16]>::from(co)))?;
        m.mem.set_i32(lang + BUILT_RATE, rate);
    }

    let ex = built_table(m, m.mem.i32(lang + BUILT_EX))?;
    let co = built_table(m, m.mem.i32(lang + BUILT_CO))?;
    let k = m.mem.i32(lang + KLATT);
    with_klatt(m, k, (), |k| KlattSetRateTables(k, ex, co))?;
    Ok(1)
}

/// C: `src/klatt/klatt_run.c`, `synthesize`.
pub fn synthesize(
    m: &mut Machine,
    d: Ref,
    buf: Ref,
    isArray: i32,
    streamA: Ref,
    streamB: Ref,
    from: i32,
    to: i32,
    more: i32,
    a5: i32,
    rate: i32,
    a7: i32,
    nFormants: i32,
    addC: i32,
    addA: i32,
    addB: i32,
    addD: i32,
    volume: i32,
    frame: Ref,
) -> R<i32> {
    use delta_lang as dl;
    use synth_device as sd;

    let lang = dt_lang(m, d);
    let dev = m.mem.i32(lang + dl::DEVICE);
    let duration: i32;
    let mut changed = false;
    let mut finish = 0;
    let mut rate = rate;
    let mut a7 = a7;

    m.mem.set_i32(dev + sd::INTERRUPTED, 1);

    if m.mem.i32(lang + dl::FLAG_18) != 0 {
        let pa = m.mem.i32(lang + dl::BUF_100);
        if assignParameters(m, d, isArray, pa)? == 0 {
            m.mem.set_i32(dev + sd::INTERRUPTED, 0);
            return Ok(0);
        }
        m.mem.set_i32(lang + dl::FLAG_18, 0);
    }

    let wasIdle = (m.mem.i32(dev + sd::PLAYING) == 0) as i32;
    m.mem.set_i32(dev + sd::PLAYING, 1);

    let pa = m.mem.i32(lang + dl::BUF_100);
    if isArray != m.mem.i32(pa + parm_assignments::KIND) && assignParameters(m, d, isArray, pa)? == 0 {
        m.mem.set_i32(dev + sd::PLAYING, 0);
        m.mem.set_i32(dev + sd::INTERRUPTED, 0);
        return Ok(0);
    }

    if isArray != 0 {
        duration = to.wrapping_sub(from);
        if duration < 0 || (duration == 0 && more == 0) {
            m.mem.set_i32(dev + sd::PLAYING, 0);
            m.mem.set_i32(dev + sd::INTERRUPTED, 0);
            return Ok(0);
        }
    } else {
        let pa = m.mem.i32(lang + dl::BUF_100);
        let which = m.mem.i8(pa + parm_assignments::SLOT + 4 * PARM_MS);
        let vars_ = m.mem.i32(d + state::VARS);
        let at = m.mem.i32(vars_ + vars::FENCE_BASE).wrapping_add(which as i32);

        if m.mem.i32(streamA.wrapping_add(4 * at)) & 1 == 0 || m.mem.i32(streamB.wrapping_add(4 * at)) & 1 == 0 {
            m.mem.set_i32(dev + sd::INTERRUPTED, 0);
            return Ok(0);
        }
        duration = timeDuration(m, d, streamA, streamB, which)?;
        if duration == 0 && more == 0 {
            m.mem.set_i32(dev + sd::PLAYING, 0);
            m.mem.set_i32(dev + sd::INTERRUPTED, 0);
            return Ok(0);
        }
    }

    let _buf = if m.mem.i32(dev + sd::FILENAME) != 0 {
        m.mem.i32(dev + sd::FILENAME)
    } else if buf == 0 {
        m.lit(b"")
    } else {
        buf
    };

    let mut cp = KlattConstParms {
        unknown_00: 100,
        sample_rate: 0,
        unknown_08: 16,
        n_formants: 5,
        unknown_10: 8,
        unknown_14: 1,
        ..KlattConstParms::default()
    };

    if rate != 0 && m.mem.i32(lang + dl::NATIVE_RATE) != 0 {
        rate = m.mem.i32(lang + dl::NATIVE_RATE);
    }

    if rate != 0 {
        cp.sample_rate = rate;
        m.mem.set_i32(lang + dl::RATE, rate);
    }
    if nFormants != 0 {
        cp.n_formants = nFormants;
    }
    cp.unknown_2c = cp.unknown_2c.wrapping_add(addC);
    cp.unknown_24 = cp.unknown_24.wrapping_add(addA);
    cp.unknown_28 = cp.unknown_28.wrapping_add(addB);
    cp.unknown_20 = cp.unknown_20.wrapping_add(addD);
    cp.callback_mode = 2;

    if a7 == 0 {
        a7 = 5;
    }

    let last = m.mem.i32(lang + dl::BUF_140);
    let lcp = last + last_glob::CP;

    {
        use klatt_const_parms as k;
        if cp.sample_rate != m.mem.i32(lcp + k::SAMPLE_RATE)
            || cp.n_formants != m.mem.i32(lcp + k::N_FORMANTS)
            || cp.unknown_2c != m.mem.i32(lcp + k::UNKNOWN_2C)
            || cp.unknown_24 != m.mem.i32(lcp + k::UNKNOWN_24)
            || cp.unknown_28 != m.mem.i32(lcp + k::UNKNOWN_28)
            || cp.unknown_20 != m.mem.i32(lcp + k::UNKNOWN_20)
        {
            changed = true;
            store_cp(m, lcp, &cp);
        }
    }

    if m.mem.i32(dev + sd::LAZY_WRITE) != 0 {
        let mut again = 1;

        if wasIdle != 0
            || (!changed
                && m.mem.i32(last + last_glob::VOLUME) == volume
                && m.mem.compare(last + last_glob::FRAME, frame, (FRAME_WORDS * 4) as usize) == 0)
        {
            again = 0;
        }

        if again != 0 {
            let pa = m.mem.i32(lang + dl::BUF_100);
            let rc = if isArray != 0 {
                sendArrayParameters(m, d, from, from, 1, 0, 1, 0, a7, pa, frame)?
            } else {
                sendStreamParameters(m, d, streamA, streamA, 0, 1, 0, 1, 0, a7, pa, frame)?
            };
            if rc == 0 {
                m.mem.set_i32(dev + sd::PLAYING, 0);
                m.mem.set_i32(dev + sd::INTERRUPTED, 0);
                return Ok(0);
            }
        }

        m.mem.set_i32(last + last_glob::VOLUME, volume);
        m.mem.copy(last + last_glob::FRAME, frame, (FRAME_WORDS * 4) as usize);
    }

    if changed {
        if ensureRateTables(m, lang, cp.sample_rate)? == 0 {
            m.mem.set_i32(dev + sd::PLAYING, 0);
            m.mem.set_i32(dev + sd::INTERRUPTED, 0);
            return Ok(0);
        }
        let k = m.mem.i32(lang + dl::KLATT);
        with_klatt(m, k, (), |k| KlattSetConstParms(k, cp))?;
        m.mem.set_i32(dev + sd::OPEN, 0);
    }

    if m.mem.i32(dev + sd::OPEN) == 0 {
        let k = m.mem.i32(lang + dl::KLATT);
        if with_klatt(m, k, 0, KlattOpen)? == 0 {
            m.mem.set_i32(dev + sd::PLAYING, 0);
            m.mem.set_i32(dev + sd::INTERRUPTED, 0);
            return Ok(0);
        }
        m.mem.set_i32(dev + sd::OPEN, 1);
    }

    if more != 0 {
        m.mem.set_i32(dev + sd::PENDING, if more > duration { more } else { duration });
        let dur_cb = m.mem.i32(dev + sd::DUR_CB);
        if m.mem.i32(dev + sd::SAMPLE_CB) != 0 && dur_cb != 0 {
            let total = m.mem.i32(dev + sd::PENDING).wrapping_mul(rate) / MS_PER_SECOND;
            let lead = (a5.wrapping_mul(rate) as u32) / MS_PER_SECOND as u32;
            let data = m.mem.i32(dev + sd::DUR_DATA);
            m.call_handle(dur_cb, &[total, lead as i32, data])?;
        }
    } else {
        m.mem.set_i32(dev + sd::PENDING, 0);
        finish = 1;
    }

    let k = m.mem.i32(lang + dl::KLATT);
    with_klatt(m, k, (), |k| klattSetVolumeMultiplier(k, volume))?;

    let pa = m.mem.i32(lang + dl::BUF_100);
    let lazy = m.mem.i32(dev + sd::LAZY_WRITE);
    let rc = if isArray != 0 {
        sendArrayParameters(m, d, from, to, lazy, wasIdle, finish, 0, a7, pa, frame)?
    } else {
        sendStreamParameters(m, d, streamA, streamB, duration, lazy, wasIdle, finish, 0, a7, pa, frame)?
    };

    if checkInterrupt(m, d)? != 0 {
        m.mem.set_i32(dev + sd::PENDING, 0);
    }

    if m.mem.i32(dev + sd::PENDING) > duration {
        let p = m.mem.i32(dev + sd::PENDING).wrapping_sub(duration);
        m.mem.set_i32(dev + sd::PENDING, p);
    } else {
        m.mem.set_i32(dev + sd::PENDING, 0);
    }

    if finish != 0 {
        finishSynthesis(m, d)?;
    }

    m.mem.set_i32(dev + sd::INTERRUPTED, 0);
    Ok(rc)
}

/// C: `src/klatt/klatt_run.c`, `soundDeviceInfoCtor`.
pub fn soundDeviceInfoCtor(m: &mut Machine, self_: Ref) -> R<Ref> {
    use synth_device as sd;
    let v = self_;

    m.mem.set_i32(v + sd::SAMPLE_CB, 0);
    m.mem.set_i32(v + sd::SAMPLE_DATA, 0);
    m.mem.set_i32(v + sd::DUR_CB, 0);
    m.mem.set_i32(v + sd::DUR_DATA, 0);
    m.mem.set_i32(v + sd::FILENAME, 0);
    sti_indexQueueCtor(m, v + sd::QUEUE)?;
    m.mem.set_i32(v + sd::SLEEPCYCLE, -1);
    m.mem.set_i32(v + sd::PLAYING, 0);
    m.mem.set_i32(v + sd::OPEN, 0);
    m.mem.set_i32(v + sd::INTERRUPTED, 0);
    m.mem.set_i32(v + sd::LAZY_WRITE, 0);
    m.mem.set_i32(v + sd::PENDING, 0);
    m.mem.set_i32(v + sd::LAST_CLOCK, 0);
    m.mem.set_i32(v + sd::HOLD, 0);
    m.mem.set_i32(v + sd::INDEX_CB, 0);
    m.mem.set_i32(v + sd::INDEX_DATA, 0);
    m.mem.set_i32(v + sd::PHONEME_CB, 0);
    m.mem.set_i32(v + sd::PHONEME_DATA, 0);
    Ok(self_)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parm_names_follow_the_synthesiser_frame() {
        use crate::klatt::synth::{P_AB, P_B1F, P_F0, P_F8, P_FNP};
        assert_eq!(PARM_NAMES[P_F0], b"f0");
        assert_eq!(PARM_NAMES[P_F8], b"f8");
        assert_eq!(PARM_NAMES[P_FNP], b"fnp");
        assert_eq!(PARM_NAMES[P_AB], b"ab");
        assert_eq!(PARM_NAMES[P_B1F], b"b1f");
        assert_eq!(PARM_NAMES[PARM_MS as usize], b"ms");
    }

    #[test]
    fn cells_read_like_the_original() {
        let mut m = Machine::new();
        let c = m.mem.alloc(8);
        m.mem.set_i16(c, 0);
        m.mem.set_i16(c + cell::W, -7);
        m.mem.set_i32(c + cell::L, 123_456);
        assert_eq!(cell_long(&m, c), 123_456);
        assert_eq!(cell_word(&m, c), -7);
        assert_eq!(cell_hundredths(&m, c), -7);
        m.mem.set_i16(c, DG_FIXED as i16);
        m.mem.set_i32(c + cell::L, 20_200);
        assert_eq!(cell_long(&m, c), 2);
        assert_eq!(cell_word(&m, c), 2);
        assert_eq!(cell_hundredths(&m, c), 202);
        m.mem.set_i32(c + cell::L, -25_000);
        assert_eq!(cell_long(&m, c), -2);
        assert_eq!(cell_hundredths(&m, c), -249);
    }

    #[test]
    fn the_starting_last_glob() {
        let mut m = Machine::new();
        let b = m.mem.alloc(BUF_140_BYTES as usize);
        store_last_glob(&mut m, b);
        assert_eq!(m.mem.i32(b + klatt_const_parms::UNKNOWN_00), 1);
        assert_eq!(m.mem.i32(b + klatt_const_parms::N_FORMANTS), 5);
        assert_eq!(m.mem.i16(b + klatt_const_parms::UNKNOWN_10), 8);
        assert_eq!(m.mem.i32(b + klatt_const_parms::UNKNOWN_14), 1);
        assert_eq!(m.mem.i32(b + klatt_const_parms::SAMPLE_RATE), 0);
    }
}
