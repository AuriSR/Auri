//! Translated from `lib/eci_api.c`, `src/eci/api/eci_old.c`, `src/eci/dict/eci_dict.c`,
//! `src/eci/synth/eci_synthdict.c`.

#![allow(non_upper_case_globals)]

use std::path::{Path, PathBuf};
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};

use crate::eci::env::{self, ApiCall, OldInst, ENV_LANGUAGE};
use crate::eci::env_defaults::Defaults;
use crate::eci::langidnt::LangIdentifier;
use crate::eci::state::{self as es, ECIstate, EngineCall, SynthThread as Thread, ThreadCall};
use crate::eci::textfilter::{tf_addText, tf_ctor, TextFilter};
use crate::eci::voicetable::{concat_entry, isv_ctor, scv_ctor, SV_FIRST, VOICE_BYTES};
use crate::eci::{getlangs, misc, text, voice};
use crate::engine::{self, Core};
use crate::lang::{self, Language, LanguageInfo};
use crate::machine::{Machine, R};
use crate::mem::Ref;

// ---- eci.h ------------------------------------------------------------------------------------

/// `ECIParam`
pub const eciSynthMode: i32 = 0;
pub const eciInputType: i32 = 1;
pub const eciTextMode: i32 = 2;
pub const eciDictionary: i32 = 3;
pub const eciSampleRate: i32 = 5;
pub const eciWantPhonemeIndices: i32 = 7;
pub const eciRealWorldUnits: i32 = 8;
pub const eciLanguageDialect: i32 = 9;
pub const eciNumberMode: i32 = 10;
pub const eciRomanizer: i32 = 12;
pub const eciAudioFormatA: i32 = 13;
pub const eciAudioFormatB: i32 = 14;
pub const eciAudioFormatC: i32 = 15;
pub const eciAudioFormatD: i32 = 16;
pub const eciNumParams: i32 = 18;

/// `ECIVoiceParam`.
pub const eciGender: i32 = 0;
pub const eciHeadSize: i32 = 1;
pub const eciPitchBaseline: i32 = 2;
pub const eciPitchFluctuation: i32 = 3;
pub const eciRoughness: i32 = 4;
pub const eciBreathiness: i32 = 5;
pub const eciSpeed: i32 = 6;
pub const eciVolume: i32 = 7;
pub const eciNumVoiceParams: i32 = 8;

/// `ECIDictVolume`.
pub const eciMainDict: i32 = 0;
pub const eciRootDict: i32 = 1;
pub const eciAbbvDict: i32 = 2;
pub const eciMainDictExt: i32 = 3;

/// `ECIDictError`.
pub const eciDictNoError: i32 = 0;
pub const eciDictFileNotFound: i32 = 1;
pub const eciDictOutOfMemory: i32 = 2;
pub const eciDictInternalError: i32 = 3;
pub const eciDictNoEntry: i32 = 4;
pub const eciDictErrLookUpKey: i32 = 5;
pub const eciDictAccessError: i32 = 6;
pub const eciDictInvalidVolume: i32 = 7;

/// `DICT_NOT_SUPPORTED` (`eci_dict.c`)
const DICT_NOT_SUPPORTED: i32 = 6;

