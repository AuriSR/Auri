//! Translated from `src/eci/api/eci_engsyn.c`, `src/eci/api/eci_engerr.c`, `src/eci/api/eci_enginewrap.c`.

use crate::bridge::layout::eloqc;
use crate::bridge::*;
use crate::delta::langref::{lang_handle, lang_proc};
use crate::delta::layout::state;
use crate::delta::{deltaErrorThrown, resetDeltaStack, throwDeltaErrorNow};
use crate::engine::{hex, record};
use crate::lang;
use crate::machine::{Machine, R};
use crate::mem::Ref;

/// `ERR_LINK`.
const ERR_LINK: i32 = -2;
/// `ERR_ENGINE`.
const ERR_ENGINE: i32 = -3;
/// `ERR_START`.
const ERR_START: i32 = -4;
/// `ERR_ALREADY`.
const ERR_ALREADY: i32 = -5;
/// `ERR_BUSY`.
const ERR_BUSY: i32 = -8;
/// `ENGINE_STOPPED` (`eci_enginewrap.c`)
const ENGINE_STOPPED: i32 = 1;

/// `ELOQC(d)`.
fn eloqc_of(m: &Machine, d: Ref) -> Ref {
    m.mem.i32(d + state::ELOQC)
}

fn eloq_get(m: &Machine, d: Ref, field: i32) -> i32 {
    let e = eloqc_of(m, d);
    m.mem.i32(e + field)
}

fn eloq_set(m: &mut Machine, d: Ref, field: i32, v: i32) {
    let e = eloqc_of(m, d);
    m.mem.set_i32(e + field, v);
}

/// `ELOQ_CB(d, off) = v`.
fn eloq_set_cb(m: &mut Machine, d: Ref, off: i32, v: i32) {
    let e = eloqc_of(m, d);
    m.mem.set_i32(e + eloqc::CB + (off - 0x14) / 4 * 4, v);
}

fn deltaProc(m: &mut Machine, d: Ref, name: &str) -> R<i32> {
    let Some(li) = lang::delta_lang_of(m, d) else {
        return Err(m.fault("the machine has no language"));
    };
    lang_proc(m, lang_handle(li), name, d)
}

// ---- eci_engerr.c ------------------------------------------------------------------------

/// C: `src/eci/api/eci_engerr.c`, `getEngsynError`.
pub fn getEngsynError(m: &mut Machine, d: Ref) -> R<i32> {
    Ok(eloq_get(m, d, eloqc::ERROR_CODE))
}

/// C: `src/eci/api/eci_engerr.c`, `checkEngsynError`.
pub fn checkEngsynError(m: &mut Machine, d: Ref) -> R<i32> {
    Ok((eloq_get(m, d, eloqc::ERROR_CODE) != 0) as i32)
}

/// C: `src/eci/api/eci_engerr.c`, `catchEngsynError`.
pub fn catchEngsynError(m: &mut Machine, d: Ref) -> R<()> {
    eloq_set(m, d, eloqc::ERROR_CODE, 0);
    Ok(())
}

/// C: `src/eci/api/eci_engerr.c`, `resetEngsynError`.
pub fn resetEngsynError(m: &mut Machine, d: Ref) -> R<()> {
    catchEngsynError(m, d)?;
    catchDeltaError(m, d)
}

/// C: `src/eci/api/eci_engerr.c`, `setEngsynErrorRange`.
pub fn setEngsynErrorRange(m: &mut Machine, d: Ref, from: i32, to: i32) -> R<()> {
    eloq_set(m, d, eloqc::ERROR_FROM, from);
    eloq_set(m, d, eloqc::ERROR_TO, to);
    Ok(())
}

/// C: `src/eci/api/eci_engerr.c`, `getEngsynErrorRange`.
pub fn getEngsynErrorRange(m: &mut Machine, d: Ref) -> R<(i32, i32)> {
    Ok((eloq_get(m, d, eloqc::ERROR_FROM), eloq_get(m, d, eloqc::ERROR_TO)))
}

