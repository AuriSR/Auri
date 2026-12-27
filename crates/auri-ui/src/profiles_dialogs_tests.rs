//! The tests of the dialogs of the Configuration Profiles dialog: New
//! Profile, Rename Profile and Profile Triggers, and what each asks of Auri.

use super::tests::{all, answer, described, no_key, press, rows, said, window};
use super::*;
use auri_protocol::TriggerInfo;
use gtk::gdk;

#[test]
fn f2_renames_and_an_empty_name_asks_again_with_the_old_one() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        assert_eq!(win.list_key(gdk::Key::F2, no_key()), glib::Propagation::Stop);
        let dialog = window(&ctx, "Rename Profile").expect("NVDA's dialog");
        let field = all::<gtk::Entry>(&dialog).remove(0);
        assert_eq!(field.text(), "Gedit");
        field.set_text("");
        press(&dialog, "OK");
        let error = window(&ctx, "Error").expect("an empty name is none");
        assert_eq!(said(&error), "A profile cannot have an empty name.");
        press(&error, "OK");
        let dialog = window(&ctx, "Rename Profile").expect("again");
        let field = all::<gtk::Entry>(&dialog).remove(0);
        assert_eq!(field.text(), "Gedit", "with the old name");
        field.set_text("Text editor");
        press(&dialog, "OK");
        assert_eq!(answer(&asked, "profiles.rename", json!({"name": "Text editor"})), json!({"name": "Gedit", "new_name": "Text editor"}));
        assert_eq!(rows(&win.list)[1], "Text editor (editing, triggered)");
        assert_eq!(win.chosen(), 1);
        // A name that is taken: NVDA's error.
        win.choose(2);
        win.rename_chosen();
        let dialog = window(&ctx, "Rename Profile").unwrap();
        all::<gtk::Entry>(&dialog).remove(0).set_text("Text editor");
        press(&dialog, "OK");
        answer(&asked, "profiles.rename", json!({"problem": "exists"}));
        assert_eq!(said(&window(&ctx, "Error").unwrap()), "That profile already exists. Please choose a different name.");
        assert_eq!(rows(&win.list)[2], "Work");
        window(&ctx, "Error").unwrap().close();
        win.close(false);
    });
}

/// The New Profile dialog opened from `win`, with its field and its radio buttons.
fn new_dialog(ctx: &Ctx, win: &Rc<Win>) -> (gtk::Window, gtk::Entry, Vec<gtk::CheckButton>) {
    press(&win.window, "New");
    let dialog = window(ctx, "New Profile").expect("NVDA's dialog");
    let field = all::<gtk::Entry>(&dialog).remove(0);
    let radios = all::<gtk::CheckButton>(&dialog);
    (dialog, field, radios)
}

