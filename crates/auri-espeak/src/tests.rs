//! Nothing here is heard: the sound goes into memory.

use super::voices as voices_listed;
use super::*;
use player::{Made, Spoken, Stopped};
use std::sync::{Arc, Mutex};
use std::time::Duration;

/// What a test synthesizer was asked to say, and in which voice.
type Asked = Arc<Mutex<Vec<(String, Voice)>>>;

/// Says each text as one sample a character, or without end for "forever".
struct Fake(Asked);

impl Synth for Fake {
    /// Each mark among the samples of the characters before it.
    fn speak(&self, text: &str, marks: &[auri_speech::Mark], voice: &Voice, _: &Stopped) -> Spoken {
        self.0.lock().unwrap().push((text.to_string(), voice.clone()));
        if text == "forever" {
            return Spoken { rate: 22050, samples: Box::new(std::iter::repeat(Made::Sample(1000))) };
        }
        let mut made = Vec::new();
        for (at, c) in text.char_indices().map(|(at, _)| at).chain([text.len()]).zip(text.chars().map(Some).chain([None])) {
            made.extend(marks.iter().filter(|(m, _)| *m == at).map(|(_, mark)| Made::Mark(*mark)));
            if c.is_some() {
                made.extend(std::iter::repeat_n(Made::Sample(1000), 220));
            }
        }
        Spoken { rate: 22050, samples: Box::new(made.into_iter()) }
    }
}

/// What `synth` makes of a message nothing cancels.
fn say(synth: &dyn Synth, text: &str, marks: &[auri_speech::Mark], voice: &Voice) -> Spoken {
    synth.speak(text, marks, voice, &Stopped::never())
}

/// An output into memory, which takes a millisecond for each write as a real one would.
struct Memory(Arc<Mutex<Vec<f32>>>);

impl auri_sound::Device for Memory {
    fn rate(&self) -> u32 {
        48000
    }
    fn write(&mut self, samples: &[f32]) -> Result<(), String> {
        std::thread::sleep(Duration::from_millis(1));
        self.0.lock().unwrap().extend_from_slice(samples);
        Ok(())
    }
    fn rest(&mut self) {}
    fn present(&mut self) -> bool {
        true
    }
    fn describe(&self) -> String {
        "memory".into()
    }
}

fn voices() -> Vec<(String, String)> {
    [("Turkish", "tr"), ("English (Great Britain)", "en-gb"), ("German", "de"), ("French (France)", "fr-fr"), ("Cherokee ", "chr")].map(|(n, l)| (n.to_string(), l.to_string())).to_vec()
}

fn variants() -> Vec<(String, String)> {
    [("Alex", "Alex"), ("max", "Max")].map(|(f, n)| (f.to_string(), n.to_string())).to_vec()
}

fn backend(output: bool) -> (EspeakBackend, Asked, Arc<Mutex<Vec<f32>>>) {
    let asked = Asked::default();
    let heard: Arc<Mutex<Vec<f32>>> = Default::default();
    let theirs = heard.clone();
    let opener: Opener = if output { Box::new(move || Ok(Box::new(Memory(theirs.clone())))) } else { Box::new(|| Err("no output".into())) };
    let b = EspeakBackend::with(Box::new(Fake(asked.clone())), opener, voices(), variants(), "tr_TR.UTF-8").unwrap();
    (b, asked, heard)
}

async fn next(b: &mut EspeakBackend) -> BackendEvent {
    tokio::time::timeout(Duration::from_secs(5), b.next_event()).await.expect("an event in time").expect("the backend runs")
}

#[tokio::test]
async fn a_message_is_played_and_ends() {
    let (mut b, asked, heard) = backend(true);
    b.speak(1, "merhaba").await.unwrap();
    assert_eq!(next(&mut b).await, BackendEvent::Began(1));
    assert_eq!(next(&mut b).await, BackendEvent::Ended(1));
    // 7 × 220 samples at 22050 Hz, at 48000 Hz; then a little silence.
    let played = heard.lock().unwrap().iter().filter(|s| **s != 0.0).count();
    assert!((3340..=3360).contains(&played), "{played}");
    // Turkish, Auri's language, where nothing is set.
    assert_eq!(asked.lock().unwrap()[0].1.name, "tr");
}

