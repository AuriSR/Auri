//! Changing shortcuts in the window of input gestures: adding one by
//! pressing it, removing, resetting, and keeping the changes.
//!
//! A shortcut is pressed, not typed: Auri holds the keyboard until the next
//! shortcut comes, because the chords with the Auri key never reach a
//! window. The shortcut that is pressed runs nothing.

use super::{close, Win};
use crate::dialogs;
use crate::link::Failure;
use auri_i18n::Ui;
use auri_protocol::{BindingInfo, KeymapCaptured, KeymapChange, KeymapEdit, KeymapPreview, KeymapPreviewResult, KeymapSetResult};
use serde_json::json;
use std::rc::Rc;
use std::time::Duration;

/// How long the user has to press the shortcut, in milliseconds.
const CAPTURE_MS: u64 = 20_000;

fn tell(win: &Rc<Win>, title: Ui<'_>, text: Ui<'_>) {
    dialogs::tell(&win.ctx.app, Some(&win.window), &win.ctx.text(title), &win.ctx.text(text), &win.ctx.text(Ui::Ok), || {});
}

/// Ask Auri what `edit` would do to the changes so far, and take the answer over.
fn preview(win: &Rc<Win>, entries: Vec<KeymapChange>, edit: Option<KeymapEdit>, then: impl FnOnce(&Rc<Win>, KeymapPreviewResult) + 'static) {
    let win = win.clone();
    let params = serde_json::to_value(KeymapPreview { entries: Some(entries), edit }).unwrap_or_default();
    win.clone().ctx.link.call("keymap.preview", params, move |answer: Result<KeymapPreviewResult, Failure>| match answer {
        Ok(result) => then(&win, result),
        Err(failure) => win.ctx.failed(Some(&win.window), failure),
    });
}


/// Add a shortcut to the chosen command: the user presses it, says which
/// keyboards it is for, and is asked when another command has it. With
/// `replaces`, the new shortcut takes the place of that one.
pub fn add(win: &Rc<Win>, replaces: Option<BindingInfo>) {
    let Some(command) = win.chosen_command() else { return };
    if replaces.as_ref().is_some_and(|old| !old.editable) {
        return tell(win, Ui::Error, Ui::ShortcutsReadOnly);
    }
    // As NVDA: an item "Enter input gesture:" under the command, with the focus, until the key comes.
    win.begin_entering(&command.id);
    let win = win.clone();
    let link = win.ctx.link.clone();
    link.call_within(
        "keymap.capture",
        json!({ "timeout_ms": CAPTURE_MS }),
        Duration::from_millis(CAPTURE_MS + 10_000),
        move |captured: Result<KeymapCaptured, Failure>| {
            win.end_entering();
            let captured = match captured {
                Ok(captured) => captured,
                Err(failure) => return win.ctx.failed(Some(&win.window), failure),
            };
            match (captured.outcome.as_str(), captured.gesture) {
                ("gesture", Some(gesture)) => choose_keyboards(&win, gesture, command.id, command.name, replaces),
                ("unusable", _) => tell(&win, Ui::Error, Ui::KeyNotUsable),
                ("unavailable", _) => tell(&win, Ui::Error, Ui::CaptureUnavailable),
                // Escape, or no key in time: nothing was asked for after all.
                _ => win.focus_gesture(&command.id, None),
            }
        },
    );
}

/// Ask whether the shortcut is for the keyboard layout in use or for all.
fn choose_keyboards(win: &Rc<Win>, gesture: String, command: String, name: String, replaces: Option<BindingInfo>) {
    // A key of a braille display is no key of a keyboard: there is nothing to ask.
    if gesture.starts_with("br(") {
        return try_add(win, gesture, command, name, None, false, replaces);
    }
    let language = win.ctx.language.get();
    let layout = win.layout.borrow().clone();
    let shown = auri_i18n::gesture_display(language, &gesture);
    let answers = [auri_i18n::gesture_source(language, Some(&layout)), auri_i18n::gesture_source(language, None), win.ctx.text(Ui::Cancel)];
    let for_answer = win.clone();
    dialogs::ask(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::ChooseKeyboards { gesture: &shown }), "", &answers, (0, 2), move |answer| {
        let layout = match answer {
            0 => Some(layout),
            1 => None,
            _ => return,
        };
        try_add(&for_answer, gesture, command, name, layout, false, replaces);
    });
}

