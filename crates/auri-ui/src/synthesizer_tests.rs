//! The Select Synthesizer dialog: what it asks, what it sends, and what it does with the answer.

use super::*;
use auri_protocol::{ChoiceList, ConfigSetResult, Labelled};

fn named(id: &str, label: &str) -> Labelled {
    Labelled { id: id.into(), label: label.into() }
}

fn description() -> ConfigDescription {
    let setting = |key: &str, kind: &str, value: Value| SettingInfo {
        key: key.into(),
        category: CATEGORY.into(),
        kind: kind.into(),
        value,
        label: key.into(),
        ..SettingInfo::default()
    };
    ConfigDescription {
        settings: vec![
            setting("speech.rate", "integer", json!(0)),
            SettingInfo {
                choices: vec![named("none", "No ducking"), named("always", "Always duck")],
                ..setting("speech.audio_ducking", "choice", json!("none"))
            },
            SettingInfo { dynamic: true, ..setting("speech.output_device", "name", Value::Null) },
            SettingInfo {
                dynamic: true,
                depends_on: vec![KEY.into()],
                requires: vec![(KEY.into(), json!("speech_dispatcher"))],
                ..setting("speech.module", "name", json!("espeak-ng"))
            },
            SettingInfo {
                choices: vec![named("speech_dispatcher", "Speech Dispatcher"), named("espeak", "eSpeak NG")],
                ..setting(KEY, "choice", json!("speech_dispatcher"))
            },
        ],
        categories: vec![named(CATEGORY, "Speech")],
        language: "en".into(),
        ..Default::default()
    }
}

/// Every request the dialog made to change something, each answered with `answer`.
fn chosen(asked: &std::sync::mpsc::Receiver<crate::link::Job>, answer: Value) -> Vec<Value> {
    let mut sent = Vec::new();
    while let Ok(job) = asked.try_recv() {
        if job.method() == "synthesizer.choose" {
            sent.push(job.params()["values"].clone());
            job.answer(Ok(answer.clone()));
        } else {
            job.answer(Ok(json!(ChoiceList {
                choices: vec![named("", "Default"), named("espeak-ng", "espeak-ng"), named("usb", "USB Audio")],
                more: false
            })));
        }
    }
    sent
}

fn answer(loaded: bool, applied: bool) -> Value {
    json!(SynthesizerChosen { loaded, done: ConfigSetResult { applied, saved: applied, problems: Vec::new() } })
}

#[test]
fn the_dialog_asks_what_nvdas_did_changes_the_synthesizer_at_once_and_stays_when_it_cannot_be_loaded() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx, &description(), None);
        let win = ctx.synthesizer.borrow().clone().expect("the dialog is open");
        assert_eq!(win.window.title().as_deref(), Some("Select Synthesizer"));
        assert!(chosen(&asked, Value::Null).is_empty());
        assert_eq!(win.controls.iter().map(|c| c.key.as_str()).collect::<Vec<_>>(), ASKED);
        let of = |key: &str| {
            win.controls.iter().find(|c| c.key == key).map(|c| c.focus.clone().downcast::<gtk::DropDown>().expect("a drop-down")).expect(key)
        };
        let focus = gtk::prelude::GtkWindowExt::focus(&win.window).expect("a focus");
        assert!(focus == of(KEY) || focus.is_ancestor(&of(KEY)), "the synthesizers have the focus: {focus:?}");
        // The output module is Speech Dispatcher's alone.
        let row = of("speech.module").parent().expect("its row");
        assert!(row.is_visible());
        of(KEY).set_selected(1);
        assert!(!row.is_visible());
        of("speech.output_device").set_selected(2);
        // It cannot be loaded: said, and the dialog stays for another choice.
        win.choose();
        win.choose();
        assert_eq!(chosen(&asked, answer(false, true)), [json!({"speech.synthesizer": "espeak", "speech.output_device": "usb"})], "sent once");
        let told = dialogs::pending().expect("a message");
        assert_eq!((told.title().as_deref(), told.transient_for()), (Some("Synthesizer Error"), Some(win.window.clone())));
        let said: Vec<String> = crate::testing::everything_in(&told)
            .iter()
            .filter_map(|(_, w)| Some(w.upgrade()?.downcast::<gtk::Label>().ok()?.label().to_string()))
            .collect();
        assert!(said.contains(&"Could not load the eSpeak NG synthesizer.".to_string()), "{said:?}");
        told.close();
        assert!(ctx.synthesizer.borrow().is_some());
        // It can: the dialog is gone. The one that speaks already is loaded again, as NVDA does.
        of(KEY).set_selected(0);
        of("speech.output_device").set_selected(0);
        win.choose();
        let (widgets, window) = (crate::testing::everything_in(&win.window), win.window.downgrade());
        drop((win, row, focus, told));
        assert_eq!(chosen(&asked, answer(true, true)), [json!({"speech.synthesizer": "speech_dispatcher"})]);
        assert!(ctx.synthesizer.borrow().is_none());
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what the closed dialog left");
        assert!(window.upgrade().is_none());
    });
}

#[test]
fn escape_closes_it_and_changes_nothing_and_enter_is_ok() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        ctx.language.set(auri_i18n::Language::Turkish);
        open(&ctx, &description(), None);
        let win = ctx.synthesizer.borrow().clone().expect("open");
        assert_eq!(win.window.title().as_deref(), Some("Sentezleyici seçin"));
        // Asked for again: the same dialog.
        open(&ctx, &description(), None);
        assert!(Rc::ptr_eq(&win, ctx.synthesizer.borrow().as_ref().expect("open")));
        assert!(chosen(&asked, Value::Null).is_empty());
        assert_eq!(win.key(gdk::Key::Return, gdk::ModifierType::empty()), glib::Propagation::Stop);
        assert_eq!(asked.try_recv().map(|job| job.method()), Ok("synthesizer.choose"));
        assert_eq!(win.key(gdk::Key::Escape, gdk::ModifierType::empty()), glib::Propagation::Stop);
        assert!(ctx.synthesizer.borrow().is_none());
    });
}
