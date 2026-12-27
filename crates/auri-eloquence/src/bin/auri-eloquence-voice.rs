//! auri-eloquence-voice: Eloquence speaking one message for Auri.
//!
//!   auri-eloquence-voice FOLDER list
//!       writes a line for each voice of each language there is in the
//!       folder: the number of the language, that of the voice (1 to 8),
//!       and the eight parameters of the voice, apart by spaces
//!   auri-eloquence-voice FOLDER speak LANGUAGE
//!       speaks what it reads, and ends
//!
//! What is read from the standard input, until its end, in order (all
//! numbers little-endian, u32 or i32):
//!   'P' which value   a parameter of the engine
//!   'C' voice         the voice of the language to speak in
//!   'V' which value   a parameter of the voice
//!   'D' volume n path a dictionary, n bytes of path
//!   'T' n text        text in the language's character set, n bytes
//!   'M' mark          a mark, between the text before and after it
//! What is written to the standard output:
//!   'R' u32           the rate of the sound, in samples a second; first, once
//!   'A' u32 n, n*i16  sound, one channel
//!   'M' u32           a mark: the sound before it is written, that after it not yet
//!
//! It speaks a sentence once all of it was read, and ends when all is spoken
//! or as soon as nothing reads it. Started before there is a message, it waits for one
//! with the language and its dictionaries loaded.
//!
//! It ends with 0 when all went well, 1 when the folder cannot be used, 2
//! when the engine failed, 3 when nothing reads it, 4 when the message is cut
//! off or none, and 64 when it is started otherwise than above.

use auri_eloquence_engine::api::{eciInputType, eciLanguageDialect, eciNumVoiceParams, eciSampleRate};
use auri_eloquence_engine::{CallbackReturn, Dict, Engine, Message};
use std::ffi::OsStr;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::process::ExitCode;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// The most of a message, of a path and of a dictionary read at once.
const MOST_TEXT: u32 = 4 * 1024 * 1024;
const MOST_PATH: u32 = 4096;
const MOST_DICTIONARY: u64 = 32 * 1024 * 1024;
/// Samples the engine hands over at a time.
const BUFFER: usize = 2048;
const VOICES: i32 = 8;
/// The voice a message is spoken in: the others are copied to it.
const ACTIVE: i32 = 0;
/// The rules of a language call each other deeply.
const STACK: usize = 32 * 1024 * 1024;

const UNUSABLE: u8 = 1;
const FAILED: u8 = 2;
const UNREAD: u8 = 3;
const CUT_OFF: u8 = 4;
const MISUSED: u8 = 64;

fn main() -> ExitCode {
    let done = std::thread::Builder::new().stack_size(STACK).spawn(run).map(std::thread::JoinHandle::join);
    ExitCode::from(done.map_or(FAILED, |ended| ended.unwrap_or(FAILED)))
}

fn run() -> u8 {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let texts: Vec<Option<&str>> = args.iter().map(|a| a.to_str()).collect();
    let done = match (args.first(), texts.get(1..)) {
        (Some(folder), Some([Some("list")])) => list(Path::new(folder)),
        (Some(folder), Some([Some("speak"), Some(language)])) => match language.parse() {
            Ok(language) => speak(Path::new(folder), language),
            Err(_) => Err(MISUSED),
        },
        _ => Err(MISUSED),
    };
    done.err().unwrap_or(0)
}

/// The engine with a language of the folder; why there is none goes to the standard error.
fn engine(folder: &Path, language: i32) -> Result<Engine, u8> {
    Engine::new(folder, language).map_err(|e| {
        eprintln!("{e}");
        UNUSABLE
    })
}

fn list(folder: &Path) -> Result<(), u8> {
    let languages = Engine::available_languages(folder);
    let Some(first) = languages.first() else {
        eprintln!("there is no language in {}", folder.display());
        return Err(UNUSABLE);
    };
    let mut engine = engine(folder, *first)?;
    let mut listed = String::new();
    for language in &languages {
        if engine.get_param(eciLanguageDialect) != *language && engine.set_param(eciLanguageDialect, *language) < 0 {
            continue;
        }
        for voice in 1..=VOICES {
            listed += &format!("{language} {voice}");
            for which in 0..eciNumVoiceParams {
                listed += &format!(" {}", engine.get_voice_param(voice, which));
            }
            listed.push('\n');
        }
    }
    write(listed.as_bytes()).then_some(()).ok_or(UNREAD)
}

/// False when nobody reads it any more.
fn write(bytes: &[u8]) -> bool {
    let mut out = std::io::stdout().lock();
    out.write_all(bytes).and_then(|()| out.flush()).is_ok()
}

