//! The program itself, with Eloquence's languages where they are built (or
//! [`DATA`] names them), into memory.

use super::*;
use auri_espeak::player::{Made, Stopped};
use auri_speech::{EloquenceSettings, ShortenPauses, SpeechSettings};

/// Eloquence, and its voices; `None` where it is not installed.
fn eloquence(folder: Option<PathBuf>) -> Option<(Engine, Presets)> {
    match (listed(), Engine::find(folder)) {
        (Ok(presets), Ok(engine)) => Some((engine, presets)),
        (Err(e), _) | (_, Err(e)) => {
            assert!(std::env::var_os(DATA).is_none(), "{e}");
            eprintln!("Eloquence is not built here; not tried: {e}");
            None
        }
    }
}

fn voice(presets: &Presets, tag: &str, s: &SpeechSettings) -> Voice {
    let language = languages::LANGUAGES.iter().find(|l| l.tag == tag).unwrap();
    scale::voice(presets, language, 1, s, 0)
}

fn made(engine: &Engine, text: &str, marks: &[Mark], voice: &Voice) -> (u32, Vec<i16>, Vec<(u32, usize)>) {
    let spoken = engine.speak(text, marks, voice, &Stopped::never());
    let (mut sound, mut told) = (Vec::new(), Vec::new());
    for m in spoken.samples {
        match m {
            Made::Sample(s) => sound.push(s),
            Made::Mark(m) => told.push((m, sound.len())),
        }
    }
    (spoken.rate, sound, told)
}

#[test]
fn the_voices_are_read_as_the_program_tells_them() {
    let presets = parsed(
        "65536 1 0 50 65 30 0 0 50 92\n65536 2 1 50 81 30 0 50 50 100\nnonsense\n7 1 0 0 0 0 0 0 0 0\n65536 9 0 0 0 0 0 0 0 0\n196609 1 0 1\n",
    );
    assert_eq!(presets.languages().map(|l| l.tag).collect::<Vec<_>>(), ["en-US"]);
    assert_eq!(presets.0[0].1[1], [1, 50, 81, 30, 0, 50, 50, 100]);
}

#[test]
fn the_user_s_dictionaries_are_found_by_name_whatever_its_case() {
    let folder = std::env::temp_dir().join(format!("auri-eloquence-{}", std::process::id()));
    std::fs::create_dir_all(folder.join("enuabbr.dic")).unwrap();
    for name in ["ENUMain.dic", "enuroot.dic", "deumain.dic", "enumain.txt"] {
        std::fs::write(folder.join(name), "a\tb\n").unwrap();
    }
    let found = dictionaries(Some(&folder), &languages::LANGUAGES[0]);
    let names: Vec<(u32, String)> = found.iter().map(|(v, p, ..)| (*v, p.file_name().unwrap().to_string_lossy().into_owned())).collect();
    std::fs::remove_dir_all(&folder).unwrap();
    assert_eq!(names, [(0, "ENUMain.dic".to_string()), (1, "enuroot.dic".to_string())]);
    assert!(dictionaries(Some(&folder), &languages::LANGUAGES[0]).is_empty() && dictionaries(None, &languages::LANGUAGES[0]).is_empty());
}

#[test]
fn eloquence_speaks_into_memory_and_tells_where_the_marks_are() {
    let Some((engine, presets)) = eloquence(None) else { return };
    let normal = voice(&presets, "en-US", &SpeechSettings::default());
    let text = "one two three four five six seven eight";
    let (rate, sound, told) = made(&engine, text, &[(0, 1), (8, 2), (text.len(), 3)], &normal);
    assert_eq!(rate, 11025);
    assert!(sound.len() > 11025, "{}", sound.len());
    assert_eq!(told.iter().map(|(m, _)| *m).collect::<Vec<_>>(), [1, 2, 3]);
    assert!(told[0].1 < sound.len() / 10 && (sound.len() / 10..sound.len() / 2).contains(&told[1].1), "{told:?} of {}", sound.len());
    // The next message is spoken by the program that waited for it, the same.
    let (_, again, _) = made(&engine, text, &[(0, 1), (8, 2), (text.len(), 3)], &normal);
    assert!(again == sound, "{} against {}", again.len(), sound.len());
    // Let go early, it is stopped and waited for; the one after it is spoken.
    let mut cut = engine.speak(&text.repeat(200), &[], &normal, &Stopped::never()).samples;
    assert_eq!(cut.by_ref().take(100).count(), 100);
    drop(cut);
    assert_eq!(made(&engine, text, &[], &normal).1.len(), sound.len());
    assert!(made(&engine, "", &[], &normal).1.len() < 2000, "nothing to say");
}

