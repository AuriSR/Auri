//! The tests of the Add-ons window, of the question before an add-on is
//! installed, and of the window of an add-on's settings: what they show,
//! what each button and key does, what Auri is asked, and that a closed
//! window leaves nothing in memory.

use super::*;
use crate::link::Job;
use auri_protocol::{AddonChoice, AddonCommandInfo, AddonInspection, AddonProblem, AddonSetting, AddonSettingKind, AddonSettings};
use gtk::{gdk, glib};
use std::sync::mpsc::Receiver;

fn addon(id: &str, name: &str, status: AddonStatus) -> AddonInfo {
    AddonInfo { id: id.into(), name: name.into(), version: "1.2".into(), author: "Ada".into(), status, ..AddonInfo::default() }
}

/// Clock (runs, with a command, settings and help), Notes (disabled), Old (cannot run here).
fn described() -> AddonsDescription {
    let clock = AddonInfo {
        description: "Says the time".into(),
        permissions: vec!["speech".into(), "clipboard".into()],
        commands: vec![AddonCommandInfo { id: "addon:clock:say".into(), name: "Say the time".into(), description: "Says it".into(), ..Default::default() }],
        has_settings: true,
        has_help: true,
        ..addon("clock", "Clock", AddonStatus::Enabled)
    };
    let old = AddonInfo { problem: Some(AddonProblem::NeedsNewerAuri { minimum: "9.0".into() }), ..addon("old", "Old", AddonStatus::Incompatible) };
    AddonsDescription { addons: vec![clock, addon("notes", "Notes", AddonStatus::Disabled), old], all_disabled: false }
}

fn rows(list: &gtk::ListBox) -> Vec<String> {
    let mut rows = Vec::new();
    while let Some(row) = list.row_at_index(rows.len() as i32) {
        rows.push(row.child().and_downcast::<gtk::Label>().map(|l| l.label().to_string()).unwrap_or_default());
    }
    rows
}

fn window(ctx: &Ctx, title: &str) -> Option<gtk::Window> {
    ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title) && w.is_visible())
}

fn all<T: IsA<gtk::Widget>>(window: &gtk::Window) -> Vec<T> {
    crate::testing::everything_in(window).into_iter().filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<T>().ok())).collect()
}

fn press(window: &gtk::Window, label: &str) {
    let button = all::<gtk::Button>(window).into_iter().find(|b| b.label().as_deref() == Some(label));
    button.unwrap_or_else(|| panic!("no button {label}")).emit_clicked();
}

fn said(window: &gtk::Window) -> String {
    all::<gtk::Label>(window).first().map(|l| l.label().to_string()).unwrap_or_default()
}

fn details(win: &Win) -> String {
    let buffer = win.details.buffer();
    buffer.text(&buffer.start_iter(), &buffer.end_iter(), false).to_string()
}

/// The next request to Auri, which must be `method`; answered with `answer`.
fn answer(asked: &Receiver<Job>, method: &str, answer: Value) -> Value {
    let job = asked.try_recv().unwrap_or_else(|_| panic!("Auri was not asked {method}"));
    assert_eq!(job.method(), method);
    let params = job.params().clone();
    job.answer(Ok(answer));
    params
}

fn sensitive(win: &Win) -> [bool; 5] {
    [&win.enable, &win.disable, &win.remove, &win.help, &win.settings].map(|b| b.is_sensitive())
}

#[test]
fn the_window_lists_the_add_ons_with_their_status_and_details_and_what_can_be_done() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        open(&ctx);
        // Asked for again before Auri answered: one window comes.
        open(&ctx);
        answer(&asked, method::ADDONS_DESCRIBE, serde_json::to_value(described()).unwrap());
        assert!(asked.try_recv().is_err());
        let win = ctx.addons.borrow().clone().expect("the window is open");
        assert_eq!(rows(&win.list), ["Clock, Enabled, version 1.2", "Notes, Disabled, version 1.2", "Old, Incompatible, version 1.2"]);
        assert!(!win.note.is_visible());
        // The add-on that runs: it can be disabled, removed, read about, set up.
        assert_eq!(win.chosen(), Some(0));
        assert_eq!(sensitive(&win), [false, true, true, true, true]);
        assert_eq!(
            details(&win),
            "Says the time\nStatus: Enabled\nInstalled version: 1.2\nAuthor: Ada\nIt asks to be allowed to:\n- be told everything Auri says, and change how it is said\n- read and change the clipboard\nCommands:\n- Say the time: Says it"
        );
        // The disabled one: it can be enabled and removed.
        win.list.select_row(win.list.row_at_index(1).as_ref());
        assert_eq!(sensitive(&win), [true, false, true, false, false]);
        assert!(details(&win).contains("It asks for no permission"));
        // The one that cannot run here: only removed, and the reason is said.
        win.list.select_row(win.list.row_at_index(2).as_ref());
        assert_eq!(sensitive(&win), [false, false, true, false, false]);
        assert!(details(&win).contains("Incompatible Reason: This add-on needs Auri 9.0 or later."), "{}", details(&win));
        // In Turkish, NVDA's words.
        win.close();
        ctx.language.set(auri_i18n::Language::Turkish);
        let win = show(&ctx, described(), Some("notes"));
        assert_eq!(win.window.title().as_deref(), Some("Eklentiler"));
        assert_eq!(win.chosen(), Some(1));
        assert_eq!(rows(&win.list)[1], "Notes, Devre dışı, sürüm 1.2");
        assert_eq!(win.enable.label().as_deref(), Some("Etkinleştir"));
        win.close();
    });
}