#[test]
fn a_new_profile_is_named_by_what_it_is_for_until_the_user_names_it() {
    crate::testing::with_toolkit(|| {
        let (ctx, _asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let (dialog, field, radios) = new_dialog(&ctx, &win);
        let labels: Vec<String> = radios.iter().filter_map(|r| r.label()).map(|l| l.to_string()).collect();
        assert_eq!(labels, ["Manual activation", "Current application (gedit)", "Say all"]);
        assert!(radios[0].is_active() && field.text().is_empty());
        radios[2].set_active(true);
        assert_eq!(field.text(), "Say all");
        radios[1].set_active(true);
        assert_eq!(field.text(), "gedit");
        radios[0].set_active(true);
        assert_eq!(field.text(), "", "manual activation guesses no name");
        field.set_text("Mine");
        radios[2].set_active(true);
        assert_eq!(field.text(), "Mine", "the user's own name stays");
        dialog.destroy();
        // Without an application Auri knows, there is no choice for it.
        win.described.borrow_mut().application = None;
        let (dialog, _, radios) = new_dialog(&ctx, &win);
        assert_eq!(radios.len(), 2);
        dialog.destroy();
        win.close(false);
    });
}

#[test]
fn new_warns_of_a_trigger_taken_refuses_an_empty_name_and_closes_both_for_an_application() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let (dialog, field, radios) = new_dialog(&ctx, &win);
        press(&dialog, "OK");
        assert_eq!(said(&window(&ctx, "Error").expect("an empty name")), "You must choose a name for this profile.");
        press(&window(&ctx, "Error").unwrap(), "OK");
        assert!(asked.try_recv().is_err());
        // gedit's trigger is Gedit's: No goes back to the dialog.
        radios[1].set_active(true);
        press(&dialog, "OK");
        let warning = window(&ctx, "Warning").expect("NVDA's warning");
        assert!(said(&warning).starts_with("This trigger is already associated with another profile."));
        press(&warning, "No");
        assert!(asked.try_recv().is_err() && window(&ctx, "New Profile").is_some());
        press(&dialog, "OK");
        press(&window(&ctx, "Warning").unwrap(), "Yes");
        assert_eq!(answer(&asked, "profiles.create", json!({"name": "gedit"})), json!({"name": "gedit", "trigger": "app:gedit"}));
        assert!(window(&ctx, "New Profile").is_none() && ctx.profiles.borrow().is_none(), "both dialogs closed");
        assert!(asked.try_recv().is_err(), "the check box is not put in force: Auri enabled the triggers");
        drop((field, win));
    });
}

#[test]
fn new_asks_whether_to_activate_a_profile_for_manual_activation_or_say_all() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        // A name taken: NVDA's error, and the dialog stays.
        let (dialog, field, _) = new_dialog(&ctx, &win);
        field.set_text("Work");
        press(&dialog, "OK");
        assert_eq!(answer(&asked, "profiles.create", json!({"problem": "exists"})), json!({"name": "Work", "trigger": null}));
        press(&window(&ctx, "Error").unwrap(), "OK");
        // No: back to the list, the profile chosen, without states.
        field.set_text("Reading");
        press(&dialog, "OK");
        answer(&asked, "profiles.create", json!({"name": "Reading"}));
        let question = window(&ctx, "Manual Activation").expect("NVDA's question");
        assert!(said(&question).ends_with("Do you wish to manually activate it now?"));
        press(&question, "No");
        assert!(window(&ctx, "New Profile").is_none());
        assert_eq!(rows(&win.list).last().map(String::as_str), Some("Reading"));
        assert_eq!(win.chosen(), 3);
        // Yes: activated, and both dialogs close without the check box.
        let (dialog, field, radios) = new_dialog(&ctx, &win);
        radios[2].set_active(true);
        assert_eq!(field.text(), "Say all");
        press(&dialog, "OK");
        assert_eq!(answer(&asked, "profiles.create", json!({"name": "Say all"}))["trigger"], json!("sayAll"));
        press(&window(&ctx, "Manual Activation").unwrap(), "Yes");
        // Neither dialog shows, nor has the focus, while Auri switches the profile.
        let job = asked.try_recv().expect("Auri is asked to activate it");
        assert_eq!((job.method(), job.params()), ("profiles.activate", &json!({"name": "Say all"})));
        assert!(!win.window.is_visible() && window(&ctx, "New Profile").is_some_and(|d| !d.is_visible()));
        job.answer(Ok(json!({})));
        assert!(window(&ctx, "New Profile").is_none() && ctx.profiles.borrow().is_none());
        assert!(asked.try_recv().is_err());
        // Auri cannot: the Profiles dialog is back with NVDA's error, then the new profile chosen in it.
        let win = show(&ctx, described());
        let (dialog, field, _) = new_dialog(&ctx, &win);
        field.set_text("Later");
        press(&dialog, "OK");
        answer(&asked, "profiles.create", json!({"name": "Later"}));
        press(&window(&ctx, "Manual Activation").unwrap(), "Yes");
        answer(&asked, "profiles.activate", json!({"problem": "cannot-activate"}));
        assert!(win.window.is_visible());
        let error = window(&ctx, "Error").expect("NVDA's error");
        assert_eq!(said(&error), "Error activating profile.");
        press(&error, "OK");
        assert!(window(&ctx, "New Profile").is_none() && win.window.is_visible());
        assert_eq!(rows(&win.list).last().map(String::as_str), Some("Later"));
        win.close(false);
        // A file system that refuses: NVDA's error, and the New Profile dialog closes.
        let win = show(&ctx, described());
        let (dialog, field, _) = new_dialog(&ctx, &win);
        field.set_text("Notes");
        press(&dialog, "OK");
        answer(&asked, "profiles.create", json!({"problem": "cannot-create"}));
        let error = window(&ctx, "Error").unwrap();
        assert_eq!(said(&error), "Error creating profile - probably read only file system.");
        press(&error, "OK");
        assert!(window(&ctx, "New Profile").is_none() && ctx.profiles.borrow().is_some());
        win.close(false);
    });
}