#[test]
fn the_settings_change_what_eloquence_makes() {
    let Some((engine, presets)) = eloquence(None) else { return };
    let text = "Dr. Smith lives here";
    let of = |s: SpeechSettings, text: &str| {
        let (rate, sound, _) = made(&engine, text, &[], &voice(&presets, "en-US", &s));
        (rate, sound)
    };
    let own = |eloquence: EloquenceSettings| SpeechSettings { eloquence, ..Default::default() };
    let normal = of(SpeechSettings::default(), text).1;
    let fast = of(SpeechSettings { rate: Some(50), ..Default::default() }, text).1;
    assert!(fast.len() * 2 < normal.len(), "{} against {}", fast.len(), normal.len());
    let quiet = of(SpeechSettings { volume: Some(-100), ..Default::default() }, text).1;
    assert!(quiet.iter().all(|s| s.unsigned_abs() < 50));
    for changed in [
        EloquenceSettings { head_size: 80, ..Default::default() },
        EloquenceSettings { roughness: 80, ..Default::default() },
        EloquenceSettings { breathiness: 80, ..Default::default() },
        EloquenceSettings { abbreviations: true, ..Default::default() },
    ] {
        assert!(of(own(changed.clone()), text).1 != normal, "{changed:?}");
    }
    let long = "When the old man who lived by the sea came home his dog ran out to meet him and barked until he sat down";
    let phrases = |on: bool| of(own(EloquenceSettings { phrase_prediction: on, ..Default::default() }), long).1;
    assert!(phrases(true) != phrases(false));
    // The pause at the end of a text, by what it ends in.
    let pause = |shorten: ShortenPauses, text: &str| of(own(EloquenceSettings { shorten_pauses: shorten, ..Default::default() }), text).1.len();
    assert!(pause(ShortenPauses::Never, "Save") > pause(ShortenPauses::AtEnd, "Save") + 2000);
    assert!(pause(ShortenPauses::AtEnd, "Save.") > pause(ShortenPauses::Always, "Save.") + 2000);
    // The rates of the sound: as long at each, in their own samples.
    for hertz in [8000u32, 16000, 22050, 32000, 44100, 48000] {
        let (rate, sound) = of(own(EloquenceSettings { sample_rate: hertz, ..Default::default() }), text);
        assert_eq!(rate, hertz);
        let (seconds, wanted) = (sound.len() as f64 / f64::from(hertz), normal.len() as f64 / 11025.0);
        assert!((seconds - wanted).abs() < 0.05, "{hertz}: {seconds} against {wanted}");
    }
    // Above Eloquence's own rate the sound is 96 of its samples late, and its end is there all the same.
    let twice = of(own(EloquenceSettings { sample_rate: 22050, ..Default::default() }), text).1;
    let end = normal.len() - 2000..normal.len();
    let (sound, difference) = end.fold((0i64, 0i64), |(sound, difference), i| {
        let (once, twice) = (i64::from(normal[i]), i64::from(twice.get(2 * (i + 96)).copied().unwrap_or(0)));
        (sound + once * once, difference + (once - twice) * (once - twice))
    });
    assert!(twice.len() >= 2 * (normal.len() + 96) && difference * 20 < sound, "{difference} of {sound}, {} samples", twice.len());
}

