//! The settings window: its title, its groups, what a closed one leaves, and what another synthesizer changes in it.

use super::*;
use serde_json::json;

pub(crate) fn labelled(id: &str) -> Labelled {
    Labelled { id: id.into(), label: id.into() }
}

pub(crate) fn setting(key: &str, kind: &str, value: serde_json::Value) -> SettingInfo {
    let category = key.split('.').next().unwrap_or_default().to_string();
    SettingInfo { key: key.into(), category, kind: kind.into(), value, label: key.into(), ..SettingInfo::default() }
}

/// Settings of every kind, with what one requires of another and choices that depend on another.
pub(crate) fn description() -> ConfigDescription {
    let choice = |key: &str, ids: &[&str], value: &str| SettingInfo {
        choices: ids.iter().map(|i| labelled(i)).collect(),
        ..setting(key, "choice", json!(value))
    };
    let settings = vec![
        choice("general.language", &["en", "tr"], "en"),
        // As Auri describes them: the synthesizers and their voices are listed on request.
        SettingInfo { dynamic: true, ..setting("speech.module", "name", json!("espeak-ng")) },
        SettingInfo { depends_on: vec!["speech.module".into()], dynamic: true, ..setting("speech.voice", "name", json!("")) },
        SettingInfo { min: Some(-100), max: Some(100), ..setting("speech.rate", "integer", json!(0)) },
        SettingInfo { choices: vec![labelled("insert"), labelled("capslock")], ..setting("keyboard.auri_keys", "choices", json!(["insert"])) },
        setting("remote.enabled", "bool", json!(true)),
        SettingInfo { requires: vec![("remote.enabled".into(), json!(true))], ..choice("remote.server", &["existing", "local"], "existing") },
        SettingInfo { requires: vec![("remote.server".into(), json!("existing"))], ..setting("remote.host", "word", json!("")) },
        SettingInfo { requires: vec![("remote.enabled".into(), json!(true))], ..setting("remote.mute", "bool", json!(false)) },
    ];
    ConfigDescription {
        settings,
        categories: ["general", "speech", "keyboard", "remote"].iter().map(|c| labelled(c)).collect(),
        language: "en".into(),
        version: String::new(),
        ..Default::default()
    }
}

#[test]
fn the_title_names_the_profile_edited_and_auri_says_when_another_category_changes_it() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let with_profile =
            || ConfigDescription { profile: Some("Gedit".into()), base_only_categories: vec!["general".into(), "remote".into()], ..description() };
        open_at(&ctx, with_profile(), None);
        let win = ctx.settings.borrow().clone().expect("the window is open");
        // General is the whole of Auri's: the normal configuration's. Nothing is said when the window opens.
        assert_eq!(win.window.title().as_deref(), Some("Auri Settings: general (normal configuration)"));
        assert!(asked.try_recv().is_err());
        let said = |asked: &std::sync::mpsc::Receiver<crate::link::Job>| -> Vec<Value> {
            std::iter::from_fn(|| asked.try_recv().ok()).filter(|j| j.method() == "profiles.say-editing").map(|j| j.params().clone()).collect()
        };
        win.list.select_row(win.list.row_at_index(1).as_ref());
        assert_eq!(win.window.title().as_deref(), Some("Auri Settings: speech (Gedit)"));
        assert_eq!(said(&asked), [json!({"profile": "Gedit"})]);
        // The same profile: nothing is said.
        win.list.select_row(win.list.row_at_index(2).as_ref());
        assert_eq!(win.window.title().as_deref(), Some("Auri Settings: keyboard (Gedit)"));
        assert!(said(&asked).is_empty());
        win.list.select_row(win.list.row_at_index(3).as_ref());
        assert_eq!(said(&asked), [json!({"profile": null})], "the normal configuration's words are Auri's to say");
        close(&ctx);
        // In Turkish, and with no profile at all.
        ctx.language.set(auri_i18n::Language::Turkish);
        open_at(&ctx, description(), Some("speech"));
        let win = ctx.settings.borrow().clone().expect("open");
        assert_eq!(win.window.title().as_deref(), Some("Auri Ayarları: speech (normal konfigürasyon)"));
        win.list.select_row(win.list.row_at_index(0).as_ref());
        assert!(said(&asked).is_empty(), "the normal configuration everywhere: nothing to say");
        close(&ctx);
        crate::testing::answer_all(&asked, |_| Value::Null);
    });
}

