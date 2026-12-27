//! Translated from `eci_synthmsg.c`.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use crate::bridge::layout::index_queue;
use crate::eci::state::EngineCall;
use crate::engine::engsyn;
use crate::engine::synth::{self, SampleFormat, STF_WORD_STARTS};
use crate::engine::{Message, Receiver, DATA_ABORT};
use crate::lang::{self, Language};
use crate::machine::{Machine, R};

#[derive(Debug)]
pub struct Core {
    pub m: Machine,
    pub lang: usize,
}

impl Core {
    pub fn new(language: Arc<Language>, recording: bool) -> R<Self> {
        Self::with_flags(language, STF_WORD_STARTS, 0, recording)
    }

    pub fn with_flags(language: Arc<Language>, flags: u32, corpora: u32, recording: bool) -> R<Self> {
        let mut m = Machine::new();
        m.host.recording = recording;
        Self::build(m, language, flags, corpora)
    }

    pub fn build(m: Machine, language: Arc<Language>, flags: u32, corpora: u32) -> R<Self> {
        let mut m = m;
        let id = language.id as u32;
        let li = lang::add_language(&mut m, language);
        lang::delta_lang_set(&mut m, Some(li));
        let mut core = Self { m, lang: li };
        let rc = synth::stl_initialize(&mut core.m, id, flags, corpora)?;
        if rc != synth::OK {
            return Err(core.m.fault(format!("stl_initialize: {rc}")));
        }
        Ok(core)
    }

    pub fn bare(m: Machine, language: Arc<Language>) -> R<Self> {
        let mut m = m;
        let li = lang::add_language(&mut m, language);
        lang::delta_lang_set(&mut m, Some(li));
        engsyn::ew_ctor(&mut m)?;
        engsyn::ew_addRef(&mut m)?;
        if engsyn::ew_start(&mut m)? != 0 {
            return Err(m.fault("ew_start: the engine of the language did not start"));
        }
        Ok(Self { m, lang: li })
    }

    /// `switchEngine` (`eci_synthlang.c`)
    pub fn take_over(&mut self, from: &mut Core, id: u32, flags: u32, corpora: u32, state: &[EngineCall]) -> R<()> {
        let m = &mut self.m;
        let old = std::mem::take(&mut from.m.host.st);
        let own_q = m.host.st.indexq;
        m.host.st = old;
        m.host.st.indexq = own_q;
        if m.host.st.indexq == 0 {
            let q = m.mem.calloc(index_queue::SIZE as usize, 1);
            crate::bridge::sti_indexQueueCtor(m, q)?;
            m.host.st.indexq = q;
        }
        m.host.receiver = from.m.host.receiver.take();
        m.host.cancel = Arc::clone(&from.m.host.cancel);
        m.host.recording = from.m.host.recording;
        m.host.abort_requested = std::mem::take(&mut from.m.host.abort_requested);

        m.host.st.engine = true;
        m.host.st.flags = flags;
        m.host.st.corpora = corpora;
        synth::stw_isOldEngine(m)?;
        m.host.st.engine_id = id;
        if !synth::stw_engineInitialize(m)? {
            synth::stb_postEngineError(m);
        }
        synth::es_paramFromEngine(m, 2, id as i32);

        if flags & synth::STF_ROMANIZING == 0 && flags & STF_WORD_STARTS != 0 {
            engsyn::ew_registerWordCallback(m, 0, 1)?;
        }
        let fmt = if m.host.st.sampbuf.is_some() { Some(m.host.st.format) } else { m.host.st.outfmt };
        if let Some(fmt) = fmt {
            if synth::stw_createAudioConverter(m, fmt)? != 0 {
                synth::stb_postEngineError(m);
            }
        }
        if flags & synth::STF_ROMANIZING == 0 && flags & STF_WORD_STARTS != 0 {
            let f = m.handle_of(synth::h_stb_staticWordCallback);
            engsyn::ew_registerWordCallback(m, f, 1)?;
        }
        if synth::rz_setParam(m, 2, id as i32)? == -1 {
            synth::stb_postRomanizerError(m, 0);
        }
        for call in state {
            let rc = match call {
                EngineCall::ProcessRemaining(t) => engsyn::ew_processRemaining(m, Some(t))?,
                EngineCall::WantPhonemeIndices(on) => {
                    engsyn::ew_wantPhonemeIndices(m, *on)?;
                    0
                }
            };
            if rc != 0 {
                synth::stb_postEngineError(m);
                break;
            }
        }
        m.host.st.pending -= 1;
        self.after()
    }