#[test]
fn enabling_and_disabling_ask_auri_and_the_row_says_what_the_add_on_is_now() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described(), Some("notes"));
        win.enable.emit_clicked();
        let now = AddonChanged { addon: Some(addon("notes", "Notes", AddonStatus::Enabled)), unbound: vec!["Add a note".into()] };
        let params = answer(&asked, method::ADDONS_SET_ENABLED, serde_json::to_value(now).unwrap());
        assert_eq!(params, json!({ "id": "notes", "enabled": true }));
        assert_eq!(rows(&win.list)[1], "Notes, Enabled, version 1.2");
        assert_eq!((win.chosen(), sensitive(&win)), (Some(1), [false, true, true, false, false]));
        // Orca's note of the commands left without a key.
        let note = window(&ctx, "Add-ons").filter(|w| *w != win.window).or_else(dialogs::pending).expect("the note is shown");
        assert_eq!(said(&note), "Some commands were unbound due to conflicts: Add a note");
        press(&note, "OK");
        // Disabled from the context menu: only what can be done is in it.
        let model = win.context_model();
        let items: Vec<String> =
            (0..model.n_items()).filter_map(|i| model.item_attribute_value(i, "label", None)).filter_map(|v| v.get::<String>()).collect();
        assert_eq!(items, ["Disable", "Remove", "Install from external source"]);
        win.actions.activate_action("disable", None);
        let now = AddonChanged { addon: Some(addon("notes", "Notes", AddonStatus::Disabled)), unbound: vec![] };
        assert_eq!(answer(&asked, method::ADDONS_SET_ENABLED, serde_json::to_value(now).unwrap()), json!({ "id": "notes", "enabled": false }));
        assert_eq!(rows(&win.list)[1], "Notes, Disabled, version 1.2");
        // What Auri could not do is said, with its reason.
        win.enable.emit_clicked();
        asked.try_recv().expect("asked").answer(Err(Failure::Refused("no such add-on".into())));
        let error = dialogs::pending().expect("the error is shown");
        assert_eq!(said(&error), "The add-on could not be changed.\nno such add-on");
        press(&error, "OK");
        win.close();
    });
}

#[test]
fn removing_asks_nvda_s_question_first_and_delete_does_it_from_the_list() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described(), Some("notes"));
        assert_eq!(win.list_key(gdk::Key::Delete, gdk::ModifierType::empty()), glib::Propagation::Stop);
        let question = window(&ctx, "Remove add-on").expect("the question is asked");
        assert_eq!(said(&question), "Are you sure you wish to remove the Notes add-on from Auri? This cannot be undone.");
        // No: nothing is asked of Auri.
        press(&question, "No");
        assert!(asked.try_recv().is_err());
        win.remove.emit_clicked();
        press(&window(&ctx, "Remove add-on").expect("the question is asked"), "Yes");
        assert_eq!(answer(&asked, method::ADDONS_REMOVE, json!({})), json!({ "id": "notes" }));
        // Gone from the list; the row that took its place is chosen.
        assert_eq!(rows(&win.list), ["Clock, Enabled, version 1.2", "Old, Incompatible, version 1.2"]);
        assert_eq!(win.chosen(), Some(1));
        // Tab leaves the list for the details, Shift+Tab for Close; Escape closes.
        assert_eq!(win.list_key(gdk::Key::Tab, gdk::ModifierType::empty()), glib::Propagation::Stop);
        assert_eq!(win.list_key(gdk::Key::Down, gdk::ModifierType::empty()), glib::Propagation::Proceed);
        assert_eq!(win.key(gdk::Key::Escape, gdk::ModifierType::empty()), glib::Propagation::Stop);
        assert!(ctx.addons.borrow().is_none());
    });
}