/// `ECILanguageDialect`
pub const eciGeneralAmericanEnglish: i32 = 0x0001_0000;
pub const eciBritishEnglish: i32 = 0x0001_0001;
pub const eciCastilianSpanish: i32 = 0x0002_0000;
pub const eciMexicanSpanish: i32 = 0x0002_0001;
pub const eciStandardFrench: i32 = 0x0003_0000;
pub const eciCanadianFrench: i32 = 0x0003_0001;
pub const eciStandardGerman: i32 = 0x0004_0000;
pub const eciStandardItalian: i32 = 0x0005_0000;
pub const eciBrazilianPortuguese: i32 = 0x0007_0000;
pub const eciStandardJapanese: i32 = 0x0008_0000;
pub const eciStandardFinnish: i32 = 0x0009_0000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Message<'a> {
    /// `eciWaveformBuffer`
    Waveform(&'a [i16]),
    /// `eciIndexReply`
    Index(i32),
    /// `eciWordIndexReply`.
    WordIndex(i32),
    /// `eciStringIndexReply` (`` `ui"ad" ``).
    StringIndex(&'a [u8]),
    /// `eciAudioIndexReply` (`` `aud"ad" ``).
    AudioIndex(&'a [u8]),
    /// `eciSynthesisBreak` (0x32).
    SynthesisBreak(i32),
}

/// `ECICallbackReturn`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CallbackReturn {
    /// `eciDataNotProcessed`
    DataNotProcessed,
    /// `eciDataProcessed`.
    DataProcessed,
    /// `eciDataAbort`
    DataAbort,
}

pub type Callback = Box<dyn FnMut(Message<'_>) -> CallbackReturn + Send>;

#[derive(Debug)]
pub enum EngineError {
    NoLanguage(i32),
    Pack(String),
    Engine(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NoLanguage(l) => write!(f, "there is no pack for the language {l:#x}"),
            Self::Pack(e) => write!(f, "the language pack could not be read: {e}"),
            Self::Engine(e) => write!(f, "the engine did not start: {e}"),
        }
    }
}

impl std::error::Error for EngineError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Dict(u32);

#[derive(Debug)]
struct DictRec {
    language: i32,
    eng_dict: Ref,
}

/// `EngineData` (`eci_engarray.c`)
#[derive(Debug)]
struct Slot {
    id: i32,
    core: Box<Core>,
    /// `ED_ACTIVE(d)`.
    active: Option<Dict>,
    dicts: i32,
}

struct Shared {
    callback: Option<Callback>,
    lastindex: i32,
    refused: u32,
    refused_all: u32,
}

/// C: `src/eci/api/eci_old.c`, `eo_callbackFn`.
fn eo_callbackFn(shared: &Mutex<Shared>, msg: engine::Message<'_>) -> i32 {
    let Ok(mut s) = shared.lock() else {
        return 1;
    };
    let s = &mut *s;
    let tell = |s: &mut Shared, m: Message<'_>| -> i32 {
        match s.callback.as_mut().map(|cb| cb(m)) {
            Some(CallbackReturn::DataAbort) => engine::DATA_ABORT,
            _ => 1,
        }
    };
    let refuse = |s: &mut Shared, bit: u32| {
        s.refused = bit;
        s.refused_all |= bit;
    };
    match msg {
        engine::Message::Index(n) => {
            let r = tell(s, Message::Index(n));
            s.lastindex = n;
            r
        }
        engine::Message::Waveform(w) => tell(s, Message::Waveform(w)),
        engine::Message::WordIndex(n) => {
            let r = tell(s, Message::WordIndex(n));
            s.lastindex = n;
            r
        }
        engine::Message::StringIndex(name) => tell(s, Message::StringIndex(name)),
        engine::Message::AudioIndex(name) => tell(s, Message::AudioIndex(name)),
        engine::Message::PhonemeIndex(_) | engine::Message::Done => 1,
        engine::Message::Other(what, value) => {
            match what {
                4 => refuse(s, 0x10),
                5 => refuse(s, 0x20),
                6 => refuse(s, 0x02),
                9 => refuse(s, 0x1000),
                10 => refuse(s, 0x4000),
                12 => return tell(s, Message::SynthesisBreak(value)),
                _ => {}
            }
            1
        }
    }
}

const LINK_ORDER: [&str; 10] = ["enus", "engb", "dede", "eses", "esus", "frfr", "frca", "itit", "fifi", "ptbr"];

const LANG_ENGINE_MASK: u32 = 0xffff_00ff;

fn scan_packs(packs: &Path) -> Vec<(PathBuf, LanguageInfo)> {
    let mut found: Vec<(PathBuf, LanguageInfo)> = Vec::new();
    let Ok(dir) = std::fs::read_dir(packs) else {
        return found;
    };
    for e in dir.flatten() {
        let p = e.path();
        if p.extension().and_then(|x| x.to_str()) != Some("evl") {
            continue;
        }
        if let Ok(info) = LanguageInfo::load(&p) {
            found.push((p, info));
        }
    }
    let rank = |info: &LanguageInfo| LINK_ORDER.iter().position(|t| *t == info.tag).unwrap_or(LINK_ORDER.len());
    found.sort_by(|a, b| rank(&a.1).cmp(&rank(&b.1)).then_with(|| a.1.tag.cmp(&b.1.tag)));
    found
}

pub struct Engine {
    packs: Vec<PathBuf>,
    infos: Arc<[LanguageInfo]>,
    ini: Vec<u8>,
    loaded: Vec<Arc<Language>>,
    /// `g_DefaultEnvironment`.
    defaults: Defaults,
    h: OldInst,
    state: ECIstate,
    filter: TextFilter,
    thread: Thread,
    slots: Vec<Slot>,
    active: usize,
    dicts: Vec<Option<DictRec>>,
    /// `ACTIVE_DICT(h, family, dialect)`
    active_dicts: Vec<(i32, Dict)>,
    shared: Arc<Mutex<Shared>>,
    cancel: Arc<AtomicBool>,
    trace: u8,
    record: bool,
    trace_out: String,
    fault: Option<String>,
}

impl std::fmt::Debug for Engine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Engine")
            .field("language", &self.h.lang())
            .field("slots", &self.slots.len())
            .field("fault", &self.fault)
            .finish_non_exhaustive()
    }
}