#[tokio::test]
async fn cancelling_stops_the_message_and_drops_the_ones_after_it() {
    let (mut b, asked, _) = backend(true);
    b.speak(1, "forever").await.unwrap();
    assert_eq!(next(&mut b).await, BackendEvent::Began(1));
    b.speak(2, "never said").await.unwrap();
    b.cancel().await.unwrap();
    assert_eq!(next(&mut b).await, BackendEvent::Cancelled(1));
    b.speak(3, "next").await.unwrap();
    assert_eq!(next(&mut b).await, BackendEvent::Began(3));
    assert_eq!(next(&mut b).await, BackendEvent::Ended(3));
    let said: Vec<String> = asked.lock().unwrap().iter().map(|(t, _)| t.clone()).collect();
    assert_eq!(said, ["forever", "next"]);
}

#[tokio::test]
async fn marks_are_told_once_the_sound_before_them_is_played_and_without_an_output_at_once() {
    let parts = auri_speech::languages::parts_marked("ab cd", &[], &[], &[(0, 1), (3, 2)]);
    for output in [true, false] {
        let (mut b, asked, heard) = backend(output);
        assert_eq!(b.speak_parts(1, &parts).await.unwrap(), 1);
        let mut events = Vec::new();
        let mut played = Vec::new();
        loop {
            let event = next(&mut b).await;
            events.push(event);
            played.push(heard.lock().unwrap().len());
            if event == BackendEvent::Ended(1) {
                break;
            }
        }
        assert_eq!(events, [BackendEvent::Began(1), BackendEvent::Mark(1, 1), BackendEvent::Mark(1, 2), BackendEvent::Ended(1)]);
        if output {
            // One message; the second mark after three characters' sound (3 × 220 samples at 22050 Hz, at 48000 Hz).
            assert_eq!(asked.lock().unwrap().iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>(), ["ab cd"]);
            assert!(played[2] >= 1400, "{played:?}");
        }
    }
}

#[tokio::test]
async fn without_an_output_a_message_ends_at_once() {
    let (mut b, asked, _) = backend(false);
    b.speak(1, "merhaba").await.unwrap();
    assert_eq!(next(&mut b).await, BackendEvent::Began(1));
    assert_eq!(next(&mut b).await, BackendEvent::Ended(1));
    assert!(asked.lock().unwrap().is_empty());
}

#[tokio::test]
async fn nothing_to_say_begins_and_ends() {
    let (mut b, _, _) = backend(true);
    b.speak(1, "").await.unwrap();
    assert_eq!(next(&mut b).await, BackendEvent::Began(1));
    assert_eq!(next(&mut b).await, BackendEvent::Ended(1));
}

#[tokio::test]
async fn parts_in_other_languages_are_spoken_by_their_voices() {
    let (mut b, asked, _) = backend(true);
    b.configure(&SpeechSettings { voice: Some("Turkish".into()), variant: Some("Alex".into()), auto_language: true, ..Default::default() })
        .await
        .unwrap();
    let parts = [
        Part::new("bir ", None),
        Part::new("iki ", Some("tr")),
        Part::new("three ", Some("en")),
        Part { apart: true, ..Part::new("dört", None) },
    ];
    assert_eq!(b.speak_parts(1, &parts).await.unwrap(), 3);
    for _ in 0..6 {
        next(&mut b).await;
    }
    let said: Vec<(String, String, bool)> = asked.lock().unwrap().iter().map(|(t, v)| (t.clone(), v.name.clone(), v.pause_at_end)).collect();
    // Into another voice the words run on; before a part set apart, a pause.
    assert_eq!(
        said,
        [
            ("bir iki ".to_string(), "Turkish+Alex".to_string(), false),
            ("three ".into(), "English (Great Britain)+Alex".into(), true),
            ("dört".into(), "Turkish+Alex".into(), false)
        ]
    );
}

#[tokio::test]
async fn what_espeak_ng_does_not_have_is_not_set() {
    let (mut b, asked, _) = backend(true);
    // A voice of another synthesizer; a variant by the name the speech server gives it.
    b.configure(&SpeechSettings {
        voice: Some("Eloquence Turkish".into()),
        language: Some("de".into()),
        variant: Some("Max".into()),
        ..Default::default()
    })
    .await
    .unwrap();
    b.speak(1, "eins").await.unwrap();
    b.configure(&SpeechSettings { voice: Some("German".into()), variant: Some("nonesuch".into()), ..Default::default() }).await.unwrap();
    b.speak(2, "zwei").await.unwrap();
    for _ in 0..4 {
        next(&mut b).await;
    }
    let names: Vec<String> = asked.lock().unwrap().iter().map(|(_, v)| v.name.clone()).collect();
    assert_eq!(names, ["de+max", "German"]);
}

