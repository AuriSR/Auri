//! The tests of what every window of the interface shares.

use super::*;

#[test]
fn enter_presses_a_button_but_not_the_one_that_opens_a_drop_down() {
    testing::with_toolkit(|| {
        let choice = gtk::DropDown::from_strings(&["desktop", "laptop"]);
        let opener = choice.first_child().expect("a drop-down has a part that opens it");
        assert!(opener.is::<gtk::Button>(), "the toolkit makes the part that opens a drop-down a button");
        assert!(!enter_presses(&opener), "Enter on a drop-down is OK");
        assert!(enter_presses(gtk::Button::with_label("Apply").upcast_ref()));
        assert!(!enter_presses(gtk::CheckButton::with_label("Beep").upcast_ref()));
        assert!(!enter_presses(gtk::Entry::new().upcast_ref()));
    });
}

#[test]
fn while_a_question_waits_nvda_s_windows_do_not_open_and_auri_says_so() {
    testing::with_toolkit(|| {
        let (ctx, asked) = testing::interface();
        let answered = Rc::new(Cell::new(None));
        let heard = answered.clone();
        dialogs::ask(&ctx.app, None, "Delete profile", "Sure?", &["Yes".into(), "No".into()], (1, 1), move |a| heard.set(Some(a)));
        let question = dialogs::pending().expect("the question waits");
        for what in [What::Profiles, What::Menu, What::SettingsAt("keyboard"), What::Symbols, What::Addons] {
            ctx.request(what);
            let job = asked.try_recv().expect("Auri is told");
            assert_eq!(job.method(), "interface.dialog-pending", "{what:?}");
            job.answer(Ok(serde_json::Value::Null));
        }
        assert!(ctx.profiles.borrow().is_none() && ctx.menu.borrow().is_none() && ctx.addons.borrow().is_none());
        // The question about a package someone opened is asked beside any other: it waits for none.
        assert!(!What::AddonInstall.waits_for_answers());
        // Looking for text in a page is not one of them: it is asked of Auri as ever.
        ctx.request(What::Find);
        assert_eq!(asked.try_recv().expect("asked").method(), "config.describe");
        // Answered, the question no longer holds anything back.
        question.close();
        assert_eq!(answered.get(), Some(1));
        assert!(dialogs::pending().is_none());
        ctx.request(What::Profiles);
        assert_eq!(asked.try_recv().expect("asked").method(), "config.describe");
    });
}

#[test]
fn every_key_that_opens_the_settings_on_a_category_opens_them_and_not_the_menu() {
    for (key, category) in [("speech", "speech"), ("mouse", "keyboard"), ("presentation", "presentation"), ("formatting", "formatting")] {
        assert!(matches!(settings_at(&format!("--settings-{key}")), Some(What::SettingsAt(at)) if at == category), "{key}");
    }
    assert!(settings_at("--settings-nothing").is_none());
}

/// Or GTK 4.14 writes to freed memory when the next text is selected.
#[test]
fn a_window_that_closes_leaves_no_text_of_its_own_selected() {
    testing::with_toolkit(|| {
        let text = gtk::Label::builder().label("Updating Auri").selectable(true).build();
        let window = gtk::Window::builder().child(&text).build();
        window.present();
        let selection = gtk::prelude::WidgetExt::display(&window).primary_clipboard();
        text.grab_focus();
        text.select_region(0, -1);
        assert!(selection.content().is_some(), "a text that is selected is the selection");
        window.destroy();
        assert!(selection.content().is_none(), "GTK clears the selection of a window that closes");
        // The focus is given back a moment after a window became active: this one was closed before that.
        focus_again(&window);
        assert!(selection.content().is_none(), "nothing is selected in a window that is closed");
    });
}