#[test]
fn a_command_in_a_text_is_obeyed_only_where_it_is_allowed() {
    let Some((engine, presets)) = eloquence(None) else { return };
    let of = |tags: bool, text: &str| {
        let s = SpeechSettings { eloquence: EloquenceSettings { voice_tags: tags, ..Default::default() }, ..Default::default() };
        made(&engine, text, &[], &voice(&presets, "en-US", &s)).1
    };
    let text = "`vv0 one two three four";
    assert!(of(false, text).iter().any(|s| s.unsigned_abs() > 1000), "not silenced");
    assert!(of(true, text).iter().all(|s| s.unsigned_abs() < 50), "silenced");
    // Nor does what one message changed last into the next.
    assert!(of(false, "one").iter().any(|s| s.unsigned_abs() > 1000));
}

#[test]
fn every_language_speaks_its_own_letters() {
    let Some((engine, presets)) = eloquence(None) else { return };
    for language in presets.languages() {
        let text = match language.tag {
            "tr-TR" => "Işıkçı, öğüt, ağaç",
            "de-DE" => "Schöne Grüße",
            _ => "Ola señor, ça va",
        };
        let (_, sound, _) = made(&engine, text, &[], &voice(&presets, language.tag, &SpeechSettings::default()));
        assert!(sound.iter().filter(|s| s.unsigned_abs() > 300).count() > 2000, "{}: {} samples", language.name, sound.len());
    }
}

#[test]
fn a_dictionary_of_the_user_s_is_heard_from_the_next_message_on() {
    let folder = std::env::temp_dir().join(format!("auri-eloquence-words-{}", std::process::id()));
    let Some((engine, presets)) = eloquence(Some(folder.clone())) else { return };
    std::fs::create_dir_all(&folder).unwrap();
    let voice = voice(&presets, "en-US", &SpeechSettings::default());
    let before = made(&engine, "Auri", &[], &voice).1;
    // The last line without its end, as many are.
    std::fs::write(folder.join("ENUmain.dic"), "Auri\tinternational").unwrap();
    let after = made(&engine, "Auri", &[], &voice).1;
    let meant = made(&engine, "international", &[], &voice).1;
    std::fs::remove_dir_all(&folder).unwrap();
    assert!(after != before && after == meant, "{} then {}, {}", before.len(), after.len(), meant.len());
}

#[test]
fn turkish_letters_are_read_as_they_are() {
    let Some((engine, presets)) = eloquence(None) else { return };
    let voice = voice(&presets, "tr-TR", &SpeechSettings::default());
    let of = |text: &str| made(&engine, text, &[], &voice).1;
    for (with, without) in [("çam", "cam"), ("ağız", "agiz"), ("kış", "kis"), ("öl", "ol"), ("üç", "uc"), ("ılık", "ilik")] {
        assert!(of(with) != of(without), "{with} as {without}");
    }
    assert!(of("ğ") == of("yumuşak ge"), "a letter by its name");
    assert!(of("3. sınıf") == of("üçüncü sınıf"), "a number in words");
    // A mark between two words is where the second begins, and changes neither.
    let (_, sound, told) = made(&engine, "elma armut", &[(5, 1)], &voice);
    assert!((sound.len() / 4..sound.len() * 3 / 4).contains(&told[0].1), "{told:?} of {}", sound.len());
}

/// Eloquence, played by a shell script that tells what it was handed by `$told`.
fn played(folder: &Path, script: &str) -> Engine {
    let program = folder.join("program");
    let sound = r"printf 'R\021\053\0\0A\001\0\0\0\001\0'";
    let text = format!("#!/bin/sh\ntold=$(tr -d '\\000')\nsound() {{ {sound}; }}\n{script}\n");
    // Written by another process: a program another test starts meanwhile would hold a file written here open, and it could not be run.
    let written = Command::new("sh").args(["-c", "printf %s \"$1\" > \"$0\" && chmod 755 \"$0\""]).arg(&program).arg(text).status().unwrap();
    assert!(written.success());
    Engine { program, data: "/dev/null".into(), folder: Some(folder.into()), next: Mutex::default(), left_out: Mutex::default(), health: Arc::default() }
}