impl Engine {
    /// `eciVersion`
    pub fn version() -> &'static str {
        "7.0.0.0"
    }

    /// `eciGetAvailableLanguages`
    pub fn available_languages(packs: &Path) -> Vec<i32> {
        let infos: Vec<LanguageInfo> = scan_packs(packs).into_iter().map(|(_, i)| i).collect();
        let ini = lang::merged_ini(&infos);
        let mut count = 0;
        getlangs::lg_eciGetAvailableLanguages2(&ini, None, &mut count);
        let mut out = vec![0u32; count.max(0) as usize];
        let mut n = count;
        getlangs::lg_eciGetAvailableLanguages2(&ini, Some(&mut out), &mut n);
        out.truncate(n.max(0) as usize);
        out.into_iter().map(|v| v as i32).collect()
    }

    /// `eciNewEx(language)`
    pub fn new(packs: &Path, language: i32) -> Result<Engine, EngineError> {
        Self::with_defaults(packs, language, Defaults::default(), 0, false)
    }

    pub fn with_defaults(packs: &Path, language: i32, defaults: Defaults, trace: u8, record: bool) -> Result<Engine, EngineError> {
        crate::klatt::tables::load(packs).map_err(|e| EngineError::Pack(e.to_string()))?;
        let (packs, infos): (Vec<PathBuf>, Vec<LanguageInfo>) = scan_packs(packs).into_iter().unzip();
        let ini = lang::merged_ini(&infos);
        let mut e = Engine {
            packs,
            infos: infos.into(),
            ini,
            loaded: Vec::new(),
            defaults,
            h: OldInst::default(),
            state: ECIstate::default(),
            filter: tf_ctor(),
            thread: Thread::default(),
            slots: Vec::new(),
            active: 0,
            dicts: Vec::new(),
            active_dicts: Vec::new(),
            shared: Arc::new(Mutex::new(Shared { callback: None, lastindex: 0, refused: 0, refused_all: 0 })),
            cancel: Arc::new(AtomicBool::new(false)),
            trace,
            record,
            trace_out: String::new(),
            fault: None,
        };
        e.eo_newInstance(language, language != 0)?;
        Ok(e)
    }

    /// C: `src/eci/api/eci_old.c`, `eo_newInstance`.
    fn eo_newInstance(&mut self, language: i32, told: bool) -> Result<(), EngineError> {
        let d = self.defaults;
        let h = &mut self.h;
        h.concat = scv_ctor(&self.ini);
        h.standard = isv_ctor(&self.ini);
        h.languages = self.infos.iter().map(|i| (i.id, i.settings_on_change)).collect();
        h.env[env::ENV_RATE] = d.env[env::ENV_RATE];
        let language = if told { language } else { d.env[ENV_LANGUAGE] };
        if told {
            h.env[ENV_LANGUAGE] = language;
        }
        h.env[env::ENV_VOICENO] = d.env[env::ENV_VOICENO];

        let tries = es::es_setInitialState(&mut self.state, &self.ini, language);
        let mut last = EngineError::NoLanguage(language);
        let mut made = false;
        for l in tries {
            match self.make_core(l.packed, true) {
                Ok(slot) => {
                    self.state.lang = Some(l);
                    self.slots.push(slot);
                    self.active = self.slots.len() - 1;
                    made = true;
                    break;
                }
                Err(err) => {
                    self.state.lang = Some(l);
                    last = err;
                }
            }
        }
        if !made {
            return Err(last);
        }
        self.sync_state();

        if !self.eo_getDefaultEnvironment() {
            return Err(EngineError::Engine("getDefaultEnvironment".into()));
        }
        self.eo_getDefaultActiveVoice();
        let h = &mut self.h;
        h.ready = 1;
        h.ready2 = 1;
        let family = ((h.lang() & 0xff0000) >> 16) as i8 as i32;
        let dialect = (h.lang() & 0xff) as i8 as i32;
        let base = crate::eci::voicetable::voice_block(family, dialect);
        for i in 0..env::OLD_VOICES {
            let mut v = h.standard.voice(base + SV_FIRST + (i * VOICE_BYTES) as i32);
            v.set_name(b"User-Defined");
            h.voices[i] = v;
        }
        if env::ev_setOutputDevice(&mut self.h, 0) == 0 {
            return Err(EngineError::Engine("setOutputDevice".into()));
        }
        if !self.flush() {
            return Err(EngineError::Engine(self.fault.clone().unwrap_or_else(|| "setOutputDevice".into())));
        }
        Ok(())
    }

    /// C: `src/eci/api/eci_old.c`, `eo_getDefaultEnvironment`.
    fn eo_getDefaultEnvironment(&mut self) -> bool {
        const ENV_COPIED: [usize; 15] = [0, 1, 2, 3, 5, 7, 8, 10, 11, 12, 13, 14, 15, 16, 17];
        for i in ENV_COPIED {
            self.h.env[i] = self.defaults.env[i];
        }
        let mut lang = 0;
        if es::es_getParam(&self.state, 0, 2, &mut lang) != 0 {
            self.h.refused = 0x80;
            self.h.refused_all |= 0x80;
            return false;
        }
        self.h.env[ENV_LANGUAGE] = lang;
        self.h.env_saved = self.h.env;
        true
    }

    /// C: `src/eci/api/eci_old.c`, `eo_getDefaultActiveVoice`.
    fn eo_getDefaultActiveVoice(&mut self) {
        let h = &mut self.h;
        let family = ((h.lang() & 0xff0000) >> 16) as u8 as i8 as i32;
        let dialect = (h.lang() & 0xff) as u8 as i8 as i32;
        let entry = concat_entry(family, dialect, h.rate(), h.voiceno());
        h.voice = if h.concat.word(entry + 0x44) != 0 {
            h.concat.voice(entry + SV_FIRST)
        } else {
            let s = crate::eci::voicetable::standard_entry(family, dialect, h.voiceno());
            h.standard.voice(s + SV_FIRST)
        };
        voice::setRealWorldParamsFromECIParams(&mut h.voice, -1);
        h.voice_saved = h.voice;
    }

    fn language(&mut self, id: i32) -> Result<Arc<Language>, EngineError> {
        if let Some(l) = self.loaded.iter().find(|l| l.id == id) {
            return Ok(Arc::clone(l));
        }
        let mut named = self.packs.iter().zip(self.infos.iter());
        let Some((path, _)) = named.find(|(_, i)| i.id == id) else {
            return Err(EngineError::NoLanguage(id));
        };
        let l = Language::load(path).map(Arc::new).map_err(|e| EngineError::Pack(format!("{e:?}")))?;
        self.loaded.push(Arc::clone(&l));
        Ok(l)
    }

    fn machine(&self) -> Machine {
        let mut m = Machine::new();
        m.vm.trace = self.trace;
        m.host.recording = self.record;
        m.host.cancel = Arc::clone(&self.cancel);
        lang::set_available(&mut m, Arc::clone(&self.infos));
        m
    }

    fn make_core(&mut self, id: i32, init: bool) -> Result<Slot, EngineError> {
        let language = self.language(id)?;
        let m = self.machine();
        let core = if init {
            let mut m = m;
            let shared = Arc::clone(&self.shared);
            m.host.receiver = Some(Box::new(move |msg| eo_callbackFn(&shared, msg)));
            Core::build(m, language, engine::synth::STF_WORD_STARTS, 0)
        } else {
            Core::bare(m, language)
        };
        match core {
            Ok(mut c) => {
                self.collect_trace(&mut c.m);
                Ok(Slot { id, core: Box::new(c), active: None, dicts: 0 })
            }
            Err(j) => Err(EngineError::Engine(format!("{j:?}"))),
        }
    }

    fn collect_trace(&mut self, m: &mut Machine) {
        if !m.vm.trace_out.is_empty() {
            self.trace_out.push_str(&std::mem::take(&mut m.vm.trace_out));
        }
    }

    pub fn take_trace(&mut self) -> String {
        let i = self.active;
        if let Some(s) = self.slots.get_mut(i) {
            let t = std::mem::take(&mut s.core.m.vm.trace_out);
            self.trace_out.push_str(&t);
        }
        std::mem::take(&mut self.trace_out)
    }

    pub fn fault(&self) -> Option<&str> {
        self.fault.as_deref()
    }

    pub fn errors(&self) -> (u32, u32) {
        let (a, b) = self.shared.lock().map(|s| (s.refused, s.refused_all)).unwrap_or((0, 0));
        if self.h.refused != 0 {
            (self.h.refused, self.h.refused_all | b)
        } else {
            (a, self.h.refused_all | b)
        }
    }

    /// `eciGetIndex`
    pub fn last_index(&self) -> i32 {
        self.shared.lock().map(|s| s.lastindex).unwrap_or(0)
    }

    fn core(&mut self) -> &mut Core {
        &mut self.slots[self.active].core
    }

    fn sync_state(&mut self) {
        let log = std::mem::take(&mut self.core().m.host.st.from_engine_log);
        for (p, v) in log {
            if let Some(slot) = usize::try_from(p).ok().and_then(|p| self.state.param.get_mut(p)) {
                *slot = v;
            }
        }
    }

    fn check<T>(&mut self, r: R<T>) -> Option<T> {
        let i = self.active;
        let fault = self.slots[i].core.m.last_fault.clone();
        let mut m = std::mem::take(&mut self.slots[i].core.m.vm.trace_out);
        self.trace_out.push_str(&m);
        m.clear();
        self.sync_state();
        match r {
            Ok(v) => Some(v),
            Err(j) => {
                self.fault = Some(fault.unwrap_or_else(|| format!("{j:?}")));
                None
            }
        }
    }

    fn flush(&mut self) -> bool {
        let calls = std::mem::take(&mut self.h.calls);
        for c in calls {
            if self.fault.is_some() || !self.api(c) {
                return false;
            }
        }
        true
    }

    fn api(&mut self, c: ApiCall) -> bool {
        match c {
            ApiCall::SetParam { kind, p, v } => {
                // `ei_set_param` → `es_setParam(state, k, p, v, thread, 0)`.
                es::es_setParam(&mut self.state, kind, p, v, &[], &mut self.thread, 0);
                self.run_thread()
            }
            ApiCall::AddText { text, annotate } => {
                let mut t = text;
                let len = t.len() as i32;
                tf_addText(&mut self.filter, &mut t, len, annotate, 0, &mut self.state, &mut self.thread);
                self.run_thread()
            }
            ApiCall::RegisterSamples { buf, bytes, hz } => {
                let n = (buf != 0).then_some((bytes / 2).max(0) as usize);
                let r = self.core().register_sample_buffer(n, hz.unwrap_or(0));
                self.check(r).is_some()
            }
            ApiCall::RegisterPhonemes { .. } => true,
            ApiCall::NewAudioFormat { hz, .. } => {
                let r = self.core().new_audio_format(hz);
                self.check(r).is_some()
            }
            ApiCall::DeleteAudioFormat => {
                self.core().delete_audio_format();
                true
            }
            ApiCall::InsertIndex(n) => {
                let r = self.core().insert_index(n);
                self.check(r).is_some()
            }
            ApiCall::Synthesize => {
                let r = self.core().synthesize();
                self.check(r).is_some()
            }
            ApiCall::Block | ApiCall::Unblock | ApiCall::Synchronize => true,
        }
    }

    fn run_thread(&mut self) -> bool {
        let calls = std::mem::take(&mut self.thread.calls);
        for c in calls {
            if self.fault.is_some() {
                return false;
            }
            let r = match c {
                ThreadCall::AddText { text, flag } => self.core().add_text(&text, flag),
                ThreadCall::AddParam(text) => self.core().add_param(&text),
                ThreadCall::ChangeRomParam { p, v } => self.core().change_rom_param(p, v),
                ThreadCall::ChangeLanguage(l) => self.changeLanguageRun(l),
                ThreadCall::ChangeVoice(v) => self.core().change_voice(v),
                ThreadCall::SetPhonemeIndicies(v) => self.core().set_phoneme_indices(v),
                ThreadCall::ChangeFilter { .. }
                | ThreadCall::NewFilter { .. }
                | ThreadCall::ActivateFilter { .. }
                | ThreadCall::DeactivateFilter { .. }
                | ThreadCall::DeleteFilter { .. } => Ok(()),
                ThreadCall::ChangePitch { v, .. } => self.core().change_voice_param(7, v),
                ThreadCall::ChangeFluctuation { v, .. } => self.core().change_voice_param(8, v),
                ThreadCall::ChangeSpeed { v, .. } => self.core().change_voice_param(11, v),
                ThreadCall::ChangeVolume { v, .. } => self.core().change_voice_param(12, v),
                ThreadCall::ChangeETIEmphasis => self.core().change_voice_param(13, 0),
                ThreadCall::ChangePitchString { .. } | ThreadCall::ChangeFluctuationString { .. } | ThreadCall::ChangeSpeedString { .. } => {
                    self.core().change_named()
                }
                ThreadCall::InsertStringIndex(name) => self.core().insert_named_index(&name, false),
                ThreadCall::InsertAudioIndex(name) => self.core().insert_named_index(&name, true),
            };
            if self.check(r).is_none() {
                return false;
            }
        }
        true
    }

    /// C: `src/eci/synth/eci_synthlang.c`, `changeLanguageRun`.
    fn changeLanguageRun(&mut self, l: LangIdentifier) -> R<()> {
        let want = l.packed as u32;
        let now = self.core().m.host.st.engine_id;
        if (want & LANG_ENGINE_MASK) == (now & LANG_ENGINE_MASK) {
            return self.core().change_language_dialect(want);
        }
        self.core().begin_language_change()?;
        self.sync_state();

        let target = match self.slots.iter().position(|s| s.id == want as i32) {
            Some(i) => Some(i),
            None => match self.make_core(want as i32, false) {
                Ok(slot) => {
                    self.slots.push(slot);
                    Some(self.slots.len() - 1)
                }
                Err(_) => None,
            },
        };
        let Some(target) = target else {
            self.core().m.host.st.pending -= 1;
            return Ok(());
        };

        let mut state_calls: Vec<EngineCall> = Vec::new();
        let mut st = self.state.clone();
        st.param[2] = want as i32;
        es::es_setCurrentState(&st, &mut state_calls, 0);

        let old = self.active;
        let (a, b) = if old < target {
            let (x, y) = self.slots.split_at_mut(target);
            (&mut x[old], &mut y[0])
        } else {
            let (x, y) = self.slots.split_at_mut(old);
            (&mut y[0], &mut x[target])
        };
        let mut t = std::mem::take(&mut a.core.m.vm.trace_out);
        b.core.take_over(&mut a.core, want, engine::synth::STF_WORD_STARTS, 0, &state_calls)?;
        t.push_str(&std::mem::take(&mut b.core.m.vm.trace_out));
        self.trace_out.push_str(&t);
        self.active = target;
        if self.slots[old].dicts <= 0 {
            self.slots.remove(old);
            if self.active > old {
                self.active -= 1;
            }
        }
        Ok(())
    }

    /// `eciRegisterCallback`.
    pub fn register_callback(&mut self, callback: Option<Callback>) {
        self.h.callback = callback.is_some();
        if let Ok(mut s) = self.shared.lock() {
            s.callback = callback;
        }
    }

    /// `eciSetOutputBuffer`
    pub fn set_output_buffer(&mut self, samples: usize) -> bool {
        let n = samples.min(i32::MAX as usize) as i32;
        let defaults = self.defaults;
        let ok = env::ev_setOutputBuffer(&mut self.h, n, (n != 0) as i32, &defaults);
        self.flush() && ok != 0
    }

    /// `eciSetOutputDevice`
    pub fn set_output_device(&mut self, device: i32) -> bool {
        let ok = env::ev_setOutputDevice(&mut self.h, device);
        self.flush() && ok != 0
    }

    /// `eciSetOutputFilename`
    pub fn set_output_filename(&mut self, name: &[u8]) -> bool {
        misc::es_setOutputFilename(&mut self.h, name) != 0
    }

    /// `eciAddText`
    pub fn add_text(&mut self, text: &[u8]) -> bool {
        if self.fault.is_some() {
            return false;
        }
        let ok = text::et_addText(&mut self.h, text);
        self.flush() && ok != 0
    }

    /// `eciInsertIndex`.
    pub fn insert_index(&mut self, index: i32) -> bool {
        if self.fault.is_some() {
            return false;
        }
        let ok = text::et_insertIndex(&mut self.h, index);
        self.flush() && ok != 0
    }

    /// `eciSynthesize`
    pub fn synthesize(&mut self) -> bool {
        if self.fault.is_some() {
            return false;
        }
        let ok = text::et_synthesize(&mut self.h);
        self.flush() && ok != 0
    }

    /// `eciSynchronize`
    pub fn synchronize(&mut self) -> bool {
        self.fault.is_none()
    }

    /// `eciSynchronizeSynth`
    pub fn synchronize_synth(&mut self) {}

    /// `eciSpeaking`
    pub fn speaking(&mut self) -> bool {
        false
    }

    /// `eciStop`
    pub fn stop(&mut self) -> bool {
        self.h.queue.clear();
        let r = self.core().stop();
        let ok = matches!(self.check(r), Some(0));
        if ok {
            self.h.ready = 1;
        }
        ok
    }

    pub fn resend_voice(&mut self) {
        for word in 8..=15 {
            self.h.voice_saved.set_word(word, i32::MIN);
        }
    }

    /// `eciClearInput`
    pub fn clear_input(&mut self) -> bool {
        self.h.queue.clear();
        true
    }

    pub fn cancel_flag(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.cancel)
    }

    /// `eciSetParam`
    pub fn set_param(&mut self, param: i32, value: i32) -> i32 {
        let old = env::ev_setParam(&mut self.h, param, value);
        if !self.flush() {
            return -1;
        }
        old
    }

    /// `eciGetParam`.
    pub fn get_param(&self, param: i32) -> i32 {
        misc::eo_getParam(&self.h, param)
    }

    /// `eciSetDefaultParam`
    pub fn set_default_param(&mut self, param: i32, value: i32) -> i32 {
        misc::es_setDefaultParam(&mut self.defaults, param, value, &self.h.languages)
    }

    /// `eciGetDefaultParam`.
    pub fn get_default_param(&self, param: i32) -> i32 {
        let first = self.infos.first().map_or(0, |i| i.id);
        misc::es_getDefaultParam(&self.defaults, param, first)
    }

    /// `eciSetVoiceParam`
    pub fn set_voice_param(&mut self, voice: i32, param: i32, value: i32) -> i32 {
        voice::vc_setVoiceParam(&mut self.h, voice, param, value)
    }

    /// `eciGetVoiceParam`.
    pub fn get_voice_param(&self, voice: i32, param: i32) -> i32 {
        voice::vc_getVoiceParam(&self.h, voice, param)
    }

    /// `eciCopyVoice`
    pub fn copy_voice(&mut self, from: i32, to: i32) -> bool {
        voice::vc_copyVoice(&mut self.h, from, to) != 0
    }

    /// `eciGetVoiceName`.
    pub fn get_voice_name(&self, voice: i32) -> Option<Vec<u8>> {
        voice::vc_getVoiceName(&self.h, voice)
    }

    /// `eciSetVoiceName`.
    pub fn set_voice_name(&mut self, voice: i32, name: &[u8]) -> bool {
        voice::vc_setVoiceName(&mut self.h, voice, name) != 0
    }

    /// `eciGeneratePhonemes`
    pub fn generate_phonemes(&mut self) -> bool {
        false
    }

    /// `eciRegisterFilter`, `eciNewFilter`, `eciActivateFilter`
    pub fn new_filter(&mut self) -> Option<()> {
        None
    }

    fn dict_rec(&self, d: Dict) -> Option<&DictRec> {
        self.dicts.get((d.0 as usize).wrapping_sub(1)).and_then(|r| r.as_ref())
    }

    fn slot_of(&self, language: i32) -> Option<usize> {
        self.slots.iter().position(|s| s.id == language)
    }

    /// `ea_getEngineData`
    fn engine_data(&mut self, language: i32) -> Option<usize> {
        if let Some(i) = self.slot_of(language) {
            return Some(i);
        }
        let slot = self.make_core(language, false).ok()?;
        self.slots.push(slot);
        Some(self.slots.len() - 1)
    }

    fn dict_prelude(&mut self) -> bool {
        env::ev_sendParameters(&mut self.h);
        self.h.calls.push(ApiCall::Synthesize);
        self.flush()
    }

    fn on_machine<T>(&mut self, slot: usize, f: impl FnOnce(&mut Machine) -> R<T>) -> Option<T> {
        let m = &mut self.slots[slot].core.m;
        let r = f(m);
        let fault = m.last_fault.clone();
        let t = std::mem::take(&mut m.vm.trace_out);
        self.trace_out.push_str(&t);
        match r {
            Ok(v) => Some(v),
            Err(j) => {
                self.fault = Some(fault.unwrap_or_else(|| format!("{j:?}")));
                None
            }
        }
    }

    /// `eciNewDict` (`ed_newDict` → `std_newDict` → `ew_newDict`).
    pub fn new_dict(&mut self) -> Option<Dict> {
        if !self.dict_prelude() {
            return None;
        }
        let lang = misc::eo_getParam(&self.h, eciLanguageDialect);
        if lang < 0 {
            return None;
        }
        let slot = self.engine_data(lang)?;
        let set = self.on_machine(slot, |m| {
            // `es_engsynNewDict`.
            let d = m.host.ew.machine;
            let room = m.mem.calloc(crate::bridge::ds_bytes as usize, 1);
            let set = crate::bridge::ds_ctor(m, room, d)?;
            if set != 0 && crate::bridge::ds_failed(m, set)? != 0 {
                crate::bridge::ds_dtor(m, set)?;
                m.mem.free(set);
                return Ok(0);
            }
            Ok(set)
        })?;
        if set == 0 {
            return None;
        }
        self.dicts.push(Some(DictRec { language: lang, eng_dict: set }));
        self.slots[slot].dicts += 1;
        Some(Dict(self.dicts.len() as u32))
    }

    /// `eciGetDict`
    pub fn get_dict(&mut self) -> Option<Dict> {
        let lang = misc::eo_getParam(&self.h, eciLanguageDialect);
        if lang < 0 {
            return None;
        }
        let slot = self.engine_data(lang)?;
        self.slots[slot].active
    }

    /// `ed_rc_to_ECIDictError`.
    fn dict_error(rc: i32) -> i32 {
        if rc == -2 {
            eciDictOutOfMemory
        } else if rc >= 0 {
            eciDictNoError
        } else {
            eciDictAccessError
        }
    }

    /// `active_slot`
    fn active_slot_ok(lang: i32) -> bool {
        let family = (lang & 0xff0000) >> 16;
        let dialect = lang & 0xff;
        (1..=0x12).contains(&family) && dialect < 2
    }

    /// `eciSetDict`
    pub fn set_dict(&mut self, dict: Option<Dict>) -> i32 {
        let Some(d) = dict else {
            // `ed_deactivate_all_dicts`.
            let all = std::mem::take(&mut self.active_dicts);
            for (_, d) in all {
                self.std_activate(d, false);
            }
            return Self::dict_error(0);
        };
        let rc = self.std_activate(d, true);
        let rc = if rc >= 0 {
            // `ed_add_active_dict`.
            match self.dict_rec(d).map(|r| r.language) {
                Some(lang) => {
                    if Self::active_slot_ok(lang) {
                        self.active_dicts.retain(|(l, _)| *l != lang);
                        self.active_dicts.push((lang, d));
                    }
                    0
                }
                None => -3,
            }
        } else {
            rc
        };
        Self::dict_error(rc)
    }

    /// `std_activateDict` / `std_deactivateDict`.
    fn std_activate(&mut self, d: Dict, on: bool) -> i32 {
        let Some((lang, set)) = self.dict_rec(d).map(|r| (r.language, r.eng_dict)) else {
            return -3;
        };
        let Some(slot) = self.engine_data(lang) else {
            return -3;
        };
        self.slots[slot].active = on.then_some(d);
        let set = if on { set } else { 0 };
        // `ew_setDict` → `setCurrentUserDict`.
        self.on_machine(slot, |m| {
            let dm = m.host.ew.machine;
            crate::bridge::setCurrentUserDict(m, dm, set)
        });
        0
    }

    /// `eciDeleteDict`
    pub fn delete_dict(&mut self, dict: Dict) -> i32 {
        let Some((lang, set)) = self.dict_rec(dict).map(|r| (r.language, r.eng_dict)) else {
            return 0;
        };
        // `ed_delete_active_dict`.
        self.active_dicts.retain(|&(l, d)| !(l == lang && d == dict));
        // `std_deleteDict`.
        if let Some(slot) = self.engine_data(lang) {
            if self.slots[slot].active == Some(dict) {
                self.slots[slot].active = None;
            }
            self.on_machine(slot, |m| {
                crate::bridge::ds_dtor(m, set)?;
                m.mem.free(set);
                Ok(())
            });
            if self.slots[slot].dicts > 0 {
                self.slots[slot].dicts -= 1;
            }
        }
        if let Some(r) = self.dicts.get_mut(dict.0 as usize - 1) {
            *r = None;
        }
        0
    }

    fn dict_target(&mut self, dict: Dict) -> Option<(usize, Ref)> {
        let (lang, set) = self.dict_rec(dict).map(|r| (r.language, r.eng_dict))?;
        Some((self.engine_data(lang)?, set))
    }

    /// `eciLoadDict`, of the text of the file and not of its name: a line for each word, a tab, and what is said for it.
    pub fn load_dict(&mut self, dict: Dict, volume: i32, text: &[u8]) -> i32 {
        if !self.plain_road() || !(0..=2).contains(&volume) {
            return eciDictInvalidVolume;
        }
        let Some((slot, set)) = self.dict_target(dict) else {
            return Self::dict_error(-3);
        };
        match self.on_machine(slot, |m| crate::bridge::ds_loadText(m, set, volume, text)) {
            Some(rc) => Self::dict_error(rc),
            None => eciDictAccessError,
        }
    }

    /// `eciSaveDict`
    pub fn save_dict(&mut self, _dict: Dict, _volume: i32, _name: &[u8]) -> i32 {
        DICT_NOT_SUPPORTED
    }

    /// `ed_road`
    fn plain_road(&self) -> bool {
        !matches!(
            misc::eo_getParam(&self.h, eciLanguageDialect),
            0x60000 | 0x60001 | 0x60100 | 0x60101 | 0x60201 | 0x60800 | 0x60801 | 0xa0000 | 0xa0800 | 0x80000 | 0x80800
        )
    }

    /// `eciUpdateDict`
    pub fn update_dict(&mut self, dict: Dict, volume: i32, key: &[u8], says: Option<&[u8]>) -> i32 {
        if !self.plain_road() || volume == eciMainDictExt {
            return eciDictInvalidVolume;
        }
        let key = crate::eci::cstr(key, 0).to_vec();
        let says = says.map(|s| crate::eci::cstr(s, 0).to_vec());
        // `std_updateDict`.
        let Some((slot, set)) = self.dict_target(dict) else {
            return Self::dict_error(-3);
        };
        if !(0..=2).contains(&volume) || key.is_empty() || says.as_ref().is_some_and(|s| s.is_empty()) {
            return Self::dict_error(-3);
        }
        let rc = self.on_machine(slot, |m| {
            let k = m.mem.strdup(&key);
            let v = match &says {
                Some(s) => m.mem.strdup(s),
                None => 0,
            };
            let r = crate::bridge::ds_updateEntry(m, set, volume, k, v);
            m.mem.free(k);
            if v != 0 {
                m.mem.free(v);
            }
            r
        });
        match rc {
            Some(0) => Self::dict_error(0),
            Some(_) => Self::dict_error(-15),
            None => eciDictAccessError,
        }
    }

    /// `eciDictLookup`
    pub fn dict_lookup(&mut self, dict: Dict, volume: i32, key: &[u8]) -> Option<Vec<u8>> {
        if !self.plain_road() || !(0..=2).contains(&volume) {
            return None;
        }
        let key = crate::eci::cstr(key, 0).to_vec();
        if key.is_empty() {
            return None;
        }
        let (slot, set) = self.dict_target(dict)?;
        self.on_machine(slot, |m| {
            let k = m.mem.strdup(&key);
            let found = crate::bridge::ds_lookup(m, set, volume, k)?;
            m.mem.free(k);
            Ok((found != 0).then(|| {
                let n = m.mem.strlen(found);
                m.mem.slice(found, n).to_vec()
            }))
        })
        .flatten()
    }

    fn dict_find(&mut self, dict: Dict, volume: i32, first: bool) -> Result<(Vec<u8>, Vec<u8>), i32> {
        if !self.plain_road() || volume == eciMainDictExt {
            return Err(eciDictInvalidVolume);
        }
        let Some((slot, set)) = self.dict_target(dict) else {
            return Err(Self::dict_error(-3));
        };
        if !(0..=2).contains(&volume) {
            return Err(Self::dict_error(-3));
        }
        let got = self.on_machine(slot, |m| {
            let mark = m.mem.stack_mark();
            let w = m.mem.stack_alloc(4);
            let x = m.mem.stack_alloc(4);
            m.mem.set_i32(w, 0);
            m.mem.set_i32(x, 0);
            if first {
                crate::bridge::ds_findFirst(m, set, volume, w, x)?;
            } else {
                crate::bridge::ds_findNext(m, set, volume, w, x)?;
            }
            let (wp, xp) = (m.mem.i32(w), m.mem.i32(x));
            m.mem.stack_release(mark);
            let read = |m: &Machine, p: Ref| {
                let n = m.mem.strlen(p);
                m.mem.slice(p, n).to_vec()
            };
            Ok((wp != 0 && xp != 0).then(|| (read(m, wp), read(m, xp))))
        });
        match got {
            Some(Some(kv)) => Ok(kv),
            Some(_) => Err(eciDictNoEntry),
            None => Err(eciDictAccessError),
        }
    }

    /// `eciDictFindFirst`.
    pub fn dict_find_first(&mut self, dict: Dict, volume: i32) -> Result<(Vec<u8>, Vec<u8>), i32> {
        self.dict_find(dict, volume, true)
    }

    /// `eciDictFindNext`.
    pub fn dict_find_next(&mut self, dict: Dict, volume: i32) -> Result<(Vec<u8>, Vec<u8>), i32> {
        self.dict_find(dict, volume, false)
    }
}