#[test]
fn the_triggers_dialog_shows_each_trigger_s_profile_and_close_gives_auri_every_row() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let mut d = described();
        d.triggers.push(TriggerInfo { spec: "app:mousepad".into(), profile: Some("Gone".into()) });
        let win = show(&ctx, d);
        press(&win.window, "Triggers...");
        let dialog = window(&ctx, "Profile Triggers").expect("NVDA's dialog");
        let list = all::<gtk::ListBox>(&dialog).remove(0);
        assert_eq!(rows(&list), ["Current application (gedit)", "Say all", "pluma application", "mousepad application"]);
        let profile = all::<gtk::DropDown>(&dialog).remove(0);
        let choice = |at: u32| profile.model().and_then(|m| m.item(at)).and_downcast::<gtk::StringObject>().map(|s| s.string().to_string());
        assert_eq!((choice(0), choice(1), choice(2)), (Some("(normal configuration)".into()), Some("Gedit".into()), Some("Work".into())));
        assert_eq!(profile.selected(), 1, "gedit's profile");
        list.select_row(list.row_at_index(1).as_ref());
        assert_eq!(profile.selected(), 0, "say all has none");
        profile.set_selected(2);
        list.select_row(list.row_at_index(3).as_ref());
        assert_eq!(profile.selected(), 0, "a profile that is not there is the normal configuration");
        press(&dialog, "Close");
        let sent = answer(&asked, "profiles.set-triggers", json!({}));
        assert_eq!(
            sent,
            json!({"triggers": [
                {"spec": "app:gedit", "profile": "Gedit"},
                {"spec": "sayAll", "profile": "Work"},
                {"spec": "app:pluma", "profile": "Work"},
                {"spec": "app:mousepad"}
            ]})
        );
        assert!(window(&ctx, "Profile Triggers").is_none());
        answer(&asked, "profiles.describe", serde_json::to_value(described()).unwrap());
        // Not saved: NVDA's error, then the dialog closes.
        press(&win.window, "Triggers...");
        window(&ctx, "Profile Triggers").unwrap().close();
        answer(&asked, "profiles.set-triggers", json!({"problem": "cannot-save-triggers"}));
        let error = window(&ctx, "Error").unwrap();
        assert_eq!(said(&error), "Error saving configuration profile triggers - probably read only file system.");
        press(&error, "OK");
        assert!(window(&ctx, "Profile Triggers").is_none());
        win.close(false);
    });
}

/// What `profiles.set-triggers` was sent for `spec`, after Close in the Profile Triggers dialog.
fn sent_for(sent: &Value, spec: &str) -> Value {
    let rows = sent["triggers"].as_array().cloned().unwrap_or_default();
    rows.into_iter().find(|r| r["spec"] == json!(spec)).map(|r| r["profile"].clone()).unwrap_or(Value::Null)
}