    pub fn set_receiver(&mut self, receiver: impl for<'a> FnMut(Message<'a>) -> i32 + Send + 'static) {
        let r: Receiver = Box::new(receiver);
        self.m.host.receiver = Some(r);
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.m.host.cancel)
    }

    pub fn register_sample_buffer(&mut self, samples: Option<usize>, rate: i32) -> R<i32> {
        let mut fmt = SampleFormat { layout: 0, rate, width: 0 };
        synth::stf_registerSampleBuffer(&mut self.m, samples, &mut fmt)
    }

    fn post(&mut self, pending: i32) -> i32 {
        self.m.host.st.pending += pending;
        self.m.host.st.seq += 1;
        self.m.host.st.seq
    }

    fn after(&mut self) -> R<()> {
        if self.m.host.abort_requested {
            synth::stl_stop(&mut self.m)?;
        }
        Ok(())
    }

    pub fn add_text(&mut self, text: &[u8], last: i32) -> R<()> {
        self.post(text.len() as i32);
        synth::addTextRun(&mut self.m, text, last)?;
        self.after()
    }

    pub fn add_param(&mut self, text: &[u8]) -> R<()> {
        self.post(text.len() as i32);
        synth::addParamRun(&mut self.m, text)?;
        self.after()
    }

    pub fn insert_index(&mut self, index: i32) -> R<()> {
        self.post(1);
        synth::insertIndexRun(&mut self.m, index)?;
        self.after()
    }

    pub fn synthesize(&mut self) -> R<()> {
        let seq = self.post(1);
        synth::synthesizeRun(&mut self.m, seq)?;
        self.after()
    }

    pub fn change_voice_param(&mut self, which: i32, value: i32) -> R<()> {
        self.post(1);
        match which {
            11 => synth::changeSpeedRun(&mut self.m, value)?,
            7 => synth::changePitchRun(&mut self.m, value)?,
            8 => synth::changeFluctuationRun(&mut self.m, value)?,
            12 => synth::changeVolumeRun(&mut self.m, value)?,
            _ => synth::changeEmphasisRun(&mut self.m)?,
        }
        self.after()
    }

    /// `changeVoiceRun`.
    pub fn change_voice(&mut self, voice: i32) -> R<()> {
        self.post(1);
        synth::changeVoiceRun(&mut self.m, voice)?;
        self.after()
    }

    /// `changeRomParamRun`
    pub fn change_rom_param(&mut self, param: i32, value: i32) -> R<()> {
        self.post(1);
        synth::changeRomParamRun(&mut self.m, param, value)?;
        self.after()
    }

    /// `setPhonemeIndiciesRun`.
    pub fn set_phoneme_indices(&mut self, on: i32) -> R<()> {
        self.post(1);
        synth::setPhonemeIndiciesRun(&mut self.m, on)?;
        self.after()
    }

    pub fn change_language_same(&mut self) -> R<()> {
        self.post(1);
        crate::engine::record(&mut self.m, format_args!("run changeLanguageRun 1"));
        synth::stw_processRemaining(&mut self.m)?;
        self.m.host.st.pending -= 1;
        self.after()
    }

    pub fn insert_named_index(&mut self, name: &[u8], audio: bool) -> R<()> {
        self.post(1);
        synth::insertNamedIndexRun(&mut self.m, name, audio)?;
        self.after()
    }

    pub fn change_named(&mut self) -> R<()> {
        self.post(1);
        synth::changeNamedRun(&mut self.m)?;
        self.after()
    }

    pub fn new_audio_format(&mut self, rate: i32) -> R<i32> {
        synth::stf_newAudioFormat(&mut self.m, SampleFormat { layout: 0, rate, width: 0 })
    }

    /// `stf_deleteAudioFormat`.
    pub fn delete_audio_format(&mut self) -> i32 {
        synth::stf_deleteAudioFormat(&mut self.m)
    }

    pub fn begin_language_change(&mut self) -> R<()> {
        self.post(1);
        crate::engine::record(&mut self.m, format_args!("run changeLanguageRun 1"));
        synth::stw_processRemaining(&mut self.m)
    }

    pub fn change_language_dialect(&mut self, id: u32) -> R<()> {
        self.post(1);
        crate::engine::record(&mut self.m, format_args!("run changeLanguageRun 1"));
        synth::stw_processRemaining(&mut self.m)?;
        if id != self.m.host.st.engine_id {
            self.m.host.st.engine_id = id;
            if synth::rz_setParam(&mut self.m, 2, id as i32)? == -1 {
                synth::stb_postRomanizerError(&mut self.m, 0);
            }
        }
        self.m.host.st.pending -= 1;
        self.after()
    }

    pub fn stop(&mut self) -> R<i32> {
        self.m.host.cancel.store(false, std::sync::atomic::Ordering::SeqCst);
        synth::stl_stop(&mut self.m)
    }

    pub fn close(&mut self) -> R<()> {
        synth::stl_stop(&mut self.m)?;
        crate::engine::engsyn::ew_close(&mut self.m)?;
        crate::engine::engsyn::ew_release(&mut self.m)?;
        Ok(())
    }
}

pub const ABORT: i32 = DATA_ABORT;