fn try_add(win: &Rc<Win>, gesture: String, command: String, name: String, layout: Option<String>, reassign: bool, replaces: Option<BindingInfo>) {
    let edit = KeymapEdit::Add { gesture: gesture.clone(), command: command.clone(), layout: layout.clone(), reassign };
    let entries = win.entries.borrow().clone();
    preview(win, entries, Some(edit), move |win, result| {
        let outcome = result.outcome.clone().unwrap_or_default();
        match (outcome.kind.as_str(), outcome.reason.as_deref()) {
            ("done", _) => {
                win.adopt(result);
                match replaces.filter(|old| old.gesture != gesture || old.layout != layout) {
                    // Changing a shortcut: the old one goes once the new one is there.
                    Some(old) => {
                        let edit = KeymapEdit::Remove { gesture: old.gesture, command: old.command, layout: old.layout, layer: old.layer };
                        let entries = win.entries.borrow().clone();
                        preview(win, entries, Some(edit), move |win, result| {
                            win.adopt(result);
                            win.focus_gesture(&command, Some(&gesture));
                        });
                    }
                    None => win.focus_gesture(&command, Some(&gesture)),
                }
            }
            ("taken", _) => {
                let language = win.ctx.language.get();
                let other_id = outcome.command.unwrap_or_default();
                let other = win.commands.borrow().iter().find(|c| c.id == other_id).map_or(other_id.clone(), |c| c.name.clone());
                let shown = auri_i18n::gesture_display(language, &gesture);
                let question = win.ctx.text(Ui::AssignedToOther { gesture: &shown, other: &other, command: &name });
                let answers = [win.ctx.text(Ui::Yes), win.ctx.text(Ui::No)];
                let for_answer = win.clone();
                dialogs::ask(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::AlreadyAssignedTitle), &question, &answers, (1, 1), move |answer| {
                    if answer == 0 {
                        try_add(&for_answer, gesture, command, name, layout, true, replaces);
                    }
                });
            }
            (_, Some("same-command")) => tell(win, Ui::AlreadyAssignedTitle, Ui::AlreadyAssignedToThis),
            (_, Some("needs-auri")) => tell(win, Ui::Error, Ui::NeedsAuriKey),
            (_, Some("read-only")) => tell(win, Ui::Error, Ui::ShortcutsReadOnly),
            _ => tell(win, Ui::Error, Ui::KeyNotUsable),
        }
    });
}

/// Take the chosen shortcut away from its command.
pub fn remove(win: &Rc<Win>) {
    let Some(binding) = win.chosen_gesture() else { return };
    if !binding.editable {
        return tell(win, Ui::Error, Ui::ShortcutsReadOnly);
    }
    let command = binding.command.clone();
    let edit = KeymapEdit::Remove { gesture: binding.gesture, command: binding.command, layout: binding.layout, layer: binding.layer };
    let entries = win.entries.borrow().clone();
    preview(win, entries, Some(edit), move |win, result| {
        win.adopt(result);
        win.focus_gesture(&command, None);
    });
}

/// Forget every change the user ever made, after asking.
pub fn reset(win: &Rc<Win>) {
    let answers = [win.ctx.text(Ui::Yes), win.ctx.text(Ui::No)];
    let for_answer = win.clone();
    dialogs::ask(
        &win.ctx.app,
        Some(&win.window),
        &win.ctx.text(Ui::ResetShortcutsTitle),
        &win.ctx.text(Ui::ResetShortcutsQuestion),
        &answers,
        (1, 1),
        move |answer| {
            if answer == 0 {
                preview(&for_answer, Vec::new(), None, |win, result| {
                    win.adopt(result);
                    match win.chosen() {
                        Some(node) => win.focus_node(node),
                        None => win.rebuild(None, true),
                    }
                });
            }
        },
    );
}