#[test]
fn a_renamed_profile_keeps_its_triggers_in_the_triggers_dialog() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        win.rename_chosen();
        let dialog = window(&ctx, "Rename Profile").unwrap();
        all::<gtk::Entry>(&dialog).remove(0).set_text("Editor");
        press(&dialog, "OK");
        answer(&asked, "profiles.rename", json!({"name": "Editor"}));
        press(&win.window, "Triggers...");
        let dialog = window(&ctx, "Profile Triggers").unwrap();
        assert_eq!(all::<gtk::DropDown>(&dialog).remove(0).selected(), 1, "gedit's trigger is the renamed profile's");
        press(&dialog, "Close");
        let sent = answer(&asked, "profiles.set-triggers", json!({}));
        assert_eq!((sent_for(&sent, "app:gedit"), sent_for(&sent, "app:pluma")), (json!("Editor"), json!("Work")));
        win.close(false);
    });
}

#[test]
fn a_new_profile_s_trigger_is_known_to_the_triggers_dialog_and_to_the_next_new_profile() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let (dialog, field, radios) = new_dialog(&ctx, &win);
        radios[2].set_active(true);
        field.set_text("Reading");
        press(&dialog, "OK");
        answer(&asked, "profiles.create", json!({"name": "Reading"}));
        press(&window(&ctx, "Manual Activation").unwrap(), "No");
        // Say all is Reading's now: another new profile for it is warned of.
        let (dialog, _, radios) = new_dialog(&ctx, &win);
        radios[2].set_active(true);
        press(&dialog, "OK");
        let warning = window(&ctx, "Warning").expect("NVDA's warning");
        press(&warning, "No");
        dialog.destroy();
        assert!(asked.try_recv().is_err());
        press(&win.window, "Triggers...");
        let dialog = window(&ctx, "Profile Triggers").unwrap();
        let list = all::<gtk::ListBox>(&dialog).remove(0);
        list.select_row(list.row_at_index(1).as_ref());
        assert_eq!(all::<gtk::DropDown>(&dialog).remove(0).selected(), 3, "say all's profile is the new one, the last");
        press(&dialog, "Close");
        let sent = answer(&asked, "profiles.set-triggers", json!({}));
        assert_eq!(sent_for(&sent, "sayAll"), json!("Reading"));
        win.close(false);
    });
}

#[test]
fn ok_and_close_are_sent_once_while_auri_answers() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let (dialog, field, _) = new_dialog(&ctx, &win);
        field.set_text("Twice");
        press(&dialog, "OK");
        press(&dialog, "OK");
        let job = asked.try_recv().expect("Auri is asked to make it");
        assert!(asked.try_recv().is_err(), "once");
        job.answer(Ok(json!({"problem": "exists"})));
        press(&window(&ctx, "Error").unwrap(), "OK");
        press(&dialog, "OK");
        assert_eq!(answer(&asked, "profiles.create", json!({"problem": "exists"}))["name"], json!("Twice"), "again, once answered");
        press(&window(&ctx, "Error").unwrap(), "OK");
        dialog.destroy();
        // Close twice; Auri could not be reached: the dialog stays, and Close is sent again.
        press(&win.window, "Triggers...");
        let triggers = window(&ctx, "Profile Triggers").unwrap();
        press(&triggers, "Close");
        triggers.close();
        let job = asked.try_recv().expect("Close");
        assert!(asked.try_recv().is_err(), "once");
        job.answer(Err(crate::link::Failure::Refused("busy".into())));
        assert_eq!(said(&window(&ctx, "Error").unwrap()), "busy");
        press(&window(&ctx, "Error").unwrap(), "OK");
        press(&triggers, "Close");
        answer(&asked, "profiles.set-triggers", json!({}));
        assert!(window(&ctx, "Profile Triggers").is_none());
        win.close(false);
    });
}