#[test]
fn a_profile_the_profiles_dialog_made_the_one_edited_is_named_at_the_next_category() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open_at(&ctx, ConfigDescription { base_only_categories: vec!["general".into(), "remote".into()], ..description() }, Some("speech"));
        let win = ctx.settings.borrow().clone().expect("the window is open");
        assert_eq!(win.window.title().as_deref(), Some("Auri Settings: speech (normal configuration)"));
        follow_profile(&ctx);
        let job = std::iter::from_fn(|| asked.try_recv().ok()).find(|j| j.method() == "config.describe");
        let job = job.expect("Auri is asked which profile is edited");
        job.answer(Ok(serde_json::to_value(ConfigDescription { profile: Some("Work".into()), ..description() }).unwrap()));
        assert_eq!(win.window.title().as_deref(), Some("Auri Settings: speech (normal configuration)"), "as NVDA's, until the category changes");
        win.list.select_row(win.list.row_at_index(2).as_ref());
        assert_eq!(win.window.title().as_deref(), Some("Auri Settings: keyboard (Work)"));
        let jobs = std::iter::from_fn(|| asked.try_recv().ok());
        let said: Vec<Value> = jobs.filter(|j| j.method() == "profiles.say-editing").map(|j| j.params().clone()).collect();
        assert_eq!(said, [json!({"profile": "Work"})]);
        close(&ctx);
    });
}

#[test]
fn a_closed_settings_window_leaves_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let (ctx, asked) = (ctx, _asked);
        open_at(&ctx, description(), None);
        let win = ctx.settings.borrow().clone().expect("the window is open");
        // Every category made, so that every kind of control and what ties them is there.
        for i in 0..4 {
            win.list.select_row(win.list.row_at_index(i).as_ref());
        }
        // Auri answers what the window asked (the voices of a synthesizer, the trusted servers).
        crate::testing::answer_all(&asked, |method| match method {
            "config.choices" => {
                serde_json::to_value(auri_protocol::ChoiceList { choices: vec![labelled("default"), labelled("Alex")], ..Default::default() })
                    .unwrap()
            }
            "remote.describe" => serde_json::to_value(auri_protocol::RemoteDescription::default()).unwrap(),
            _ => serde_json::Value::Null,
        });
        // A change of the synthesizer lists its voices anew, and a requirement greys out what needs it.
        let module = win.controls.borrow().iter().find(|c| c.key == "speech.module").map(|c| c.focus.clone()).expect("the synthesizer");
        module.downcast::<gtk::DropDown>().expect("a drop-down").set_selected(1);
        let enabled = win.controls.borrow().iter().find(|c| c.key == "remote.enabled").map(|c| c.focus.clone()).expect("Remote Access");
        enabled.downcast::<gtk::CheckButton>().expect("a check box").set_active(false);
        crate::testing::answer_all(&asked, |_| serde_json::to_value(auri_protocol::ChoiceList::default()).unwrap());
        let widgets = crate::testing::everything_in(&win.window);
        let weak = Rc::downgrade(&win);
        drop(win);
        close(&ctx);
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed settings window left");
        assert!(weak.upgrade().is_none());
    });
}

#[test]
fn the_settings_of_a_group_are_in_a_frame_of_its_name_and_a_former_category_opens_where_its_settings_are() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let mut d = description();
        for key in ["mouse.tracking", "mouse.report_shape"] {
            d.settings.push(SettingInfo { category: "keyboard".into(), group: "Mouse".into(), ..setting(key, "bool", json!(true)) });
        }
        // "mouse" was a category once: its settings are in Keyboard now.
        open_at(&ctx, d, Some("mouse"));
        let win = ctx.settings.borrow().clone().expect("the window is open");
        assert_eq!(win.shown.get(), 2, "the keyboard category");
        let frames: Vec<gtk::Frame> =
            crate::testing::everything_in(&win.window).iter().filter_map(|(_, w)| w.upgrade()?.downcast::<gtk::Frame>().ok()).collect();
        assert_eq!(frames.iter().map(|f| f.label().unwrap_or_default().to_string()).collect::<Vec<_>>(), ["Mouse"], "one frame for both");
        let inside = frames[0].child().expect("the settings of the group");
        let mouse = win.controls.borrow().iter().filter(|c| c.key.starts_with("mouse.")).map(|c| c.focus.clone()).collect::<Vec<_>>();
        assert_eq!(mouse.len(), 2);
        assert!(mouse.iter().all(|w| w.is_ancestor(&inside)), "both are in the frame");
        let layout = win.controls.borrow().iter().find(|c| c.key == "keyboard.auri_keys").map(|c| c.focus.clone()).expect("a setting of no group");
        assert!(!layout.is_ancestor(&inside));
        drop(win);
        close(&ctx);
    });
}

