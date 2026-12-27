//! What an add-on asks the user: a question with a few buttons, a line of
//! text, or one of a list (NVDA's message dialog and its simple entry and
//! choice dialogs, which add-ons open there).
//!
//! The words are the add-on's; the window is Auri's, and says in its title
//! whose question it is. The answer goes back to Auri, which tells the
//! add-on. A window that is closed answers that nothing was chosen.

use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::Ui;
use auri_protocol::{method, AddonDialog, AddonDialogAnswer, AddonDialogKind};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::Value;
use std::cell::Cell;
use std::rc::Rc;

/// Ask Auri what the add-on asks, and ask it.
pub fn open(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    ctx.link.clone().call(method::ADDONS_DIALOG, Value::Null, move |asked: Result<AddonDialog, Failure>| match asked {
        Ok(asked) => show(&ctx, asked),
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

fn answer(ctx: &Ctx, answer: AddonDialogAnswer) {
    ctx.link.call(method::ADDONS_DIALOG_ANSWER, serde_json::to_value(answer).unwrap_or(Value::Null), |_: Result<Value, Failure>| {});
}

/// The title of the window: the add-on's, and the add-on's name after it.
pub(crate) fn title_of(asked: &AddonDialog) -> String {
    if asked.addon.is_empty() || asked.title.contains(&asked.addon) {
        asked.title.clone()
    } else {
        format!("{} - {}", asked.title, asked.addon)
    }
}

pub(crate) fn show(ctx: &Rc<Ctx>, asked: AddonDialog) {
    let (id, title) = (asked.id, title_of(&asked));
    if asked.kind != AddonDialogKind::Question {
        return entry(ctx, &title, asked);
    }
    let asker = ctx.clone();
    // Enter gives the first button; Escape and closing the window give none.
    dialogs::ask(&ctx.app, None, &title, &asked.text, &asked.buttons, (0, usize::MAX), move |which| {
        let button = u32::try_from(which).ok().filter(|_| which != usize::MAX);
        answer(&asker, AddonDialogAnswer { id, button, ..AddonDialogAnswer::default() });
    });
}

/// What the user enters or chooses in.
enum Field {
    Text(gtk::Entry),
    Secret(gtk::PasswordEntry),
    List(gtk::ListBox),
}

impl Field {
    fn widget(&self) -> gtk::Widget {
        match self {
            Field::Text(entry) => entry.clone().upcast(),
            Field::Secret(entry) => entry.clone().upcast(),
            Field::List(list) => list.clone().upcast(),
        }
    }

    /// The text entered, or the item chosen.
    fn read(&self) -> (Option<String>, Option<u32>) {
        match self {
            Field::Text(entry) => (Some(entry.text().to_string()), None),
            Field::Secret(entry) => (Some(entry.text().to_string()), None),
            Field::List(list) => (None, list.selected_row().and_then(|row| u32::try_from(row.index()).ok())),
        }
    }
}

/// A line of text, or one of a list, with OK and Cancel.
fn entry(ctx: &Rc<Ctx>, title: &str, asked: AddonDialog) {
    let (asker, id) = (ctx.clone(), asked.id);
    let _ = entry_with(ctx, title, &asked, move |text, item| answer(&asker, AddonDialogAnswer { id, button: None, text, item }));
}

/// The window of [`entry`], for whoever asks: `answered` is given once what
/// was entered or chosen, or nothing when the window was closed or cancelled.
/// The window is given back, for one who may close it.
pub(crate) fn entry_with(
    ctx: &Rc<Ctx>,
    title: &str,
    asked: &AddonDialog,
    answered: impl Fn(Option<String>, Option<u32>) + 'static,
) -> gtk::Window {
    let window = gtk::Window::builder().application(&ctx.app).title(title).resizable(false).accessible_role(gtk::AccessibleRole::Dialog).build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    // What is asked is the name of the field: without a text, the title is.
    let words = if asked.text.is_empty() { asked.title.as_str() } else { asked.text.as_str() };
    let label = gtk::Label::builder().label(words).wrap(true).max_width_chars(60).xalign(0.0).build();
    all.append(&label);
    let field = match asked.kind {
        AddonDialogKind::Choice => {
            let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).activate_on_single_click(false).build();
            for item in &asked.items {
                let text = gtk::Label::builder().label(item.as_str()).xalign(0.0).build();
                let row = gtk::ListBoxRow::builder().child(&text).build();
                row.update_property(&[gtk::accessible::Property::Label(item.as_str())]);
                list.append(&row);
            }
            list.select_row(list.row_at_index(0).as_ref());
            let scrolled = gtk::ScrolledWindow::builder().child(&list).min_content_height(220).min_content_width(360).build();
            all.append(&scrolled);
            Field::List(list)
        }
        _ if asked.secret => {
            let entry = gtk::PasswordEntry::builder().width_chars(40).build();
            all.append(&entry);
            Field::Secret(entry)
        }
        _ => {
            let entry = gtk::Entry::builder().text(asked.value.as_str()).width_chars(40).build();
            all.append(&entry);
            Field::Text(entry)
        }
    };
    let widget = field.widget();
    widget.update_property(&[gtk::accessible::Property::Label(words)]);
    widget.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    let button = |words: String| {
        let b = gtk::Button::builder().label(words.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(words.as_str())]);
        buttons.append(&b);
        b
    };
    let (ok, cancel) = (button(ctx.text(Ui::Ok)), button(ctx.text(Ui::Cancel)));
    all.append(&buttons);
    window.set_child(Some(&all));
    window.set_default_widget(Some(&ok));

    // Answered once: by OK with what the field holds, by anything else with nothing.
    let give: Rc<dyn Fn(bool)> = {
        let (window, field, given) = (window.downgrade(), field, Cell::new(false));
        Rc::new(move |chosen: bool| {
            if given.replace(true) {
                return;
            }
            let (text, item) = if chosen { field.read() } else { (None, None) };
            answered(text, item);
            if let Some(window) = window.upgrade() {
                window.destroy();
            }
        })
    };
    {
        let give = give.clone();
        ok.connect_clicked(move |_| give(true));
    }
    {
        let give = give.clone();
        cancel.connect_clicked(move |_| give(false));
    }
    if let Some(list) = widget.downcast_ref::<gtk::ListBox>() {
        let give = give.clone();
        list.connect_row_activated(move |_, _| give(true));
    }
    {
        let give = give.clone();
        window.connect_close_request(move |_| {
            give(false);
            glib::Propagation::Proceed
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(window) = window.upgrade() else { return glib::Propagation::Proceed };
            if key == gdk::Key::Escape {
                give(false);
                return glib::Propagation::Stop;
            }
            // Enter is OK everywhere but on a button, which it presses.
            if dialogs::enter_is_ok(&window, key, state) {
                give(true);
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.present();
    widget.grab_focus();
    crate::shown(&window);
    window
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn find(ctx: &Ctx, title: &str) -> Option<gtk::Window> {
        ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title))
    }

    fn button(window: &gtk::Window, label: &str) -> gtk::Button {
        crate::testing::everything_in(window)
            .iter()
            .find_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::Button>().ok()).filter(|b| b.label().as_deref() == Some(label)))
            .unwrap_or_else(|| panic!("no button {label}"))
    }

    fn the<T: IsA<gtk::Widget>>(window: &gtk::Window) -> T {
        crate::testing::everything_in(window).iter().find_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<T>().ok())).expect("the field")
    }

    #[test]
    fn a_question_of_an_add_on_is_answered_with_its_button_and_with_nothing_when_closed() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let question = |id| AddonDialog {
                id,
                addon: "Clock".into(),
                title: "Sure?".into(),
                text: "Really do it?".into(),
                kind: AddonDialogKind::Question,
                buttons: vec!["Yes".into(), "No".into()],
                ..AddonDialog::default()
            };
            // The window says whose question it is.
            show(&ctx, question(1));
            let window = find(&ctx, "Sure? - Clock").expect("the question");
            button(&window, "No").emit_clicked();
            assert_eq!(crate::testing::calls(&asked), [(method::ADDONS_DIALOG_ANSWER.to_string(), json!({ "id": 1, "button": 1 }))]);
            show(&ctx, question(2));
            find(&ctx, "Sure? - Clock").expect("the question again").close();
            assert_eq!(crate::testing::calls(&asked), [(method::ADDONS_DIALOG_ANSWER.to_string(), json!({ "id": 2 }))]);
            // A title that names the add-on already is left as it is.
            assert_eq!(title_of(&AddonDialog { addon: "Clock".into(), title: "Clock alarm".into(), ..AddonDialog::default() }), "Clock alarm");
        });
    }

    #[test]
    fn a_text_or_an_item_is_given_by_ok_and_nothing_by_cancel() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let ask = |id, kind, secret| AddonDialog {
                id,
                addon: "Clock".into(),
                title: "Alarm".into(),
                text: "What is it called?".into(),
                kind,
                items: vec!["One".into(), "Two".into(), "Three".into()],
                value: "Untitled".into(),
                secret,
                ..AddonDialog::default()
            };
            let (ok, cancel) = (ctx.text(Ui::Ok), ctx.text(Ui::Cancel));
            let answered = || crate::testing::calls(&asked);
            let answer = method::ADDONS_DIALOG_ANSWER.to_string();

            show(&ctx, ask(1, AddonDialogKind::Prompt, false));
            let window = find(&ctx, "Alarm - Clock").expect("the window");
            let entry: gtk::Entry = the(&window);
            assert_eq!(entry.text(), "Untitled");
            entry.set_text("Morning");
            let widgets = crate::testing::everything_in(&window);
            button(&window, &ok).emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 1, "text": "Morning" }))]);
            drop((window, entry));
            // The window that was answered is gone, with all that was in it.
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());

            // What is typed into a field for a secret is not shown, and starts empty.
            show(&ctx, ask(2, AddonDialogKind::Prompt, true));
            let window = find(&ctx, "Alarm - Clock").expect("the window");
            let secret: gtk::PasswordEntry = the(&window);
            assert_eq!(secret.text(), "");
            secret.set_text("hunter2");
            button(&window, &ok).emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 2, "text": "hunter2" }))]);
            drop((window, secret));

            show(&ctx, ask(3, AddonDialogKind::Choice, false));
            let window = find(&ctx, "Alarm - Clock").expect("the window");
            let list: gtk::ListBox = the(&window);
            assert_eq!(list.selected_row().map(|row| row.index()), Some(0));
            list.select_row(list.row_at_index(2).as_ref());
            button(&window, &ok).emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 3, "item": 2 }))]);
            drop((window, list));

            // Cancel, and closing the window: nothing was entered, and it is said once.
            show(&ctx, ask(4, AddonDialogKind::Prompt, false));
            let window = find(&ctx, "Alarm - Clock").expect("the window");
            button(&window, &cancel).emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 4 }))]);
            drop(window);
            show(&ctx, ask(5, AddonDialogKind::Choice, false));
            find(&ctx, "Alarm - Clock").expect("the window").close();
            assert_eq!(answered(), [(answer, json!({ "id": 5 }))]);
        });
    }
}