#[test]
fn a_rename_or_a_delete_that_could_not_save_everything_is_done_and_says_so() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        win.rename_chosen();
        let dialog = window(&ctx, "Rename Profile").unwrap();
        all::<gtk::Entry>(&dialog).remove(0).set_text("Editor");
        press(&dialog, "OK");
        answer(&asked, "profiles.rename", json!({"name": "Editor", "problem": "cannot-rename"}));
        assert_eq!(rows(&win.list)[1], "Editor (editing, triggered)", "renamed");
        let error = window(&ctx, "Error").unwrap();
        assert_eq!(said(&error), "Error renaming profile.");
        press(&error, "OK");
        win.choose(2);
        win.delete_chosen();
        press(&window(&ctx, "Confirm Deletion").unwrap(), "OK");
        answer(&asked, "profiles.delete", json!({"name": "Work", "problem": "cannot-delete"}));
        assert_eq!(rows(&win.list).len(), 2, "deleted");
        assert_eq!(said(&window(&ctx, "Error").unwrap()), "Error deleting profile.");
        press(&window(&ctx, "Error").unwrap(), "OK");
        win.close(false);
    });
}

#[test]
fn a_profile_made_and_not_activated_for_want_of_auri_is_in_the_list() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        let (dialog, field, _) = new_dialog(&ctx, &win);
        field.set_text("Later");
        press(&dialog, "OK");
        answer(&asked, "profiles.create", json!({"name": "Later"}));
        press(&window(&ctx, "Manual Activation").unwrap(), "Yes");
        let job = asked.try_recv().expect("activate");
        job.answer(Err(crate::link::Failure::Refused("busy".into())));
        assert!(window(&ctx, "New Profile").is_none(), "the hidden New Profile dialog is let go");
        assert!(win.window.is_visible());
        assert_eq!(rows(&win.list).last().map(String::as_str), Some("Later"));
        press(&window(&ctx, "Error").unwrap(), "OK");
        win.close(false);
    });
}

#[test]
fn a_check_box_auri_could_not_put_in_force_is_said() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described());
        win.disable.set_active(true);
        win.close(true);
        let job = asked.try_recv().expect("the check box");
        assert_eq!(job.method(), "profiles.disable-triggers");
        job.answer(Err(crate::link::Failure::Refused("not now".into())));
        assert_eq!(said(&window(&ctx, "Error").expect("said")), "not now");
        window(&ctx, "Error").unwrap().close();
    });
}

#[test]
fn the_settings_window_is_told_when_the_dialog_changes_the_profile_edited() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let labelled = |id: &str| auri_protocol::Labelled { id: id.into(), label: id.into() };
        crate::settings::open(&ctx, auri_protocol::ConfigDescription { categories: vec![labelled("speech")], ..Default::default() });
        let asks = |asked: &std::sync::mpsc::Receiver<crate::link::Job>| -> Vec<&'static str> {
            std::iter::from_fn(|| asked.try_recv().ok()).map(|j| j.method()).filter(|m| *m == "config.describe").collect()
        };
        // Manual activate: once the check box is in force, the settings window asks which profile it edits.
        let win = show(&ctx, described());
        win.choose(2);
        win.change_state();
        answer(&asked, "profiles.activate", json!({}));
        answer(&asked, "profiles.disable-triggers", json!({}));
        assert_eq!(asks(&asked), ["config.describe"]);
        // A rename and a delete in the dialog, and a profile activated from New.
        let win = show(&ctx, described());
        win.rename_chosen();
        let dialog = window(&ctx, "Rename Profile").unwrap();
        all::<gtk::Entry>(&dialog).remove(0).set_text("Editor");
        press(&dialog, "OK");
        answer(&asked, "profiles.rename", json!({"name": "Editor"}));
        assert_eq!(asks(&asked), ["config.describe"]);
        win.delete_chosen();
        press(&window(&ctx, "Confirm Deletion").unwrap(), "OK");
        answer(&asked, "profiles.delete", json!({"name": "Editor"}));
        assert_eq!(asks(&asked), ["config.describe"]);
        win.close(false);
        assert_eq!(asks(&asked), ["config.describe"], "closed: the profiles active may have changed");
        crate::settings::close(&ctx);
        // Without a settings window open, nothing is asked.
        let win = show(&ctx, described());
        win.close(false);
        assert!(asks(&asked).is_empty());
    });
}