fn speak(folder: &Path, language: i32) -> Result<(), u8> {
    let mut engine = engine(folder, language)?;
    let unread = Arc::new(AtomicBool::new(false));
    let told = unread.clone();
    engine.register_callback(Some(Box::new(move |message| {
        let written = match message {
            Message::Waveform(samples) => {
                let mut block = tagged(b'A', samples.len() as u32);
                block.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
                write(&block)
            }
            Message::Index(mark) => write(&tagged(b'M', mark as u32)),
            _ => true,
        };
        if written {
            return CallbackReturn::DataProcessed;
        }
        told.store(true, Ordering::Relaxed);
        CallbackReturn::DataAbort
    })));
    engine.set_output_buffer(BUFFER);
    // Commands in the text are obeyed: Auri leaves none in it that are not its own, or allowed.
    engine.set_param(eciInputType, 1);
    read_message(&mut engine)?;
    engine.synthesize();
    if unread.load(Ordering::Relaxed) {
        return Err(UNREAD);
    }
    if let Some(why) = engine.fault() {
        eprintln!("{why}");
        return Err(FAILED);
    }
    Ok(())
}

fn tagged(tag: u8, number: u32) -> Vec<u8> {
    let mut block = vec![tag];
    block.extend(number.to_le_bytes());
    block
}

/// The rate of the sound, by the number of the engine's parameter for it.
fn rate_of(number: i32) -> u32 {
    const RATES: [u32; 7] = [8000, 11025, 22050, 16000, 32000, 44100, 48000];
    usize::try_from(number).ok().and_then(|n| RATES.get(n)).copied().unwrap_or(11025)
}

/// Everything that is read, handed to the engine. It speaks a sentence as
/// soon as it has all of it, so the rate is written before the first text.
fn read_message(engine: &mut Engine) -> Result<(), u8> {
    let mut dictionary = None;
    let mut rated = false;
    loop {
        let tag = next_tag()?;
        if !rated && matches!(tag, Some(b'T' | b'M') | None) {
            rated = true;
            if !write(&tagged(b'R', rate_of(engine.get_param(eciSampleRate)))) {
                return Err(UNREAD);
            }
        }
        let Some(tag) = tag else { return Ok(()) };
        match tag {
            b'P' => {
                engine.set_param(number()?, number()?);
            }
            b'C' => {
                engine.copy_voice(number()?, ACTIVE);
            }
            b'V' => {
                engine.set_voice_param(ACTIVE, number()?, number()?);
            }
            b'D' => {
                let volume = number()?;
                let path = bytes(MOST_PATH)?;
                load_dictionary(engine, &mut dictionary, volume, Path::new(OsStr::from_bytes(&path)));
            }
            b'T' => {
                engine.add_text(&bytes(MOST_TEXT)?);
            }
            b'M' => {
                engine.insert_index(number()?);
            }
            _ => return Err(CUT_OFF),
        }
    }
}

/// The dictionary file at `path`, added to those of the language.
fn load_dictionary(engine: &mut Engine, dictionary: &mut Option<Dict>, volume: i32, path: &Path) {
    if dictionary.is_none() {
        *dictionary = engine.new_dict();
        engine.set_dict(*dictionary);
    }
    let mut text = Vec::new();
    let read = std::fs::File::open(path).and_then(|file| file.take(MOST_DICTIONARY).read_to_end(&mut text));
    let loaded = read.is_ok() && dictionary.is_some_and(|d| engine.load_dict(d, volume, &text) == 0);
    if !loaded {
        eprintln!("{}: not a dictionary Eloquence reads", path.display());
    }
}

/// The next tag; `None` at the end of the message.
fn next_tag() -> Result<Option<u8>, u8> {
    let mut tag = [0u8; 1];
    match std::io::stdin().lock().read_exact(&mut tag) {
        Ok(()) => Ok(Some(tag[0])),
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => Ok(None),
        Err(_) => Err(CUT_OFF),
    }
}

fn number() -> Result<i32, u8> {
    let mut b = [0u8; 4];
    std::io::stdin().lock().read_exact(&mut b).map_err(|_| CUT_OFF)?;
    Ok(i32::from_le_bytes(b))
}

/// A text with its length before it.
fn bytes(most: u32) -> Result<Vec<u8>, u8> {
    let size = number()? as u32;
    if size > most {
        return Err(CUT_OFF);
    }
    let mut text = vec![0; size as usize];
    std::io::stdin().lock().read_exact(&mut text).map_err(|_| CUT_OFF)?;
    Ok(text)
}
