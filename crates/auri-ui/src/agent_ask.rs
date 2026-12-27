//! What Auri Agent asks the user while it works: whether a step may be
//! done, or a question of its own (which of these, what to type).
//!
//! The window comes up over the application the agent works in; once it
//! is answered it goes, and the agent waits until that application is in
//! front again before it goes on. Closed without an answer, a step is not
//! allowed and a question is not answered. When Auri waits for the answer
//! no more (nobody answered in time, the task was stopped) the window goes:
//! one that stayed would take an answer nothing comes of.

use crate::agent::{SLACK, WAIT};
use crate::link::{Failure, Link};
use crate::{addon_dialog, Ctx};
use auri_i18n::{agent_ui, AgentUi};
use auri_protocol::{method, AddonDialog, AddonDialogKind, AgentAnswer, AgentQuestion, AgentState};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;

/// The answers to a step that waits, as Auri takes them.
const ALLOW: usize = 0;
const ALLOW_TASK: usize = 1;
const DENY: usize = 2;

/// A question that is shown.
pub(crate) struct Shown {
    /// Answered or closed: there is nothing to take away any more.
    over: Rc<Cell<bool>>,
    /// Take the window away with no answer given.
    withdraw: Box<dyn Fn()>,
}

/// Ask Auri what waits for the user's word, and ask it.
pub fn open(ctx: &Rc<Ctx>) {
    let ctx = ctx.clone();
    // Only the question: none of what was said.
    ctx.link.clone().call(method::AGENT_STATE, json!({ "no_entries": true }), move |state: Result<AgentState, Failure>| match state {
        Ok(state) => {
            if let Some(question) = state.question {
                let id = question.id;
                // Watched over a connection of its own: a request that waits would hold up every other one.
                watch(Link::start(|_| {}), id, state.revision, Rc::new(show(&ctx, question)));
            }
        }
        Err(failure) => crate::not_shown(&ctx, failure),
    });
}

/// Take the window of the question `id` away once Auri waits for its answer no more.
fn watch(link: Link, id: u64, revision: u64, shown: Rc<Shown>) {
    let asked = json!({ "no_entries": true, "revision": revision, "wait_ms": WAIT.as_millis() as u64 });
    let next = link.clone();
    link.call_within(method::AGENT_STATE, asked, WAIT + SLACK, move |state: Result<AgentState, Failure>| {
        if shown.over.get() {
            return;
        }
        match state {
            Ok(state) if state.question.as_ref().is_some_and(|question| question.id == id) => watch(next, id, state.revision, shown),
            Ok(_) => (shown.withdraw)(),
            // Auri did not answer: the window stays, as the question may.
            Err(_) => {}
        }
    });
}

fn answer(ctx: &Ctx, answer: AgentAnswer) {
    ctx.link.call(method::AGENT_ANSWER, serde_json::to_value(answer).unwrap_or(Value::Null), |_: Result<Value, Failure>| {});
}

pub(crate) fn show(ctx: &Rc<Ctx>, question: AgentQuestion) -> Shown {
    let words = |text| agent_ui(ctx.language.get(), text);
    if question.approval {
        return approval(ctx, question);
    }
    let (asker, id) = (ctx.clone(), question.id);
    let (over, withdrawn) = (Rc::new(Cell::new(false)), Rc::new(Cell::new(false)));
    let (ended, taken_away) = (over.clone(), withdrawn.clone());
    let asked = AddonDialog {
        id,
        title: words(AgentUi::QuestionTitle),
        text: question.text,
        kind: if question.choices.is_empty() { AddonDialogKind::Prompt } else { AddonDialogKind::Choice },
        items: question.choices,
        secret: question.secret,
        ..AddonDialog::default()
    };
    let window = addon_dialog::entry_with(ctx, &asked.title, &asked, move |text, item| {
        ended.set(true);
        // Taken away: Auri waits for no answer, and is given none.
        if !taken_away.get() {
            answer(&asker, AgentAnswer { id, choice: item.and_then(|item| usize::try_from(item).ok()), text });
        }
    })
    .downgrade();
    let withdraw = Box::new(move || {
        withdrawn.set(true);
        if let Some(window) = window.upgrade() {
            window.close();
        }
    });
    Shown { over, withdraw }
}

