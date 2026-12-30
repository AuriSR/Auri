//! The exit dialog: what it offers, and what it asks of Auri.

use super::*;
use auri_protocol::{SettingInfo, Updates};

fn description(asks: bool, pending: Option<&str>) -> ConfigDescription {
    ConfigDescription {
        settings: vec![SettingInfo { key: ASKS.into(), value: json!(asks), ..Default::default() }],
        updates: Some(Updates { pending: pending.map(String::from) }),
        ..Default::default()
    }
}

fn shown() -> Rc<Win> {
    OPEN.with_borrow(Clone::clone).expect("the dialog is open")
}

fn commands(asked: &std::sync::mpsc::Receiver<crate::link::Job>) -> Vec<String> {
    let calls = crate::testing::calls(asked);
    calls.into_iter().filter(|(method, _)| method == "command.run").map(|(_, with)| with["id"].as_str().unwrap_or_default().to_string()).collect()
}

#[test]
fn the_dialog_offers_what_nvdas_does_and_exit_is_chosen() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let offers = |pending: Option<&str>| {
            open(&ctx, &description(true, pending));
            assert_eq!(crate::testing::calls(&asked)[0].0, "interface.exit-shown", "Auri is told that it can wait for the answer");
            let win = shown();
            assert_eq!(win.window.title().as_deref(), Some("Exit Auri"));
            assert_eq!(win.chooser.selected(), 0);
            let labels: Vec<String> = win.actions.iter().map(|a| a.label(&ctx)).collect();
            assert_eq!(win.key(gdk::Key::Escape, gdk::ModifierType::empty()), glib::Propagation::Stop);
            assert!(OPEN.with_borrow(Option::is_none));
            labels
        };
        assert_eq!(offers(None), ["Exit", "Restart", "Restart in debug mode"]);
        assert_eq!(offers(Some("9.9.9")), ["Exit", "Restart", "Restart in debug mode", "Install pending update"]);
        assert!(commands(&asked).is_empty(), "Escape changes nothing");
    });
}

#[test]
fn enter_does_what_is_chosen_and_the_dialog_stays_until_auri_ends() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx, &description(true, Some("9.9.9")));
        let enter = || shown().key(gdk::Key::Return, gdk::ModifierType::empty());
        shown().chooser.set_selected(1);
        enter();
        assert_eq!(commands(&asked), ["auri.restart"]);
        shown().chooser.set_selected(2);
        enter();
        assert_eq!(commands(&asked), ["auri.restart-debug"]);
        // Asked for again, it is the same one.
        let before = shown().window.clone();
        open(&ctx, &description(true, None));
        assert_eq!(shown().window, before);
        shown().chooser.set_selected(0);
        enter();
        assert_eq!(commands(&asked), ["auri.quit"]);
        // The window of the update takes the place of this one.
        shown().chooser.set_selected(3);
        enter();
        assert_eq!(crate::testing::calls(&asked)[0].0, "config.describe");
        assert!(OPEN.with_borrow(Option::is_none));
    });
}

#[test]
fn when_auri_refuses_that_is_shown_and_the_dialog_stays() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        for chosen in [0, 1, 2] {
            open(&ctx, &description(true, None));
            crate::testing::calls(&asked);
            shown().chooser.set_selected(chosen);
            shown().act();
            asked.try_recv().expect("Auri is asked").answer(Err(Failure::Refused("no room for this now".into())));
            let told = dialogs::pending().expect("the refusal is shown");
            assert_eq!(told.transient_for().as_ref(), Some(&shown().window));
            told.close();
            close();
        }
    });
}

#[test]
fn a_closed_exit_dialog_leaves_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        for by_its_frame in [false, true] {
            open(&ctx, &description(true, None));
            let window = shown().window.clone();
            let widgets = crate::testing::everything_in(&window);
            if by_its_frame {
                window.close();
            } else {
                close();
            }
            drop(window);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
        }
    });
}

#[test]
fn exit_in_the_menu_asks_unless_the_setting_is_off_or_auri_is_in_secure_mode() {
    assert!(asks(&description(true, None)));
    assert!(!asks(&description(false, None)));
    assert!(!asks(&ConfigDescription { secure: true, ..description(true, None) }));
    assert!(!asks(&ConfigDescription::default()));
}
