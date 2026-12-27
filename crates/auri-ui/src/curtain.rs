//! NVDA's warning before the Screen Curtain makes the screen black: Yes
//! and No, No the default, and a check box that keeps it asked next time.
//! What was answered goes to Auri, which makes the screen black or not;
//! the check box is kept only when the answer is yes, as NVDA keeps it.
//! The answer goes a moment after the window closed, as NVDA's: what Auri
//! says of the screen then comes after what it says of the focus come back.

use crate::{dialogs, Ctx, Failure};
use auri_i18n::{curtain_text, CurtainMessage, Ui};
use gtk::glib;
use gtk::prelude::*;
use serde_json::json;
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// How long after the window closed the answer goes (NVDA's `wx.CallLater(100, ...)`, and a little more).
const AFTER: Duration = Duration::from_millis(250);

thread_local! {
    /// The warning shown, and its check box.
    static SHOWN: RefCell<Option<(glib::WeakRef<gtk::Window>, glib::WeakRef<gtk::CheckButton>)>> = const { RefCell::new(None) };
}

/// Ask whether the screen is to be made black. Asked again while it is
/// asked already, the question is put up afresh, so that it is read again
/// as it was first (NVDA speaks its window and its focus again); its check
/// box stays as it was, and the one put away answers nothing.
pub fn open(ctx: &Rc<Ctx>) {
    let words = |message| curtain_text(ctx.language.get(), message);
    let title = words(CurtainMessage::WarningTitle);
    // The one up is put away once the new one has the focus, so that what had it before is not said between.
    let before = SHOWN.with(|s| s.borrow_mut().take()).and_then(|(w, c)| Some((w.upgrade()?, c.upgrade()?)));
    let warn = before.as_ref().is_none_or(|(_, check)| check.is_active());
    let keep = gtk::CheckButton::builder().label(words(CurtainMessage::AlwaysWarn)).use_underline(true).active(warn).build();
    let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
    // Held, not weakly: the window, and the check box with it, is gone when the answer comes.
    let (asker, kept) = (ctx.clone(), keep.clone());
    let extra = keep.upcast_ref::<gtk::Widget>();
    let warning = words(CurtainMessage::Warning).replace(" \n\n", "\n\n");
    dialogs::ask_with(&ctx.app, None, title, &warning, Some(extra), &answers, (1, 1), move |answer| {
        let yes = answer == 0;
        if yes && !kept.is_active() {
            let values = json!({ "values": { "screen_curtain.warn_on_load": false } });
            asker.link.call("config.set", values, |_: Result<serde_json::Value, Failure>| {});
        }
        glib::timeout_add_local_once(AFTER, move || {
            asker.link.call("interface.curtain-answer", json!({ "yes": yes }), |_: Result<serde_json::Value, Failure>| {});
        });
    });
    if let Some(shown) = dialogs::pending().filter(|w| w.title().as_deref() == Some(title)) {
        SHOWN.with(|s| *s.borrow_mut() = Some((shown.downgrade(), keep.downgrade())));
    }
    if let Some((shown, _)) = before {
        shown.destroy();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_warning_answers_no_unless_yes_is_pressed_and_keeps_the_check_box_only_then() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let title = curtain_text(ctx.language.get(), CurtainMessage::WarningTitle);
            let find = || ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title));
            let main = gtk::glib::MainContext::default();
            let after = |n: usize| {
                let until = std::time::Instant::now() + 4 * AFTER;
                let mut calls = Vec::new();
                while calls.len() < n && std::time::Instant::now() < until {
                    main.iteration(false);
                    calls.extend(crate::testing::calls(&asked));
                }
                calls
            };
            // Asked again: put up afresh, the first answering nothing; then closed: no.
            open(&ctx);
            open(&ctx);
            let shown: Vec<gtk::Window> = ctx.app.windows().into_iter().filter(|w| w.title().as_deref() == Some(title) && w.is_visible()).collect();
            assert_eq!(shown.len(), 1, "one warning");
            find().expect("the warning").close();
            let calls = after(1);
            assert_eq!(calls, vec![("interface.curtain-answer".to_string(), json!({ "yes": false }))]);
            // Yes, with the check box cleared: kept, then yes.
            open(&ctx);
            let dialog = find().expect("the warning again");
            let widgets = crate::testing::everything_in(&dialog);
            let check = widgets.iter().find_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::CheckButton>().ok())).expect("the check box");
            check.set_active(false);
            let yes: gtk::Button = widgets
                .iter()
                .find_map(|(_, w)| {
                    w.upgrade().and_then(|w| w.downcast::<gtk::Button>().ok()).filter(|b| b.label().as_deref() == Some(ctx.text(Ui::Yes).as_str()))
                })
                .expect("Yes");
            // Only Yes is held here, as only the window holds the rest when it is answered.
            drop((widgets, dialog, check));
            yes.emit_clicked();
            let calls = after(2);
            assert_eq!(calls[0], ("config.set".to_string(), json!({ "values": { "screen_curtain.warn_on_load": false } })));
            assert_eq!(calls[1], ("interface.curtain-answer".to_string(), json!({ "yes": true })));
        });
    }
}
