//! NVDA's Select Synthesizer dialog: what speaks, and with it what NVDA's
//! dialog had beside it, the audio output and whether other programs are
//! made quieter; with Speech Dispatcher, which of its output modules.
//!
//! OK changes the synthesizer at once, whatever the settings window waits
//! with. One that cannot be loaded is told, everything is as it was, and
//! the dialog stays for another choice.

use crate::link::Failure;
use crate::settings::controls::{self, Control};
use crate::{dialogs, settings, Ctx};
use auri_i18n::{Message, Ui};
use auri_protocol::{method, ConfigDescription, SettingInfo, SynthesizerChosen};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::Cell;
use std::rc::Rc;
use std::time::Duration;

/// The setting that says what speaks, and the category it is in.
pub const KEY: &str = "speech.synthesizer";
pub const CATEGORY: &str = "speech";
/// The settings of the dialog, in its order.
const ASKED: [&str; 4] = [KEY, "speech.module", "speech.output_device", "speech.audio_ducking"];
/// How long Auri may take to answer: longer than it waits for a synthesizer to start.
const ANSWER_WITHIN: Duration = Duration::from_secs(25);

/// The dialog, while it is open. Its handlers hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    controls: Vec<Control>,
    settings: Vec<SettingInfo>,
    /// Auri was told the choice and has not answered yet: it is not told again.
    choosing: Cell<bool>,
}

fn close(ctx: &Rc<Ctx>) {
    let open = ctx.synthesizer.borrow_mut().take();
    if let Some(win) = open {
        win.window.destroy();
    }
}

/// Open the dialog, over the settings window where that one asks for it.
pub fn open(ctx: &Rc<Ctx>, description: &ConfigDescription, parent: Option<&gtk::Window>) {
    if let Some(win) = ctx.synthesizer.borrow().as_ref() {
        crate::front::bring(&win.window);
        ctx.close_menu();
        return;
    }
    let title = ctx.text(Ui::SelectSynthesizer);
    let window =
        gtk::Window::builder().application(&ctx.app).title(title.as_str()).resizable(false).accessible_role(gtk::AccessibleRole::Dialog).build();
    if let Some(parent) = parent {
        window.set_modal(true);
        window.set_transient_for(Some(parent));
    }
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(10)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    let mut settings: Vec<SettingInfo> = ASKED.iter().filter_map(|key| description.settings.iter().find(|s| s.key == *key).cloned()).collect();
    // The dialog says itself what is chosen here: only its name is read, as NVDA's.
    settings.iter_mut().filter(|s| s.key == KEY).for_each(|s| s.description.clear());
    let (mut made, mut rows) = (Vec::new(), Vec::new());
    for setting in &settings {
        made.push(controls::make(ctx, setting, &content));
        rows.extend(content.last_child().map(|row| (setting.key.clone(), row)));
    }
    controls::connect_dependencies(ctx, &made);
    controls::connect_requirements(&made, &rows);
    let closing = dialogs::closing_row();
    let button = |text: String| {
        let button = gtk::Button::builder().label(text.as_str()).build();
        button.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        closing.append(&button);
        button
    };
    let (ok, cancel) = (button(ctx.text(Ui::Ok)), button(ctx.text(Ui::Cancel)));
    content.append(&closing);
    window.set_child(Some(&content));
    window.set_default_widget(Some(&ok));
    let win = Rc::new(Win { ctx: ctx.clone(), window: window.clone(), controls: made, settings, choosing: Cell::new(false) });
    let chosen = dialogs::weakly(&win, Win::choose);
    ok.connect_clicked(move |_| chosen());
    let cancelled = dialogs::weakly(&win, |win| close(&win.ctx));
    cancel.connect_clicked(move |_| cancelled());
    {
        let ctx = Rc::downgrade(ctx);
        window.connect_close_request(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.synthesizer.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
    }
    dialogs::keys_to(&window, &win, Win::key);
    *ctx.synthesizer.borrow_mut() = Some(win.clone());
    window.present();
    if let Some(first) = win.controls.first() {
        first.focus.grab_focus();
    }
    crate::shown(&window);
    // Opened with a key of Auri's, as its menu; over the settings window the toolkit tells the focus itself.
    if parent.is_none() {
        crate::opened_by_a_key(&window);
    }
    ctx.close_menu();
}

impl Win {
    #[cfg(test)]
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        // A list that a drop-down opened has its own Escape.
        let in_popup = gtk::prelude::GtkWindowExt::focus(&self.window).is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        if key == gdk::Key::Escape && !in_popup {
            close(&self.ctx);
        } else if key == gdk::Key::F1 {
            crate::help::show(&self.ctx, Some(&self.window), Some(KEY), false);
        } else if dialogs::enter_is_ok(&self.window, key, state) {
            self.choose();
        } else {
            return glib::Propagation::Proceed;
        }
        glib::Propagation::Stop
    }

    /// The name of the synthesizer that is chosen in the dialog.
    fn chosen_name(&self) -> String {
        let chosen = self.controls.iter().find(|c| c.key == KEY).map(|c| (c.read)()).unwrap_or_default();
        let named = self.settings.iter().find(|s| s.key == KEY).and_then(|s| s.choices.iter().find(|c| Some(c.id.as_str()) == chosen.as_str()));
        named.map(|c| c.label.clone()).unwrap_or_default()
    }

    /// OK: Auri changes to the synthesizer. The one that speaks already is
    /// told too, as NVDA loads it again: it may have failed before.
    fn choose(self: &Rc<Self>) {
        if self.choosing.replace(true) {
            return;
        }
        let values: serde_json::Map<String, Value> =
            self.controls.iter().filter_map(|c| if c.key == KEY { Some((c.read)()) } else { c.changed() }.map(|v| (c.key.clone(), v))).collect();
        let win = self.clone();
        self.ctx.link.call_within(
            method::SYNTHESIZER_CHOOSE,
            json!({ "values": values }),
            ANSWER_WITHIN,
            move |chosen: Result<SynthesizerChosen, Failure>| {
                win.choosing.set(false);
                match chosen {
                    Err(failure) => win.ctx.failed(Some(&win.window), failure),
                    // A value was refused: the dialog stays with what is in it.
                    Ok(SynthesizerChosen { done, .. }) if !done.applied => settings::report(&win.ctx, Some(&win.window), &done, &win.settings),
                    Ok(SynthesizerChosen { loaded: false, .. }) => {
                        let text = auri_i18n::text(win.ctx.language.get(), &Message::SynthesizerNotLoaded { name: &win.chosen_name() });
                        dialogs::tell(&win.ctx.app, Some(&win.window), &win.ctx.text(Ui::SynthesizerError), &text, &win.ctx.text(Ui::Ok), || {});
                    }
                    // The settings window follows first: it has the focus again as the dialog closes.
                    Ok(SynthesizerChosen { done, .. }) => {
                        let ctx = win.ctx.clone();
                        settings::synthesizer_chosen(&ctx.clone(), move || {
                            close(&ctx);
                            settings::report(&ctx, None, &done, &win.settings);
                        });
                    }
                }
            },
        );
    }
}