/// Whether a step may be done: Allow, Allow all steps of this task, Deny.
/// Deny has the focus, and Escape and closing the window deny: a key
/// pressed as the window comes up allows nothing.
fn approval(ctx: &Rc<Ctx>, question: AgentQuestion) -> Shown {
    let words = |text| agent_ui(ctx.language.get(), text);
    let title = words(AgentUi::ApprovalTitle);
    let window =
        gtk::Window::builder().application(&ctx.app).title(title.as_str()).resizable(false).accessible_role(gtk::AccessibleRole::AlertDialog).build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    let label = gtk::Label::builder().label(question.text.as_str()).wrap(true).max_width_chars(60).xalign(0.0).build();
    all.append(&label);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    // Answered once: by a button with its answer, by anything else with Deny.
    let given = Rc::new(Cell::new(false));
    let give: Rc<dyn Fn(usize)> = {
        let (ctx, window, given, id) = (ctx.clone(), window.downgrade(), given.clone(), question.id);
        Rc::new(move |choice: usize| {
            if given.replace(true) {
                return;
            }
            answer(&ctx, AgentAnswer { id, choice: Some(choice), text: None });
            if let Some(window) = window.upgrade() {
                window.destroy();
            }
        })
    };
    let mut deny = None;
    for (choice, text) in [(ALLOW, AgentUi::Allow), (ALLOW_TASK, AgentUi::AllowTask), (DENY, AgentUi::Deny)] {
        let text = words(text);
        let button = gtk::Button::with_mnemonic(&text);
        button.update_property(&[gtk::accessible::Property::Label(text.replace('_', "").as_str())]);
        // What is asked is said with the button that has the focus.
        button.update_relation(&[gtk::accessible::Relation::DescribedBy(&[label.upcast_ref()])]);
        let give = give.clone();
        button.connect_clicked(move |_| give(choice));
        buttons.append(&button);
        if choice == DENY {
            deny = Some(button);
        }
    }
    all.append(&buttons);
    window.set_child(Some(&all));
    {
        let give = give.clone();
        window.connect_close_request(move |_| {
            give(DENY);
            glib::Propagation::Proceed
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    keys.connect_key_pressed(move |_, key, _, _| {
        if key == gdk::Key::Escape {
            give(DENY);
            return glib::Propagation::Stop;
        }
        glib::Propagation::Proceed
    });
    window.add_controller(keys);
    window.present();
    if let Some(deny) = deny {
        deny.grab_focus();
    }
    crate::shown(&window);
    let (over, window) = (given.clone(), window.downgrade());
    let withdraw = Box::new(move || {
        // No answer goes to Auri: it waits for none.
        given.set(true);
        if let Some(window) = window.upgrade() {
            window.destroy();
        }
    });
    Shown { over, withdraw }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn find(ctx: &Ctx, title: &str) -> Option<gtk::Window> {
        ctx.app.windows().into_iter().find(|w| w.title().as_deref() == Some(title))
    }

    fn buttons(window: &gtk::Window) -> Vec<gtk::Button> {
        crate::testing::everything_in(window).iter().filter_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::Button>().ok())).collect()
    }

    #[test]
    fn a_step_is_allowed_by_its_button_and_denied_by_closing_the_window() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let step = |id| AgentQuestion {
                id,
                approval: true,
                text: "Auri Agent asks to do a step.\nActivate \"Delete\" (button)".into(),
                ..Default::default()
            };
            let answered = || crate::testing::calls(&asked);
            let answer = method::AGENT_ANSWER.to_string();
            let title = agent_ui(ctx.language.get(), AgentUi::ApprovalTitle);

            let _ = show(&ctx, step(1));
            let window = find(&ctx, &title).expect("the question");
            let all = buttons(&window);
            assert_eq!(all.len(), 3);
            all[0].emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 1, "choice": 0, "text": null }))]);

            let _ = show(&ctx, step(2));
            buttons(&find(&ctx, &title).expect("the question again"))[1].emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 2, "choice": 1, "text": null }))]);

            // Closed: denied, once.
            let _ = show(&ctx, step(3));
            let window = find(&ctx, &title).expect("the third");
            let widgets = crate::testing::everything_in(&window);
            window.close();
            drop(window);
            assert_eq!(answered(), [(answer, json!({ "id": 3, "choice": 2, "text": null }))]);
            assert_eq!(crate::testing::left_alive(&widgets), Vec::<String>::new());
        });
    }

    /// Auri gave up waiting (or the task was stopped): the window goes, and no answer is sent for it.
    #[test]
    fn a_question_auri_waits_for_no_more_is_taken_away_unanswered() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let waits_for = |id: Option<u64>| {
                let question = id.map(|id| json!({ "id": id, "approval": true, "text": "" }));
                Ok(json!({ "enabled": true, "provider": "", "model": "", "revision": 9, "conversation": 0, "last": 0, "entries": [], "working": true, "question": question }))
            };
            let titles = [agent_ui(ctx.language.get(), AgentUi::ApprovalTitle), agent_ui(ctx.language.get(), AgentUi::QuestionTitle)];
            let questions = [
                AgentQuestion { id: 7, approval: true, text: "Activate \"Delete\"".into(), ..Default::default() },
                AgentQuestion { id: 7, text: "Which file?".into(), ..Default::default() },
            ];
            for (title, question) in titles.iter().zip(questions) {
                let (link, watched) = Link::recording();
                watch(link, 7, 3, Rc::new(show(&ctx, question)));
                let first = watched.try_recv().expect("it watches");
                assert_eq!((first.method(), first.params()["no_entries"].clone(), first.params()["revision"].clone()), (method::AGENT_STATE, json!(true), json!(3)));
                // Still waited for: the window stays, and is watched on.
                first.answer(waits_for(Some(7)));
                assert!(find(&ctx, title).is_some());
                // Another question waits now: this one is over.
                watched.try_recv().expect("it watches on").answer(waits_for(Some(8)));
                assert!(find(&ctx, title).is_none(), "{title}");
                assert!(watched.try_recv().is_err(), "a window that is gone is watched no more");
                assert!(crate::testing::calls(&asked).is_empty(), "no answer is sent for it");
            }
            // One the user answered is not watched on.
            let (link, watched) = Link::recording();
            watch(link, 9, 0, Rc::new(show(&ctx, AgentQuestion { id: 9, approval: true, ..Default::default() })));
            buttons(&find(&ctx, &titles[0]).expect("the question"))[0].emit_clicked();
            watched.try_recv().expect("it watched").answer(waits_for(None));
            assert!(watched.try_recv().is_err());
            assert_eq!(crate::testing::calls(&asked).len(), 1);
        });
    }

    #[test]
    fn a_question_is_answered_with_what_was_typed_or_with_the_choice() {
        crate::testing::with_toolkit(|| {
            let (ctx, asked) = crate::testing::interface();
            let answered = || crate::testing::calls(&asked);
            let answer = method::AGENT_ANSWER.to_string();
            let title = agent_ui(ctx.language.get(), AgentUi::QuestionTitle);
            let ok = |window: &gtk::Window| {
                buttons(window).into_iter().find(|b| b.label().as_deref() == Some(ctx.text(auri_i18n::Ui::Ok).as_str())).expect("OK")
            };

            let _ = show(&ctx, AgentQuestion { id: 4, text: "Which file?".into(), ..Default::default() });
            let window = find(&ctx, &title).expect("the question");
            let entry = crate::testing::everything_in(&window)
                .iter()
                .find_map(|(_, w)| w.upgrade().and_then(|w| w.downcast::<gtk::Entry>().ok()))
                .expect("the field");
            entry.set_text("notes.txt");
            ok(&window).emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 4, "choice": null, "text": "notes.txt" }))]);

            let _ = show(&ctx, AgentQuestion { id: 5, text: "Which one?".into(), choices: vec!["First".into(), "Second".into()], ..Default::default() });
            let window = find(&ctx, &title).expect("the choice");
            ok(&window).emit_clicked();
            assert_eq!(answered(), [(answer.clone(), json!({ "id": 5, "choice": 0, "text": null }))]);

            // Closed: no answer.
            let _ = show(&ctx, AgentQuestion { id: 6, text: "Which file?".into(), ..Default::default() });
            find(&ctx, &title).expect("the last").close();
            assert_eq!(answered(), [(answer, json!({ "id": 6, "choice": null, "text": null }))]);
        });
    }
}