#[tokio::test]
async fn a_voice_whose_name_ends_in_a_blank_can_be_set() {
    let (mut b, asked, _) = backend(true);
    // As a file or a window has it, without the blank.
    b.configure(&SpeechSettings { voice: Some("Cherokee".into()), ..Default::default() }).await.unwrap();
    b.speak(1, "one").await.unwrap();
    next(&mut b).await;
    assert_eq!(asked.lock().unwrap()[0].1.name, "Cherokee ");
}

#[test]
fn each_voice_is_listed_also_in_each_variant() {
    let listed = with_variants(&voices()[..1], &variants());
    let names: Vec<&str> = listed.iter().map(|v| v.name.as_str()).collect();
    assert_eq!(names, ["Turkish", "Turkish+Alex", "Turkish+max"]);
    assert_eq!(listed[2].variant, "max");
}

#[tokio::test]
async fn without_language_switching_the_voice_set_speaks_all() {
    let (mut b, asked, _) = backend(true);
    b.configure(&SpeechSettings { language: Some("de".into()), ..Default::default() }).await.unwrap();
    b.speak_parts(1, &[Part::new("eins ", None), Part::new("two", Some("en"))]).await.unwrap();
    next(&mut b).await;
    next(&mut b).await;
    assert_eq!(asked.lock().unwrap()[0], ("eins two".to_string(), voice("de".into(), &SpeechSettings::default())));
    assert!(!asked.lock().unwrap()[0].1.pause_at_end);
}

#[tokio::test]
async fn a_language_without_a_voice_comes_to_its_main_language_or_english() {
    let (b, _, _) = backend(true);
    assert_eq!(b.spoken_language("de_AT"), "de");
    assert_eq!(b.spoken_language("en-GB"), "en-gb");
    assert_eq!(b.spoken_language("xx"), "en");
    assert_eq!(b.spoken_language("fr"), "fr-fr");
}

#[test]
fn settings_come_to_espeak_ng_scales() {
    let normal = voice("tr".into(), &SpeechSettings::default());
    assert_eq!((normal.rate, normal.pitch, normal.volume, normal.punctuation), (175, 50, 100, 0));
    let s = SpeechSettings {
        rate: Some(100),
        pitch: Some(-100),
        volume: Some(0),
        punctuation: Some("all".into()),
        ..Default::default()
    };
    let v = voice("tr".into(), &s);
    assert_eq!((v.rate, v.pitch, v.volume, v.punctuation), (449, 0, 50, 1));
    assert_eq!(voice("tr".into(), &SpeechSettings { rate: Some(-100), pitch: Some(100), ..Default::default() }).rate, 80);
    assert_eq!(voice("tr".into(), &SpeechSettings { pitch: Some(100), ..Default::default() }).pitch, 99);
}

/// eSpeak NG itself, into memory: its voices are listed, it speaks, the
/// rate and the variant change what it makes.
#[test]
fn espeak_ng_speaks_into_memory() {
    let Ok(listed) = voices_listed() else {
        eprintln!("eSpeak NG cannot start here; not tried");
        return;
    };
    assert!(listed.iter().any(|v| v.language == "tr" && v.variant == "none"), "a Turkish voice");
    assert!(listed.iter().any(|v| v.name == "English (Great Britain)"), "names with blanks, not _");
    let made = |name: &str, rate: i8| {
        let spoken = say(&espeak::Espeak::default(), "merhaba dünya", &[], &voice(name.into(), &SpeechSettings { rate: Some(rate), ..Default::default() }));
        (spoken.rate, spoken.samples.collect::<Vec<Made>>())
    };
    let (rate, normal) = made("tr", 0);
    assert!(rate >= 16000, "{rate}");
    assert!(normal.len() > rate as usize / 4, "{}", normal.len());
    let (_, fast) = made("tr", 100);
    assert!(fast.len() * 3 < normal.len() * 2, "faster: {} against {}", fast.len(), normal.len());
    // A variant is set by its file: "max", not its name "Max".
    let (_, varied) = made("Turkish+max", 0);
    assert_ne!(varied, normal, "the variant is not the voice itself");
    // The pause after the last sentence only where one is asked for.
    let paused = say(&espeak::Espeak::default(), "merhaba dünya", &[], &Voice { pause_at_end: true, ..voice("tr".into(), &SpeechSettings::default()) });
    assert!(paused.samples.count() > normal.len());
    // Let go early, it is stopped and waited for.
    let mut cut = say(&espeak::Espeak::default(), "bir iki üç dört beş altı yedi sekiz dokuz on", &[], &voice("tr".into(), &SpeechSettings::default())).samples;
    assert!(cut.by_ref().take(100).count() == 100);
    drop(cut);
    // Nothing to say is no sound.
    assert_eq!(say(&espeak::Espeak::default(), "", &[], &voice("tr".into(), &SpeechSettings::default())).samples.count(), 0);
}