/// The synthesizer in the settings window, as NVDA's speech settings show
/// it: its name, to be read, and a button that opens the dialog.
pub fn shown(ctx: &Rc<Ctx>, window: &gtk::Window, setting: &SettingInfo, panel: &gtk::Box) -> Control {
    let label = setting.choices.iter().find(|c| Some(c.id.as_str()) == setting.value.as_str()).map(|c| c.label.clone()).unwrap_or_default();
    let named = gtk::Entry::builder().text(label.as_str()).editable(false).build();
    controls::name(&named, &SettingInfo { description: String::new(), ..setting.clone() });
    controls::labelled(panel, setting, &named);
    let text = ctx.text(Ui::ChangeSynthesizer);
    let change = gtk::Button::builder().label(text.as_str()).build();
    change.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
    if let Some(row) = named.parent().and_downcast::<gtk::Box>() {
        row.append(&change);
    }
    let (ctx, window) = (Rc::downgrade(ctx), window.downgrade());
    change.connect_clicked(move |_| {
        let (Some(ctx), window) = (ctx.upgrade(), window.clone()) else { return };
        // From what Auri says now: the window may have been open for long.
        ctx.clone().link.call("config.describe", Value::Null, move |described: Result<ConfigDescription, Failure>| match described {
            Ok(description) => open(&ctx, &description, window.upgrade().as_ref()),
            Err(failure) => ctx.failed(window.upgrade().as_ref(), failure),
        });
    });
    let value = setting.value.clone();
    controls::control(setting, &named, move || value.clone())
}

/// Give the focus to the button that opens the dialog, of the control [`shown`] made.
pub fn focus_change(control: &Control) {
    if let Some(change) = control.focus.next_sibling() {
        change.grab_focus();
    }
}

#[cfg(test)]
#[path = "synthesizer_tests.rs"]
mod tests;