/// The speech settings as Auri describes them while `synthesizer` speaks at `rate`.
fn speaking(synthesizer: &str, rate: i64) -> ConfigDescription {
    let named = |id: &str, label: &str| Labelled { id: id.into(), label: label.into() };
    let mut d = description();
    d.settings.retain(|s| s.key != "speech.rate" && s.key != "speech.voice");
    d.settings.extend([
        SettingInfo {
            choices: vec![named("speech_dispatcher", "Speech Dispatcher"), named("espeak", "eSpeak NG")],
            label: "Synthesizer".into(),
            ..setting("speech.synthesizer", "choice", json!(synthesizer))
        },
        SettingInfo { depends_on: vec!["speech.synthesizer".into()], dynamic: true, ..setting("speech.voice", "name", Value::Null) },
        SettingInfo { min: Some(-100), max: Some(100), ..setting("speech.rate", "integer", json!(rate)) },
        SettingInfo { min: Some(0), max: Some(100), ..setting("speech.other", "integer", json!(5)) },
    ]);
    d
}

#[test]
fn the_synthesizer_is_read_beside_a_button_that_changes_it_and_its_settings_follow_without_losing_a_change() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open_at(&ctx, speaking("espeak", 30), Some("speech"));
        let win = ctx.settings.borrow().clone().expect("the window is open");
        let of = |key: &str| win.controls.borrow().iter().find(|c| c.key == key).map(|c| (c.focus.clone(), (c.read)(), c.changed())).expect("shown");
        let shown = of("speech.synthesizer").0.downcast::<gtk::Entry>().expect("its name, to be read");
        assert!((shown.text() == "eSpeak NG") && !shown.is_editable());
        let change = shown.next_sibling().and_downcast::<gtk::Button>().expect("a button beside it");
        assert_eq!(change.label().as_deref(), Some("Change..."));
        // Changed, and not applied yet.
        of("speech.other").0.downcast::<gtk::SpinButton>().expect("a number").set_value(9.0);
        gtk::prelude::GtkWindowExt::set_focus(&win.window, Some(&change));
        crate::testing::answer_all(&asked, |_| Value::Null);
        // The button opens the dialog over the window, from what Auri says now.
        change.emit_clicked();
        crate::testing::answer_all(&asked, |method| if method == "config.describe" { json!(speaking("espeak", 30)) } else { Value::Null });
        let dialog = ctx.synthesizer.borrow().as_ref().map(|d| d.window().clone()).expect("the dialog is open");
        assert_eq!((dialog.title().as_deref(), dialog.transient_for()), (Some("Select Synthesizer"), Some(win.window.clone())));
        // Another synthesizer was chosen: its own rate is shown, what was changed still is, the button has the focus.
        synthesizer_chosen(&ctx, || {});
        crate::testing::answer_all(
            &asked,
            |method| if method == "config.describe" { json!(speaking("speech_dispatcher", -10)) } else { Value::Null },
        );
        assert_eq!((of("speech.rate").1, of("speech.rate").2), (json!(-10), None));
        assert_eq!((of("speech.other").1, of("speech.other").2), (json!(9), Some(json!(9))));
        let shown = of("speech.synthesizer").0.downcast::<gtk::Entry>().expect("its name");
        assert_eq!(shown.text(), "Speech Dispatcher");
        assert_eq!(gtk::prelude::GtkWindowExt::focus(&win.window), shown.next_sibling());
        assert_eq!(win.stack.visible_child_name().as_deref(), Some("speech"));
        dialog.close();
        drop(win);
        close(&ctx);
    });
}