/// eSpeak NG's library, through Auri's program for it, into memory: the
/// marks of a message come among its sound where eSpeak NG reached them.
#[test]
fn espeak_ng_s_library_tells_where_the_marks_are() {
    let synth = espeak::synth();
    if !synth.marks_within() {
        eprintln!("Auri's program for eSpeak NG's library was not built here; not tried");
        return;
    }
    let text = "bir iki üç dört beş altı yedi sekiz";
    let voice = voice("tr".into(), &SpeechSettings::default());
    let made: Vec<Made> = say(&*synth, text, &[(0, 1), (8, 2), (text.len(), 3)], &voice).samples.collect();
    let at = |mark: u32| made.iter().position(|m| *m == Made::Mark(mark)).unwrap_or_else(|| panic!("mark {mark} told"));
    let before = |i: usize| made[..i].iter().filter(|m| matches!(m, Made::Sample(_))).count();
    assert!(at(1) < at(2) && at(2) < at(3));
    let all = before(made.len());
    assert!(before(at(1)) < all / 20, "the first at its beginning: {} of {all}", before(at(1)));
    assert!((all / 10..all / 2).contains(&before(at(2))), "the second after two words: {} of {all}", before(at(2)));
    // As much sound as eSpeak NG's own program makes of it.
    let own = say(&espeak::Espeak::default(), text, &[], &voice).samples.count();
    assert!(all.abs_diff(own) < own / 20, "{all} against {own}");
    // Characters SSML gives a meaning to are words like any other.
    let plain = say(&*synth, "a < b & c", &[], &voice).samples.count();
    assert!(plain > 0);
}

#[test]
fn marks_close_together_are_each_where_their_word_is() {
    let synth = espeak::synth();
    if !synth.marks_within() {
        eprintln!("Auri's program for eSpeak NG's library was not built here; not tried");
        return;
    }
    let words = |text: &str| std::iter::once(0).chain(text.match_indices(' ').map(|(i, _)| i + 1)).zip(1..).collect::<Vec<auri_speech::Mark>>();
    let places = |text: &str, marks: &[auri_speech::Mark], language: &str, rate: i8| {
        let settings = SpeechSettings { rate: Some(rate), ..SpeechSettings::default() };
        let (mut sound, mut places) = (0, Vec::new());
        for m in say(&*synth, text, marks, &voice(language.into(), &settings)).samples {
            match m {
                Made::Sample(_) => sound += 1,
                Made::Mark(_) => places.push(sound),
            }
        }
        assert_eq!(places.len(), marks.len(), "every mark told in {text:?}: {places:?}");
        places
    };
    // Words so short and fast that several marks come in one call of
    // eSpeak NG's: each is where it is when it is the only one.
    let text = "a b c d e f g h i j";
    let all = places(text, &words(text), "en", 100);
    let alone: Vec<usize> = words(text).into_iter().map(|mark| places(text, &[mark], "en", 100)[0]).collect();
    assert_eq!(all, alone);
    // Nor lost after a full stop, where eSpeak NG looks on for a capital.
    for (text, language) in [("Save. Cancel. OK. Yes.", "en"), ("Kaydet. İptal. Tamam.", "tr")] {
        places(text, &words(text), language, 0);
    }
}

/// eSpeak NG 1.52 tells no mark before some numbers and after some emoji, and
/// the one before it twice: Auri's program tells each once, and in order.
#[test]
fn a_mark_espeak_ng_loses_is_told_all_the_same() {
    let synth = espeak::synth();
    if !synth.marks_within() {
        eprintln!("Auri's program for eSpeak NG's library was not built here; not tried");
        return;
    }
    for (text, language) in [("Save. 1,234.56, [x]. Next! \u{1f600}! ", "hi"), ("!: 10%, \u{1f600}: 3.5: Save ", "ko"), ("\u{4f60}\u{597d}, 3.5! Save, 1,234.56 ", "cmn")] {
        let marks: Vec<auri_speech::Mark> = std::iter::once(0).chain(text.match_indices(' ').map(|(i, _)| i + 1)).zip(1..).collect();
        let told: Vec<u32> = say(&*synth, text, &marks, &voice(language.into(), &SpeechSettings::default()))
            .samples
            .filter_map(|m| if let Made::Mark(mark) = m { Some(mark) } else { None })
            .collect();
        assert_eq!(told, marks.iter().map(|(_, mark)| *mark).collect::<Vec<_>>(), "{text:?} in {language}");
    }
}