#[test]
fn help_is_shown_by_auri_and_an_empty_list_says_so() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described(), None);
        win.help.emit_clicked();
        assert_eq!(answer(&asked, method::ADDONS_HELP, json!({ "shown": false })), json!({ "id": "clock" }));
        let told = dialogs::pending().expect("that it could not be shown is said");
        assert_eq!(said(&told), "The add-on's documentation could not be shown.");
        press(&told, "OK");
        win.help.emit_clicked();
        answer(&asked, method::ADDONS_HELP, json!({ "shown": true }));
        assert!(dialogs::pending().is_none());
        win.close();
        // No add-on, and Auri started with add-ons disabled: both are said, and nothing can be done but install.
        let win = show(&ctx, AddonsDescription { addons: vec![], all_disabled: true }, None);
        assert!(win.note.is_visible());
        assert_eq!(win.note.label(), "Note: Auri was started with add-ons disabled\nNo add-ons are installed");
        assert_eq!((sensitive(&win), details(&win)), ([false; 5], String::new()));
        assert!(win.install.is_sensitive());
        win.close();
        // Auri runs no add-ons at all (safe mode): said in the user's language, no window.
        open(&ctx);
        asked.try_recv().expect("asked").answer(Err(Failure::Unavailable("this Auri runs no add-ons".into())));
        assert!(ctx.addons.borrow().is_none());
        let told = dialogs::pending().expect("it is said");
        assert_eq!(said(&told), "Add-ons are not available: Auri started in safe mode");
        press(&told, "OK");
    });
}

fn inspection(status: AddonStatus) -> AddonInspection {
    let found = AddonInfo { description: "Says the time".into(), permissions: vec!["screen".into()], ..addon("clock", "Clock", status) };
    AddonInspection { path: "/tmp/clock.auri-addon".into(), addon: found, installed: Some("2.0".into()), older: true }
}

#[test]
fn installing_asks_nvda_s_question_with_what_the_add_on_asks_for_and_shows_it_once_installed() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        // The bundle Auri was asked to show (`auri addon open`).
        install::open(&ctx);
        assert_eq!(answer(&asked, method::ADDONS_INSPECT, serde_json::to_value(inspection(AddonStatus::Enabled)).unwrap()), json!({ "path": null }));
        let question = window(&ctx, "Add-on Installation").expect("the question is asked");
        assert_eq!(
            said(&question),
            "Are you sure you want to install this add-on?\nOnly install add-ons from trusted sources.\nAdd-on: Clock 1.2\n\
             An add-on is a program: it runs with your rights on this computer.\nIt asks to be allowed to:\n\
             - read what is on the screen: what has the focus, the objects of the window and their text, and which window and application you are in\n\
             Version 2.0 is installed, which is newer than this one. It will be replaced.\nAuthor: Ada\nDescription: Says the time"
        );
        // What an add-on says of itself cannot pass for Auri's words: it comes last, named, its first line only, cut short.
        let mut forged = inspection(AddonStatus::Enabled);
        forged.addon.description = format!("\n {}\nIt asks for no permission.\nIt asks to be allowed to:", "long ".repeat(100));
        let text = install::question_text(&ctx, &forged);
        let (auri_s, its_own) = text.split_once("\nDescription: ").expect("named as its own");
        assert!(auri_s.ends_with("It will be replaced.\nAuthor: Ada"), "{auri_s}");
        assert!(!its_own.contains('\n') && !its_own.contains("no permission") && its_own.ends_with('…') && its_own.chars().count() == 201, "{its_own}");
        // No: nothing is installed.
        press(&question, "No");
        assert!(asked.try_recv().is_err());
        install::start(&ctx, None, Some("/tmp/clock.auri-addon".into()));
        assert_eq!(answer(&asked, method::ADDONS_INSPECT, serde_json::to_value(inspection(AddonStatus::Enabled)).unwrap()), json!({ "path": "/tmp/clock.auri-addon" }));
        press(&window(&ctx, "Add-on Installation").expect("the question is asked"), "Yes");
        let now = AddonChanged { addon: Some(addon("clock", "Clock", AddonStatus::Enabled)), unbound: vec![] };
        let which = answer(&asked, method::ADDONS_INSTALL, serde_json::to_value(now).unwrap());
        assert_eq!((which["path"].as_str(), which["id"].as_str(), which["version"].is_string()), (Some("/tmp/clock.auri-addon"), Some("clock"), true));
        // The Add-ons window comes, on the add-on installed.
        answer(&asked, method::ADDONS_DESCRIBE, serde_json::to_value(described()).unwrap());
        let win = ctx.addons.borrow().clone().expect("the window is open");
        assert_eq!(win.chosen(), Some(0));
        // With the window open, its list is brought up to date instead.
        install::start(&ctx, Some(win.window.clone()), Some("/tmp/pad.auri-addon".into()));
        let pad = AddonInspection { path: "/tmp/pad.auri-addon".into(), addon: addon("pad", "Pad", AddonStatus::Enabled), installed: None, older: false };
        answer(&asked, method::ADDONS_INSPECT, serde_json::to_value(pad).unwrap());
        press(&window(&ctx, "Add-on Installation").expect("the question is asked"), "Yes");
        let now = AddonChanged { addon: Some(addon("pad", "Pad", AddonStatus::Enabled)), unbound: vec![] };
        answer(&asked, method::ADDONS_INSTALL, serde_json::to_value(now).unwrap());
        assert_eq!(rows(&win.list), ["Clock, Enabled, version 1.2", "Notes, Disabled, version 1.2", "Old, Incompatible, version 1.2", "Pad, Enabled, version 1.2"]);
        assert_eq!(win.chosen(), Some(3));
        win.close();
    });
}