#[test]
fn dictionaries_nothing_can_be_spoken_with_are_left_out_until_they_change() {
    let folder = std::env::temp_dir().join(format!("auri-eloquence-broken-{}", std::process::id()));
    std::fs::create_dir_all(&folder).unwrap();
    std::fs::write(folder.join("enumain.dic"), "a\tb\n").unwrap();
    // It crashes with a dictionary, and with a text there is.
    let engine = played(&folder, "echo x >> \"$0.runs\"\ncase \"$told\" in *main.dic*|*crash*) kill -KILL $$ ;; esac\nsound");
    let normal = scale::voice(&Presets::default(), &languages::LANGUAGES[0], 1, &SpeechSettings::default(), 0);
    let runs = || std::fs::read_to_string(folder.join("program.runs")).unwrap_or_default().lines().count();
    assert_eq!(made(&engine, "one", &[], &normal).1, [1], "spoken without it");
    assert_eq!(runs(), 2);
    assert_eq!(made(&engine, "two", &[], &normal).1, [1]);
    assert_eq!(runs(), 3, "not tried again");
    assert_eq!(engine.health.failures(), 0);
    // Another text of the dictionary: it is tried again.
    std::fs::write(folder.join("enumain.dic"), "a\tcd\n").unwrap();
    assert_eq!(made(&engine, "three", &[], &normal).1, [1]);
    assert_eq!(runs(), 5);
    for _ in 0..3 {
        assert!(made(&engine, "crash", &[], &normal).1.is_empty());
    }
    assert!(engine.health.broken(), "another synthesizer has to speak");
    drop(engine);
    std::fs::remove_dir_all(&folder).unwrap();
}

#[test]
fn what_the_engine_fails_at_ends_no_message() {
    let Some((engine, presets)) = eloquence(None) else { return };
    // The rules of the language give these up or break at them, and with them all that comes after.
    let texts = [
        ("es-ES", "El H²i es"),
        ("en-US", "one g'@aj two"),
        ("en-GB", "of uncospm or"),
        ("de-DE", "eins g'@aj zwei"),
        ("fr-CA", "le 1/5/76 est"),
        ("it-IT", "vale 1$0760 e"),
    ];
    for (tag, text) in texts {
        let voice = voice(&presets, tag, &SpeechSettings::default());
        let (before, after) = ("One two three. ", ". And that is the end of it.");
        let whole = format!("{before}{text}{after}");
        let marks = [(0, 1), (before.len(), 2), (before.len() + text.len() + 1, 3), (whole.len(), 4)];
        let (_, sound, told) = made(&engine, &whole, &marks, &voice);
        assert_eq!(engine.health.failures(), 0, "{tag}: {text}");
        assert_eq!(told.iter().map(|(mark, _)| *mark).collect::<Vec<_>>(), [1, 2, 3, 4], "{tag}: each mark once");
        assert!(told[2].1 > told[1].1 + 2000, "{tag}: {text} is spoken: {told:?}");
        assert!(sound.len() > told[2].1 + 8000, "{tag}: and what is after it: {told:?} of {}", sound.len());
    }
}

#[test]
fn a_bar_after_a_backslash_hides_nothing() {
    let Some((engine, presets)) = eloquence(None) else { return };
    let voice = voice(&presets, "en-US", &SpeechSettings::default());
    let long = "and all that comes after it, which is much longer";
    let bar = made(&engine, &format!("a|b {long}"), &[], &voice).1.len();
    for text in ["a\\|b", "a\\\\|b", "a\\\nb"] {
        let spoken = made(&engine, &format!("{text} {long}"), &[], &voice).1.len();
        assert!(spoken > bar * 3 / 4, "{text}: {spoken} against {bar}");
    }
}