// ---- eci_engsyn.c ------------------------------------------------------------------------

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynStart`.
#[allow(clippy::if_same_then_else)]
pub fn es_engsynStart(m: &mut Machine, d: Ref) -> R<i32> {
    resetEngsynError(m, d)?;

    if eloq_get(m, d, eloqc::STARTED) != 0 {
        setEngsynError(m, d, ERR_START)?;
    } else {
        eloq_set(m, d, eloqc::STARTED, 1);
        if etiwinMainDLL(m, d, 0, 0)? <= 0 {
            setEngsynError(m, d, ERR_START)?;
        } else if initializeIO(m, d)? != 0 {
            setEngsynError(m, d, ERR_START)?;
        } else if deltaProc(m, d, "DeltaProc_start")? != 0 {
            setEngsynError(m, d, ERR_ENGINE)?;
        }
    }
    checkEngsynError(m, d)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynEnd`.
pub fn es_engsynEnd(m: &mut Machine, d: Ref) -> R<i32> {
    resetEngsynError(m, d)?;

    if eloq_get(m, d, eloqc::ENDED) != 0 {
        setEngsynError(m, d, ERR_ALREADY)?;
    } else {
        eloq_set(m, d, eloqc::ENDED, 1);
        let rc = deltaProc(m, d, "DeltaProc_end")?;
        vcmdend(m, d, 0)?;
        if rc != 0 {
            setEngsynError(m, d, ERR_ENGINE)?;
        }
    }
    checkEngsynError(m, d)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynClose`.
pub fn es_engsynClose(m: &mut Machine, d: Ref) -> R<i32> {
    if d != 0 {
        stopSynthesizing(m, d)?;
        eciLinkCleanup(m, d)?;
        deltaCleanup(m, d)?;
    }
    Ok(0)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynGetLastError`.
pub fn es_engsynGetLastError(m: &mut Machine, d: Ref) -> R<(i32, i32, i32)> {
    let (from, to) = getEngsynErrorRange(m, d)?;
    Ok((getEngsynError(m, d)?, from, to))
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynFlush`.
pub fn es_engsynFlush(m: &mut Machine, d: Ref, stop: i32) -> R<i32> {
    eloq_set(m, d, eloqc::FLUSHING, stop);
    setInterrupt(m, d, stop)?;

    if stop != 0 {
        if eloq_get(m, d, eloqc::BUSY) == 0 {
            throwDeltaErrorNow(m, d)?;
        }
        stopSynthesizing(m, d)?;
    } else {
        es_engsynRestart(m, d)?;
    }
    checkEngsynError(m, d)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynClearInput`.
pub fn es_engsynClearInput(m: &mut Machine, d: Ref) -> R<i32> {
    if eloq_get(m, d, eloqc::BUSY) != 0 {
        setEngsynError(m, d, ERR_BUSY)?;
    } else {
        let link = eloq_get(m, d, eloqc::MAIN_LINK);
        let empty = m.lit(b"");
        if eciLinkDataFromECI(m, link, empty)? == 0 {
            setEngsynError(m, d, ERR_LINK)?;
        } else if deltaProc(m, d, "DeltaProc_flush")? != 0 {
            setEngsynError(m, d, ERR_ENGINE)?;
        }
    }
    checkEngsynError(m, d)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynInsertSynthesisIndex`.
pub fn es_engsynInsertSynthesisIndex(m: &mut Machine, d: Ref, index: i32) -> R<i32> {
    Ok((insertDelayedSynthIndex(m, d, index)? == 0) as i32)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynInsertDelayedSynthesisIndex`.
pub fn es_engsynInsertDelayedSynthesisIndex(m: &mut Machine, d: Ref, index: i32, _delay: i32) -> R<i32> {
    Ok((insertDelayedSynthIndex(m, d, index)? == 0) as i32)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynWantPhonemeIndices`.
pub fn es_engsynWantPhonemeIndices(m: &mut Machine, d: Ref, on: i32) -> R<()> {
    eloq_set(m, d, eloqc::WANT_PHONEMES, on);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterWordCallback`.
pub fn es_engsynRegisterWordCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    eloq_set_cb(m, d, 0x14, f);
    eloq_set_cb(m, d, 0x18, param);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterWordIndexCallback`.
pub fn es_engsynRegisterWordIndexCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    eloq_set_cb(m, d, 0x1c, f);
    eloq_set_cb(m, d, 0x20, param);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterUserIndexCallback`.
pub fn es_engsynRegisterUserIndexCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    eloq_set_cb(m, d, 0x24, f);
    eloq_set_cb(m, d, 0x28, param);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterAnnoCallback`.
pub fn es_engsynRegisterAnnoCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    eloq_set_cb(m, d, 0x2c, f);
    eloq_set_cb(m, d, 0x30, param);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterEnhancedSPRCallback`.
pub fn es_engsynRegisterEnhancedSPRCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    eloq_set_cb(m, d, 0x34, f);
    eloq_set_cb(m, d, 0x38, param);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterVoiceCallback`.
pub fn es_engsynRegisterVoiceCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    eloq_set_cb(m, d, 0x3c, f);
    eloq_set_cb(m, d, 0x40, param);
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterIndexCallback`.
pub fn es_engsynRegisterIndexCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    registerSynthIndexCallback(m, d, f, param)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRegisterPhonemeCallback`.
pub fn es_engsynRegisterPhonemeCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    registerPhonemeCallback(m, d, f, param)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynSetDurationCallback`.
pub fn es_engsynSetDurationCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<()> {
    setSynthDurationCallback(m, d, f, param)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynSetSynthToNamedFile`.
pub fn es_engsynSetSynthToNamedFile(m: &mut Machine, d: Ref, name: Ref) -> R<i32> {
    Ok((setSynthToNamedFile(m, d, name)? == 0) as i32)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynSetSynthToCallback`.
pub fn es_engsynSetSynthToCallback(m: &mut Machine, d: Ref, f: Ref, param: Ref) -> R<i32> {
    Ok((setSynthToCallback(m, d, f, param)? == 0) as i32)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynPause`.
pub fn es_engsynPause(m: &mut Machine, d: Ref, on: i32) -> R<i32> {
    Ok((holdSynthDevice(m, d, on)? == 0) as i32)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynOutputPlaying`.
pub fn es_engsynOutputPlaying(m: &mut Machine, d: Ref) -> R<i32> {
    if eloq_get(m, d, eloqc::BUSY) != 0 || synthDevicePlaying(m, d)? != 0 {
        return Ok(1);
    }
    Ok(0)
}

/// C: `src/eci/api/eci_engsyn.c`, `restartIfAbandoned`.
fn restartIfAbandoned(m: &mut Machine, d: Ref) -> R<()> {
    if m.delta_run_abandoned() {
        resetDeltaStack(m, d)?;
        es_engsynRestart(m, d)?;
    }
    Ok(())
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynProcessSentences`.
pub fn es_engsynProcessSentences(m: &mut Machine, d: Ref, text: Ref) -> R<i32> {
    if eloq_get(m, d, eloqc::BUSY) != 0 {
        setEngsynError(m, d, ERR_BUSY)?;
    } else {
        eloq_set(m, d, eloqc::BUSY, 1);
        let link = eloq_get(m, d, eloqc::MAIN_LINK);
        if link == 0 {
            setEngsynError(m, d, -1)?;
        } else {
            if eciLinkDataFromECI(m, link, text)? == 0 {
                setEngsynError(m, d, ERR_LINK)?;
            }
            if deltaProc(m, d, "DeltaProc_process_sentences")? != 0 || deltaErrorThrown(m, d)? != 0 {
                setEngsynError(m, d, ERR_ENGINE)?;
            }
        }
        eloq_set(m, d, eloqc::BUSY, 0);
        restartIfAbandoned(m, d)?;
    }
    checkEngsynError(m, d)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynProcessRemaining`.
pub fn es_engsynProcessRemaining(m: &mut Machine, d: Ref, text: Ref) -> R<i32> {
    if eloq_get(m, d, eloqc::BUSY) != 0 {
        setEngsynError(m, d, ERR_BUSY)?;
    } else {
        eloq_set(m, d, eloqc::BUSY, 1);
        let link = eloq_get(m, d, eloqc::MAIN_LINK);
        if link == 0 {
            setEngsynError(m, d, -1)?;
        } else if eciLinkDataFromECI(m, link, text)? == 0 {
            setEngsynError(m, d, ERR_LINK)?;
        } else if deltaProc(m, d, "DeltaProc_process_remaining")? != 0 || deltaErrorThrown(m, d)? != 0 {
            setEngsynError(m, d, ERR_ENGINE)?;
        }
        eloq_set(m, d, eloqc::BUSY, 0);
        restartIfAbandoned(m, d)?;
    }
    flushDelayedSynthQueue(m, d)?;
    checkEngsynError(m, d)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynSetAbort`.
pub fn es_engsynSetAbort(m: &mut Machine, d: Ref) -> R<i32> {
    setEngsynError(m, d, -7)?;
    throwDeltaErrorNow(m, d)?;
    Ok(0)
}

/// C: `src/eci/api/eci_engsyn.c`, `es_engsynRestart`.
pub fn es_engsynRestart(m: &mut Machine, d: Ref) -> R<i32> {
    resetEngsynError(m, d)?;
    initGlobalVars(m, d)?;
    resetDelayedSynthQueue(m, d)?;
    flushDelayedSynthQueue(m, d)?;

    if vdltinit(m, d, 1)? == 0 || vinitrun(m, d)? == 0 {
        return Ok(1);
    }

    let name = m.lit(b"wordsin");
    let lf = vffind_lf(m, d, name)?;
    if lf != -1 {
        vf_clrbuf(m, d, lf as i32)?;
    }

    stopSynthesizing(m, d)?;
    if deltaProc(m, d, "DeltaProc_start")? != 0 {
        setEngsynError(m, d, ERR_ENGINE)?;
    }

    eloq_set(m, d, eloqc::BUSY, 0);
    eloq_set(m, d, eloqc::FLUSHING, 0);
    checkEngsynError(m, d)
}

// ---- eci_enginewrap.c ----------------------------------------------------------------------

/// `EngineWrapper` (`eci_enginewrap.c`)
#[derive(Debug, Default, Clone, Copy)]
pub struct EngineWrapper {
    pub machine: Ref,
    /// `stopped`.
    pub stopped: i32,
    /// `aborting`.
    pub aborting: i32,
    /// `refs`.
    pub refs: i32,
}

/// `SPEAKING(e)`
fn speaking<T>(m: &mut Machine, f: impl FnOnce(&mut Machine, Ref) -> R<T>) -> R<T> {
    let d = m.host.ew.machine;
    let li = lang::delta_lang_of(m, d);
    let was = lang::delta_lang_set(m, li);
    let r = f(m, d);
    lang::delta_lang_set(m, was);
    r
}

/// `ANSWER(e, rc)`.
fn answer(m: &Machine, rc: i32) -> i32 {
    if m.host.ew.aborting != 0 {
        0
    } else {
        rc
    }
}

fn guarded(m: &mut Machine, name: &str, call: impl FnOnce(&mut Machine, Ref) -> R<i32>) -> R<i32> {
    speaking(m, |m, d| {
        let mut rc = ENGINE_STOPPED;
        if m.host.ew.stopped == 0 {
            rc = call(m, d)?;
            if rc == ENGINE_STOPPED {
                m.host.ew.stopped = 1;
            }
        }
        let rc = answer(m, rc);
        record(m, format_args!("= {name} {rc}"));
        Ok(rc)
    })
}

fn flag(p: Ref) -> i32 {
    (p != 0) as i32
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_ctor`.
pub fn ew_ctor(m: &mut Machine) -> R<()> {
    m.host.ew = EngineWrapper::default();
    let d = delta_new(m)?;
    m.host.ew.machine = d;
    if d == 0 {
        m.host.ew.stopped = 1;
    }
    Ok(())
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_addRef`.
pub fn ew_addRef(m: &mut Machine) -> R<u32> {
    record(m, format_args!("ew ew_addRef"));
    m.host.ew.refs += 1;
    let rc = m.host.ew.refs;
    record(m, format_args!("= ew_addRef {rc}"));
    Ok(rc as u32)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_release`.
pub fn ew_release(m: &mut Machine) -> R<u32> {
    record(m, format_args!("ew ew_release"));
    m.host.ew.refs -= 1;
    let rc = m.host.ew.refs;
    if rc == 0 {
        m.host.ew.machine = 0;
    }
    record(m, format_args!("= ew_release {rc}"));
    Ok(rc as u32)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_queryInterface`.
pub fn ew_queryInterface(m: &mut Machine, iid: u32) -> R<i32> {
    record(m, format_args!("ew ew_queryInterface {} 1", iid as i32));
    let rc = if iid == 1 || iid == 2 {
        ew_addRef(m)?;
        1
    } else {
        0
    };
    record(m, format_args!("= ew_queryInterface {rc}"));
    Ok(rc)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_start`.
pub fn ew_start(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_start"));
    guarded(m, "ew_start", es_engsynStart)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_end`.
pub fn ew_end(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_end"));
    guarded(m, "ew_end", es_engsynEnd)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_restart`.
pub fn ew_restart(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_restart"));
    guarded(m, "ew_restart", es_engsynRestart)
}

fn put_text(m: &mut Machine, text: Option<&[u8]>) -> Ref {
    match text {
        Some(t) => m.mem.strdup(t),
        None => 0,
    }
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_processSentences`.
pub fn ew_processSentences(m: &mut Machine, text: Option<&[u8]>) -> R<i32> {
    record(m, format_args!("ew ew_processSentences {}", hex(text)));
    let at = put_text(m, text);
    let rc = guarded(m, "ew_processSentences", |m, d| es_engsynProcessSentences(m, d, at))?;
    if at != 0 {
        m.mem.free(at);
    }
    Ok(rc)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_processRemaining`.
pub fn ew_processRemaining(m: &mut Machine, text: Option<&[u8]>) -> R<i32> {
    record(m, format_args!("ew ew_processRemaining {}", hex(text)));
    let at = put_text(m, text);
    let rc = guarded(m, "ew_processRemaining", |m, d| es_engsynProcessRemaining(m, d, at))?;
    if at != 0 {
        m.mem.free(at);
    }
    Ok(rc)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_getLastError`.
pub fn ew_getLastError(m: &mut Machine) -> R<(i32, i32, i32)> {
    record(m, format_args!("ew ew_getLastError"));
    let mut out = (0, 0);
    let rc = guarded(m, "ew_getLastError", |m, d| {
        let (e, from, to) = es_engsynGetLastError(m, d)?;
        out = (from, to);
        Ok(e)
    })?;
    Ok((rc, out.0, out.1))
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_clearInput`.
pub fn ew_clearInput(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_clearInput"));
    guarded(m, "ew_clearInput", es_engsynClearInput)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_setAbort`.
pub fn ew_setAbort(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_setAbort"));
    guarded(m, "ew_setAbort", es_engsynSetAbort)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_outputPlaying`.
pub fn ew_outputPlaying(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_outputPlaying"));
    guarded(m, "ew_outputPlaying", es_engsynOutputPlaying)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_pause`.
pub fn ew_pause(m: &mut Machine, on: i32) -> R<i32> {
    record(m, format_args!("ew ew_pause {on}"));
    guarded(m, "ew_pause", |m, d| es_engsynPause(m, d, on))
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_flush`.
pub fn ew_flush(m: &mut Machine, stop: i32) -> R<i32> {
    record(m, format_args!("ew ew_flush {stop}"));
    speaking(m, |m, d| {
        m.host.ew.stopped = 0;
        m.host.ew.aborting = (stop != 0) as i32;
        let rc = es_engsynFlush(m, d, stop)?;
        record(m, format_args!("= ew_flush {rc}"));
        Ok(rc)
    })
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_close`.
pub fn ew_close(m: &mut Machine) -> R<i32> {
    record(m, format_args!("ew ew_close"));
    speaking(m, |m, d| {
        let mut rc = es_engsynClose(m, d)?;
        if rc != 0 {
            m.host.ew.stopped = 1;
            rc = ENGINE_STOPPED;
        }
        let rc = answer(m, rc);
        record(m, format_args!("= ew_close {rc}"));
        Ok(rc)
    })
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_setSynthToNamedFile`.
pub fn ew_setSynthToNamedFile(m: &mut Machine, name: Option<&[u8]>) -> R<i32> {
    record(m, format_args!("ew ew_setSynthToNamedFile {}", hex(name)));
    let at = put_text(m, name);
    guarded(m, "ew_setSynthToNamedFile", |m, d| es_engsynSetSynthToNamedFile(m, d, at))
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_setSynthToCallback`.
pub fn ew_setSynthToCallback(m: &mut Machine, f: Ref, param: Ref) -> R<i32> {
    record(m, format_args!("ew ew_setSynthToCallback {} {}", flag(f), flag(param)));
    guarded(m, "ew_setSynthToCallback", |m, d| es_engsynSetSynthToCallback(m, d, f, param))
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_insertSynthesisIndex`.
pub fn ew_insertSynthesisIndex(m: &mut Machine, index: i32) -> R<i32> {
    record(m, format_args!("ew ew_insertSynthesisIndex {index}"));
    guarded(m, "ew_insertSynthesisIndex", |m, d| es_engsynInsertSynthesisIndex(m, d, index))
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_insertDelayedSynthesisIndex`.
pub fn ew_insertDelayedSynthesisIndex(m: &mut Machine, index: i32, after: u32) -> R<i32> {
    record(m, format_args!("ew ew_insertDelayedSynthesisIndex {index} {}", after as i32));
    guarded(m, "ew_insertDelayedSynthesisIndex", |m, d| es_engsynInsertDelayedSynthesisIndex(m, d, index, after as i32))
}

fn registering(m: &mut Machine, name: &str, f: Ref, param: Ref, call: fn(&mut Machine, Ref, Ref, Ref) -> R<()>) -> R<()> {
    record(m, format_args!("ew {name} {} {}", flag(f), flag(param)));
    speaking(m, |m, d| {
        if m.host.ew.stopped == 0 {
            call(m, d, f, param)?;
        }
        Ok(())
    })
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_wantPhonemeIndices`.
pub fn ew_wantPhonemeIndices(m: &mut Machine, on: i32) -> R<()> {
    record(m, format_args!("ew ew_wantPhonemeIndices {on}"));
    speaking(m, |m, d| {
        if m.host.ew.stopped == 0 {
            es_engsynWantPhonemeIndices(m, d, on)?;
        }
        Ok(())
    })
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_setDurationCallback`.
pub fn ew_setDurationCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_setDurationCallback", f, param, es_engsynSetDurationCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerWordCallback`.
pub fn ew_registerWordCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerWordCallback", f, param, es_engsynRegisterWordCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerWordIndexCallback`.
pub fn ew_registerWordIndexCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerWordIndexCallback", f, param, es_engsynRegisterWordIndexCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerUserIndexCallback`.
pub fn ew_registerUserIndexCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerUserIndexCallback", f, param, es_engsynRegisterUserIndexCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerIndexCallback`.
pub fn ew_registerIndexCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerIndexCallback", f, param, es_engsynRegisterIndexCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerPhonemeCallback`.
pub fn ew_registerPhonemeCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerPhonemeCallback", f, param, es_engsynRegisterPhonemeCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerAnnoCallback`.
pub fn ew_registerAnnoCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerAnnoCallback", f, param, es_engsynRegisterAnnoCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerVoiceCallback`.
pub fn ew_registerVoiceCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerVoiceCallback", f, param, es_engsynRegisterVoiceCallback)
}

/// C: `src/eci/api/eci_enginewrap.c`, `ew_registerEnhancedSPRCallback`.
pub fn ew_registerEnhancedSPRCallback(m: &mut Machine, f: Ref, param: Ref) -> R<()> {
    registering(m, "ew_registerEnhancedSPRCallback", f, param, es_engsynRegisterEnhancedSPRCallback)
}