#[test]
fn what_espeak_ng_takes_for_its_own_commands_is_made_words() {
    assert_eq!(espeak::neutral("a \u{1}300S b [[h@l'oU]]\tc\nd\r\u{85}"), "a  300S b  [ [h@l'oU]]\tc\nd  ");
    // Auri's own marks pass as they are.
    let ssml = auri_speech::languages::ssml("x \u{1}0A y", &[(0, 1), (2, 2)]);
    assert_eq!(espeak::neutral(&ssml), "<mark name=\"1\"/>x\n<mark name=\"2\"/> 0A y");
}

/// The samples and the marks of a message, apart.
fn sound_and_marks(made: Vec<Made>) -> (Vec<i16>, Vec<u32>) {
    let mut out = (Vec::new(), Vec::new());
    for m in made {
        match m {
            Made::Sample(s) => out.0.push(s),
            Made::Mark(m) => out.1.push(m),
        }
    }
    out
}

/// Text that holds eSpeak NG's commands neither changes how it speaks nor
/// raises a mark: the words after one are heard, and only Auri's marks told.
#[test]
fn text_does_not_command_espeak_ng_s_library() {
    let synth = espeak::synth();
    if !synth.marks_within() {
        eprintln!("Auri's program for eSpeak NG's library was not built here; not tried");
        return;
    }
    let voice = voice("en".into(), &SpeechSettings::default());
    let plain = say(&*synth, "one two three four", &[], &voice).samples.count();
    for marks in [vec![], vec![(0, 1)]] {
        let (sound, told) = sound_and_marks(say(&*synth, "one \u{1}7M two \u{1}2000M three four", &marks, &voice).samples.collect());
        assert_eq!(told, marks.iter().map(|(_, m)| *m).collect::<Vec<u32>>());
        assert!(sound.len() * 10 > plain * 8, "{} against {plain}", sound.len());
    }
    // The volume set to nothing inside the text: what comes after it is heard all the same.
    let (sound, _) = sound_and_marks(say(&*synth, "one \u{1}0A two three four, button", &[], &voice).samples.collect());
    let late = &sound[sound.len() / 2..];
    assert!(late.iter().filter(|s| s.unsigned_abs() > 300).count() > late.len() / 20, "the end is silent");
}

/// Auri's program for eSpeak NG's library, handed a command inside the text
/// by whatever runs it: it acts on none, and tells no mark it was not given.
#[test]
fn the_program_for_espeak_ng_s_library_acts_on_no_command_in_the_text() {
    use std::io::{Read, Write};
    use std::process::{Command, Stdio};
    let program = env!("AURI_ESPEAK_VOICE_BUILT");
    if program.is_empty() {
        eprintln!("Auri's program for eSpeak NG's library was not built here; not tried");
        return;
    }
    for text in ["one \u{1}7M two", "<mark name=\"1\"/>one \u{1}2000M two \u{1}4096M three"] {
        let mut child = Command::new(program).args(["-v", "en"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
        child.stdin.take().unwrap().write_all(text.as_bytes()).unwrap();
        let mut out = Vec::new();
        child.stdout.take().unwrap().read_to_end(&mut out).unwrap();
        assert!(child.wait().unwrap().success(), "{text:?}");
        // After the rate ('R' and four bytes): sound ('A', a count, two bytes each) and marks ('M', four bytes).
        let (mut at, mut marks) = (5, Vec::new());
        while at < out.len() {
            let word = u32::from_le_bytes(out[at + 1..at + 5].try_into().unwrap());
            match out[at] {
                b'A' => at += 5 + 2 * word as usize,
                b'M' => {
                    marks.push(word);
                    at += 5;
                }
                other => panic!("{other}"),
            }
        }
        assert_eq!(marks, if text.starts_with('<') { vec![1] } else { vec![] }, "{text:?}");
    }
}