/// OK: Auri keeps the changes, puts them in force and writes them down.
/// When there are none, the window only closes: Auri is asked nothing, and
/// a file the user wrote by hand is not written over.
pub fn keep(win: &Rc<Win>) {
    let entries = win.entries.borrow().clone();
    if entries == *win.opened_with.borrow() {
        return close(&win.ctx);
    }
    let win = win.clone();
    let link = win.ctx.link.clone();
    link.call("keymap.set", json!({ "entries": entries }), move |done: Result<KeymapSetResult, Failure>| match done {
        Err(failure) => win.ctx.failed(Some(&win.window), failure),
        Ok(done) => {
            let parent = if done.applied { None } else { Some(win.window.clone()) };
            if done.applied {
                close(&win.ctx);
            }
            if !done.problems.is_empty() {
                dialogs::tell(&win.ctx.app, parent.as_ref(), &win.ctx.text(Ui::Error), &done.problems.join("\n"), &win.ctx.text(Ui::Ok), || {});
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_with_nothing_changed_asks_auri_nothing_and_closes_the_window() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let written = KeymapChange { gesture: "auri+k".into(), command: "read.line".into(), ..KeymapChange::default() };
            let opened = |entries: Vec<KeymapChange>| {
                let win = crate::shortcuts::make(&ctx);
                *ctx.shortcuts.borrow_mut() = Some(win.clone());
                *win.opened_with.borrow_mut() = vec![written.clone()];
                *win.entries.borrow_mut() = entries;
                win
            };
            keep(&opened(vec![written.clone()]));
            assert!(asked.try_recv().is_err(), "Auri was asked to write what it has");
            assert!(ctx.shortcuts.borrow().is_none(), "the window is closed");
            // A change, a shortcut taken away, is sent.
            keep(&opened(Vec::new()));
            assert_eq!(asked.try_recv().map(|job| job.method()), Ok("keymap.set"));
        });
    }

    #[test]
    fn a_closed_window_of_input_gestures_and_a_closed_question_are_let_go() {
        use gtk::prelude::*;
        crate::testing::with_toolkit(|| {
            let (ctx, _asked) = crate::testing::interface();
            let main = gtk::glib::MainContext::default();
            let settle = || {
                for _ in 0..50 {
                    main.iteration(false);
                }
            };
            let win = crate::shortcuts::make(&ctx);
            *ctx.shortcuts.borrow_mut() = Some(win.clone());
            // A tree with a category, its commands and their shortcuts, opened.
            *win.categories.borrow_mut() = vec![auri_protocol::Labelled { id: "speech".into(), label: "Speech".into() }];
            *win.commands.borrow_mut() = ["read.line", "speech.stop"]
                .iter()
                .map(|id| auri_protocol::KeymapCommand { id: id.to_string(), category: "speech".into(), name: id.to_string(), description: String::new(), listed: true })
                .collect();
            let bindings = vec![BindingInfo { command: "read.line".into(), gesture: "auri+up".into(), layout: None, layer: None, user: false, editable: true }];
            win.fill(KeymapPreviewResult { entries: Vec::new(), bindings, outcome: None });
            win.tree.emit_move_cursor(gtk::MovementStep::DisplayLines, 1, false, false);
            let widgets = crate::testing::everything_in(&win.window);
            let weak = Rc::downgrade(&win);
            drop(win);
            assert!(weak.upgrade().is_some(), "held while open");
            crate::shortcuts::close(&ctx);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed window of input gestures left");
            assert!(weak.upgrade().is_none(), "nothing holds a closed window of input gestures");
            // A question, answered: its dialog goes as well.
            let answered = Rc::new(std::cell::Cell::new(None));
            let heard = answered.clone();
            crate::dialogs::ask(&ctx.app, None, "Reset", "Sure?", &["Yes".into(), "No".into()], (1, 1), move |a| heard.set(Some(a)));
            let dialog = ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some("Reset")).expect("the question is shown");
            let widgets = crate::testing::everything_in(&dialog);
            dialog.close();
            drop(dialog);
            settle();
            assert_eq!(answered.get(), Some(1), "closed: the answer of Cancel");
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new(), "what a closed question left");
        });
    }
}