#[test]
fn a_question_that_came_by_itself_answers_no_to_enter_and_one_the_user_asked_for_yes() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let default = |w: &gtk::Window| w.default_widget().and_downcast::<gtk::Button>().and_then(|b| b.label()).map(|l| l.to_string());
        // A file someone opened: a key typed into another window cannot install it.
        install::open(&ctx);
        answer(&asked, method::ADDONS_INSPECT, serde_json::to_value(inspection(AddonStatus::Enabled)).unwrap());
        let question = window(&ctx, "Add-on Installation").expect("the question is asked");
        assert_eq!(default(&question).as_deref(), Some("No"));
        assert!(gtk::prelude::GtkWindowExt::focus(&question).and_downcast::<gtk::Button>().and_then(|b| b.label()).is_none_or(|l| l == "No"));
        press(&question, "No");
        assert!(asked.try_recv().is_err(), "nothing is installed");
        // Asked for from Auri's own window: Yes, as NVDA's.
        let parent = gtk::Window::builder().application(&ctx.app).title("Add-ons").build();
        install::start(&ctx, Some(parent.clone()), Some("/tmp/clock.auri-addon".into()));
        answer(&asked, method::ADDONS_INSPECT, serde_json::to_value(inspection(AddonStatus::Enabled)).unwrap());
        let question = window(&ctx, "Add-on Installation").expect("the question is asked");
        assert_eq!(default(&question).as_deref(), Some("Yes"));
        press(&question, "No");
        parent.destroy();
    });
}

#[test]
fn an_add_on_that_cannot_run_here_is_refused_with_the_reason_and_a_file_that_is_none_is_said() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        install::start(&ctx, None, Some("/tmp/clock.auri-addon".into()));
        let mut found = inspection(AddonStatus::Incompatible);
        found.addon.problem = Some(AddonProblem::NoProgram { processor: "riscv64".into() });
        answer(&asked, method::ADDONS_INSPECT, serde_json::to_value(found).unwrap());
        let told = window(&ctx, "Add-on Installation").expect("the refusal is shown");
        assert_eq!(said(&told), "This add-on cannot be installed.\nClock 1.2\nThis add-on brings no program for this computer's processor (riscv64).");
        assert_eq!(all::<gtk::Button>(&told).len(), 1, "there is nothing to answer");
        press(&told, "OK");
        assert!(asked.try_recv().is_err());
        install::start(&ctx, None, Some("/tmp/notes.txt".into()));
        asked.try_recv().expect("asked").answer(Err(Failure::Refused("the file is not an add-on".into())));
        let told = dialogs::pending().expect("it is said");
        assert_eq!(said(&told), "The add-on could not be installed.\nthe file is not an add-on");
        press(&told, "OK");
    });
}

fn settings_of_clock() -> AddonSettings {
    let setting = |key: &str, label: &str, kind, value: Value| AddonSetting {
        key: key.into(),
        label: label.into(),
        description: format!("About {label}"),
        kind,
        value: value.clone(),
        default: value,
        ..AddonSetting::default()
    };
    let choice = |value: &str, label: &str| AddonChoice { value: value.into(), label: label.into() };
    AddonSettings {
        id: "clock".into(),
        name: "Clock".into(),
        settings: vec![
            setting("seconds", "Say the seconds", AddonSettingKind::Toggle, json!(false)),
            AddonSetting { choices: vec![choice("12", "12 hours"), choice("24", "24 hours")], ..setting("format", "Format", AddonSettingKind::Choice, json!("24")) },
            AddonSetting { min: 1, max: 60, ..setting("every", "Minutes between chimes", AddonSettingKind::Number, json!(15)) },
            setting("greeting", "Greeting", AddonSettingKind::Text, json!("It is")),
        ],
    }
}

#[test]
fn the_settings_of_an_add_on_are_made_from_what_it_declared_and_ok_gives_auri_what_changed() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described(), None);
        win.settings.emit_clicked();
        assert_eq!(answer(&asked, method::ADDONS_SETTINGS_DESCRIBE, serde_json::to_value(settings_of_clock()).unwrap()), json!({ "id": "clock" }));
        let shown = window(&ctx, "Clock settings").expect("the settings are shown");
        let (check, chooser) = (all::<gtk::CheckButton>(&shown).remove(0), all::<gtk::DropDown>(&shown).remove(0));
        let (spin, entry) = (all::<gtk::SpinButton>(&shown).remove(0), all::<gtk::Entry>(&shown).remove(0));
        assert_eq!((check.label().as_deref(), check.is_active()), (Some("Say the seconds"), false));
        assert_eq!((chooser.selected(), spin.value(), entry.text().as_str()), (1, 15.0, "It is"));
        assert_eq!(spin.range(), (1.0, 60.0));
        // Nothing changed: OK asks nothing of Auri.
        press(&shown, "OK");
        assert!(asked.try_recv().is_err());
        drop((check, chooser, spin, entry, shown));
        // Changed: only what changed is given; a number typed counts without Enter in the field.
        win.settings.emit_clicked();
        answer(&asked, method::ADDONS_SETTINGS_DESCRIBE, serde_json::to_value(settings_of_clock()).unwrap());
        let shown = window(&ctx, "Clock settings").expect("the settings are shown");
        all::<gtk::CheckButton>(&shown)[0].set_active(true);
        all::<gtk::DropDown>(&shown)[0].set_selected(0);
        all::<gtk::SpinButton>(&shown)[0].set_text("30");
        press(&shown, "OK");
        let job = asked.try_recv().expect("Auri is asked to keep them");
        assert_eq!((job.method(), job.params()), (method::ADDONS_SETTINGS_SET, &json!({ "id": "clock", "values": { "seconds": true, "format": "12", "every": 30 } })));
        // Auri could not keep them: said, and the window stays to try again.
        job.answer(Err(Failure::Refused("\"every\" cannot have this value".into())));
        let told = dialogs::pending().expect("it is said");
        assert_eq!(said(&told), "The settings could not be saved.\n\"every\" cannot have this value");
        press(&told, "OK");
        assert!(shown.is_visible());
        press(&shown, "OK");
        answer(&asked, method::ADDONS_SETTINGS_SET, Value::Null);
        assert!(window(&ctx, "Clock settings").is_none());
        // Cancel changes nothing.
        win.settings.emit_clicked();
        answer(&asked, method::ADDONS_SETTINGS_DESCRIBE, serde_json::to_value(settings_of_clock()).unwrap());
        let shown = window(&ctx, "Clock settings").expect("the settings are shown");
        all::<gtk::Entry>(&shown)[0].set_text("Now");
        press(&shown, "Cancel");
        assert!(asked.try_recv().is_err());
        win.close();
    });
}

#[test]
fn a_closed_add_ons_window_leaves_nothing_in_memory() {
    crate::testing::with_toolkit(|| {
        let (ctx, asked) = crate::testing::interface();
        let win = show(&ctx, described(), None);
        win.context_menu();
        win.menu.close();
        win.settings.emit_clicked();
        answer(&asked, method::ADDONS_SETTINGS_DESCRIBE, serde_json::to_value(settings_of_clock()).unwrap());
        let shown = window(&ctx, "Clock settings").expect("the settings are shown");
        let mut widgets = crate::testing::everything_in(&shown);
        press(&shown, "Cancel");
        drop(shown);
        widgets.extend(crate::testing::everything_in(&win.window));
        win.close();
        drop(win);
        assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what the closed windows left");
    });
}
