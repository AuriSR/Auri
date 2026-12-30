//! The settings window: the categories in a list on the left, the settings
//! of the chosen category on the right, and OK, Cancel and Apply.
//!
//! The window is made from what Auri describes: one control for each
//! setting, of the kind the setting's values need. Nothing about a
//! particular setting is written here, so a setting that is added to Auri
//! appears by itself.

#[path = "settings_controls.rs"]
pub(crate) mod controls;

use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::Ui;
use auri_protocol::{ConfigDescription, ConfigSetResult, Labelled, SettingInfo};
use controls::Control;
use crate::synthesizer;
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// The settings window. The interface holds it while it is open; its handlers hold it weakly.
pub(crate) struct Win {
    ctx: Rc<Ctx>,
    window: gtk::Window,
    list: gtk::ListBox,
    stack: gtk::Stack,
    /// The last control of the window: where Shift+Tab goes from the list.
    last: gtk::Button,
    /// What Auri described last; the panels are made from it.
    description: RefCell<Rc<ConfigDescription>>,
    /// The controls of the panels that were made so far.
    controls: RefCell<Vec<Control>>,
    /// The category that is shown.
    shown: Cell<usize>,
    /// The configuration profile the title names; empty before the first category is shown.
    editing: RefCell<String>,
    /// The profile the settings are changed in now (`None`: the normal
    /// configuration): what the window was opened with, then what the
    /// Configuration Profiles dialog made of it.
    profile: RefCell<Option<String>>,
}

/// Close the window without keeping anything.
pub fn close(ctx: &Rc<Ctx>) {
    let open = ctx.settings.borrow_mut().take();
    if let Some(win) = open {
        win.window.destroy();
    }
}

/// Tell the user what Auri found wrong, if anything. `settings` gives the
/// words for the settings the problems name.
pub fn report(ctx: &Rc<Ctx>, parent: Option<&gtk::Window>, done: &ConfigSetResult, settings: &[SettingInfo]) {
    if done.problems.is_empty() {
        return;
    }
    let description = settings;
    let lines: Vec<String> = done
        .problems
        .iter()
        .map(|p| match description.iter().find(|s| s.key == p.key) {
            Some(s) => {
                let category = auri_i18n::setting_category_name(ctx.language.get(), &s.category);
                ctx.text(Ui::InvalidSetting { category: &category, setting: &s.label, problem: &p.message })
            }
            None if p.key.is_empty() => p.message.clone(),
            None => format!("{}: {}", p.key, p.message),
        })
        .collect();
    let title = if done.applied { ctx.text(Ui::Error) } else { ctx.text(Ui::InvalidConfiguration) };
    dialogs::tell(&ctx.app, parent, &title, &lines.join("\n"), &ctx.text(Ui::Ok), || {});
}

/// The Configuration Profiles dialog changed which profile is edited: the
/// settings window, when it is open, learns which, for its title and for what
/// is said at the next change of category, where NVDA reads it.
pub fn follow_profile(ctx: &Rc<Ctx>) {
    let Some(win) = ctx.settings.borrow().as_ref().map(Rc::downgrade) else { return };
    ctx.link.call("config.describe", Value::Null, move |described: Result<ConfigDescription, Failure>| {
        if let (Ok(d), Some(win)) = (described, win.upgrade()) {
            *win.profile.borrow_mut() = d.profile;
        }
    });
}

/// Another synthesizer was chosen: the settings window, when it is open,
/// shows the voice settings of that one, which are its own. `then` is run
/// when it does.
pub fn synthesizer_chosen(ctx: &Rc<Ctx>, then: impl FnOnce() + 'static) {
    let Some(win) = ctx.settings.borrow().as_ref().map(Rc::downgrade) else { return then() };
    ctx.link.call("config.describe", Value::Null, move |described: Result<ConfigDescription, Failure>| {
        if let (Ok(d), Some(win)) = (described, win.upgrade()) {
            win.renew(d, synthesizer::CATEGORY);
        }
        then();
    });
}

pub fn open(ctx: &Rc<Ctx>, description: ConfigDescription) {
    open_at(ctx, description, None);
}

/// Open the settings window on the category `start` (its `id`), or on the first.
pub fn open_at(ctx: &Rc<Ctx>, description: ConfigDescription, start: Option<&str>) {
    // Asked for while it is open: the window that is there comes to the front.
    if let Some(win) = ctx.settings.borrow().as_ref() {
        crate::front::bring(&win.window);
        ctx.close_menu();
        return;
    }
    // A category there was once is asked for by the one its settings are in now.
    let first = start.map(auri_i18n::setting_category_home).and_then(|id| description.categories.iter().position(|c| c.id == id)).unwrap_or(0);
    let window = gtk::Window::builder().application(&ctx.app).default_width(760).default_height(520).build();
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).build();
    let categories = ctx.text(Ui::Categories);
    list.update_property(&[gtk::accessible::Property::Label(categories.trim_end_matches(':'))]);
    for category in &description.categories {
        let row = gtk::ListBoxRow::new();
        row.set_child(Some(
            &gtk::Label::builder().label(category.label.as_str()).xalign(0.0).margin_start(8).margin_end(8).margin_top(4).margin_bottom(4).build(),
        ));
        row.update_property(&[gtk::accessible::Property::Label(category.label.as_str())]);
        list.append(&row);
    }
    let stack = gtk::Stack::builder().hexpand(true).vexpand(true).build();
    let left = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).build();
    left.append(&gtk::Label::builder().label(categories.as_str()).xalign(0.0).build());
    left.append(&list);
    let middle = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).vexpand(true).build();
    middle.append(&left);
    middle.append(&stack);
    let buttons = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    let button = |text: String| {
        let b = gtk::Button::builder().label(text.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        buttons.append(&b);
        b
    };
    let (ok, cancel, apply) = (button(ctx.text(Ui::Ok)), button(ctx.text(Ui::Cancel)), button(ctx.text(Ui::Apply)));
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    all.append(&middle);
    all.append(&buttons);
    window.set_child(Some(&all));

    let profile = RefCell::new(description.profile.clone());
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window: window.clone(),
        list: list.clone(),
        stack,
        last: apply.clone(),
        description: RefCell::new(Rc::new(description)),
        controls: RefCell::new(Vec::new()),
        shown: Cell::new(usize::MAX),
        editing: RefCell::new(String::new()),
        profile,
    });
    {
        let weak = Rc::downgrade(&win);
        list.connect_row_selected(move |_, row| {
            if let (Some(row), Some(win)) = (row, weak.upgrade()) {
                win.show(row.index().max(0) as usize);
            }
        });
    }
    let saved = dialogs::weakly(&win, |win| win.save(true));
    ok.connect_clicked(move |_| saved());
    let applied = dialogs::weakly(&win, |win| win.save(false));
    apply.connect_clicked(move |_| applied());
    {
        let ctx = Rc::downgrade(ctx);
        cancel.connect_clicked(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                close(&ctx);
            }
        });
    }
    {
        let ctx = Rc::downgrade(ctx);
        window.connect_close_request(move |_| {
            if let Some(ctx) = ctx.upgrade() {
                ctx.settings.borrow_mut().take();
            }
            glib::Propagation::Proceed
        });
    }
    dialogs::keys_to(&window, &win, |win, key, state| win.key(key, state));
    *ctx.settings.borrow_mut() = Some(win.clone());
    // The category asked for (or the first) is chosen and the list has the focus.
    if let Some(first) = list.row_at_index(first as i32) {
        list.select_row(Some(&first));
        window.present();
        first.grab_focus();
    } else {
        window.present();
    }
    crate::shown(&window);
    ctx.close_menu();
}

impl Win {
    /// Show the settings of the category at `index`, making its controls
    /// when it is shown for the first time.
    fn show(self: &Rc<Self>, index: usize) {
        let description = self.description.borrow().clone();
        let Some(category) = description.categories.get(index) else { return };
        if self.stack.child_by_name(&category.id).is_none() {
            self.make(&description, category);
        }
        self.stack.set_visible_child_name(&category.id);
        self.shown.set(index);
        // NVDA's title names the profile the settings are changed in; a
        // category that is the whole of Auri's is the normal configuration's.
        let base_only = description.base_only_categories.contains(&category.id);
        let profile = self.profile.borrow().clone().filter(|_| !base_only);
        let label = profile.clone().unwrap_or_else(|| auri_i18n::normal_configuration(self.ctx.language.get()).to_string());
        self.window.set_title(Some(&self.ctx.text(Ui::SettingsTitle { category: &category.label, profile: &label })));
        // Another profile than the category before: Auri says which, as NVDA does. Nothing on the first.
        let before = self.editing.replace(label.clone());
        if !before.is_empty() && before != label {
            self.ctx.link.call("profiles.say-editing", json!({ "profile": profile }), |_: Result<Value, Failure>| {});
        }
    }

    /// Make the panel of `category`, with a control for each of its settings.
    fn make(self: &Rc<Self>, description: &ConfigDescription, category: &Labelled) {
        let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).build();
        panel.update_property(&[gtk::accessible::Property::Label(category.label.as_str())]);
        let mut rows = Vec::new();
        // The settings of a group are in a frame that has the group's name.
        let mut group: Option<(&str, gtk::Box)> = None;
        for setting in description.settings.iter().filter(|s| s.category == category.id) {
            let within = match &group {
                _ if setting.group.is_empty() => {
                    group = None;
                    panel.clone()
                }
                Some((name, inside)) if *name == setting.group => inside.clone(),
                _ => {
                    let inside = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(10).margin_start(8).margin_end(8).margin_top(6).margin_bottom(8).build();
                    panel.append(&gtk::Frame::builder().label(setting.group.as_str()).child(&inside).build());
                    group = Some((&setting.group, inside.clone()));
                    inside
                }
            };
            let control = match setting.key.as_str() {
                synthesizer::KEY => synthesizer::shown(&self.ctx, &self.window, setting, &within),
                _ => controls::make(&self.ctx, setting, &within),
            };
            // What the control was put into the panel as: what a setting it requires greys out or hides.
            if let Some(row) = within.last_child() {
                rows.push((setting.key.clone(), row));
            }
            self.controls.borrow_mut().push(control);
        }
        if category.id == "remote" {
            crate::remote::forget_button(&self.ctx, &self.window, &panel);
        }
        // Auri Agent: the API key of the provider chosen, which follows the choice.
        if let Some(provider) = self.controls.borrow().iter().find(|c| category.id == "agent" && c.key == "agent.provider") {
            let connect = Rc::new(|| crate::link::Link::start(|_| {}));
            let follow = crate::agent_settings::key_controls(&self.ctx, connect, &self.window, &panel, provider.read.clone());
            provider.on_change(follow);
        }
        let scrolled = gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).child(&panel).build();
        self.stack.add_named(&scrolled, Some(&category.id));
        controls::connect_dependencies(&self.ctx, &self.controls.borrow());
        controls::connect_requirements(&self.controls.borrow(), &rows);
    }

    /// Make the panel of the category `id` anew from what Auri says now,
    /// if it was made. What was changed in it and not applied yet is still
    /// changed, but for what goes with the synthesizer: another has other voices.
    fn renew(self: &Rc<Self>, mut fresh: ConfigDescription, id: &str) {
        let (of_it, others): (Vec<Control>, Vec<Control>) = self.controls.take().into_iter().partition(|c| c.category == id);
        *self.controls.borrow_mut() = others;
        // What Auri has where the panel is to show what was changed.
        let mut had: Vec<(String, Value)> = Vec::new();
        for control in &of_it {
            let Some(setting) = fresh.settings.iter_mut().find(|s| s.key == control.key) else { continue };
            let own = setting.depends_on.iter().any(|key| key == synthesizer::KEY);
            if let Some(changed) = control.changed().filter(|_| !own && *control.original.borrow() == setting.value) {
                had.push((control.key.clone(), std::mem::replace(&mut setting.value, changed)));
            }
        }
        let fresh = Rc::new(fresh);
        *self.description.borrow_mut() = fresh.clone();
        let (Some(panel), Some(category)) = (self.stack.child_by_name(id), fresh.categories.iter().find(|c| c.id == id)) else { return };
        let shown = self.stack.visible_child_name().is_some_and(|name| name == id);
        let focused = gtk::prelude::GtkWindowExt::focus(&self.window).is_some_and(|w| w.is_ancestor(&panel));
        self.stack.remove(&panel);
        self.make(&fresh, category);
        if shown {
            self.stack.set_visible_child_name(id);
        }
        for control in self.controls.borrow().iter().filter(|c| c.category == id) {
            if let Some((_, value)) = had.iter().find(|(key, _)| *key == control.key) {
                *control.original.borrow_mut() = value.clone();
            }
            if focused && control.key == synthesizer::KEY {
                synthesizer::focus_change(control);
            }
        }
    }

    /// Go `by` categories on, around the ends. The focus stays in the list
    /// when it was there; otherwise it goes to the first setting of the category.
    fn cycle(self: &Rc<Self>, by: isize) {
        let description = self.description.borrow().clone();
        let count = description.categories.len() as isize;
        if count == 0 {
            return;
        }
        let now = if self.shown.get() == usize::MAX { 0 } else { self.shown.get() as isize };
        let next = (now + by).rem_euclid(count) as usize;
        let in_list = gtk::prelude::GtkWindowExt::focus(&self.window).is_some_and(|w| w.is_ancestor(&self.list));
        let Some(row) = self.list.row_at_index(next as i32) else { return };
        self.list.select_row(Some(&row));
        if in_list {
            row.grab_focus();
        } else {
            let category = &description.categories[next].id;
            let first = self.controls.borrow().iter().find(|c| c.category == *category).map(|c| c.focus.clone());
            if let Some(widget) = first {
                widget.grab_focus();
            }
        }
    }

    fn key(self: &Rc<Self>, key: gdk::Key, state: gdk::ModifierType) -> glib::Propagation {
        let control = state.contains(gdk::ModifierType::CONTROL_MASK);
        let other = state.intersects(gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK);
        let focus = gtk::prelude::GtkWindowExt::focus(&self.window);
        // A list that a drop-down opened has its own Enter and Escape.
        let in_popup = focus.as_ref().is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
        let in_list = focus.as_ref().is_some_and(|w| w.is_ancestor(&self.list));
        match key {
            // Tab leaves the list of categories: into the settings of the
            // one that is chosen, or back around to the last button. (By
            // itself the list would go to its next row, and change the category.)
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if in_list && !control && !other => {
                let back = state.contains(gdk::ModifierType::SHIFT_MASK) || key == gdk::Key::ISO_Left_Tab;
                let category = self.description.borrow().categories.get(self.shown.get()).map(|c| c.id.clone()).unwrap_or_default();
                let first = self.controls.borrow().iter().find(|c| c.category == category).map(|c| c.focus.clone());
                match first.filter(|_| !back) {
                    Some(widget) => widget.grab_focus(),
                    None => self.last.grab_focus(),
                };
                glib::Propagation::Stop
            }
            gdk::Key::Tab | gdk::Key::ISO_Left_Tab if control && !other => {
                self.cycle(if state.contains(gdk::ModifierType::SHIFT_MASK) || key == gdk::Key::ISO_Left_Tab { -1 } else { 1 });
                glib::Propagation::Stop
            }
            gdk::Key::s | gdk::Key::S if control && !other => {
                self.save(false);
                glib::Propagation::Stop
            }
            gdk::Key::Escape if !in_popup && !control && !other => {
                close(&self.ctx);
                glib::Propagation::Stop
            }
            // NVDA's F1: the user guide at the setting with the focus, else its category.
            gdk::Key::F1 if !control && !other => {
                let setting = focus.as_ref().and_then(|f| self.controls.borrow().iter().find(|c| f == &c.focus || f.is_ancestor(&c.focus)).map(|c| c.key.clone()));
                let description = self.description.borrow().clone();
                let category = description.categories.get(self.shown.get()).map(|c| format!("settings-{}", c.id));
                let place = setting.into_iter().chain(category).find(|a| crate::help::has(a));
                crate::help::show(&self.ctx, Some(&self.window), place.as_deref(), description.secure);
                glib::Propagation::Stop
            }
            gdk::Key::Return | gdk::Key::KP_Enter if !in_popup && !control && !other => {
                // On a button Enter presses the button, in a field that keeps what was typed it keeps it; everywhere else it is OK.
                if focus.as_ref().is_some_and(|focus| crate::enter_presses(focus) || crate::agent_settings::enter_is_own(focus)) {
                    return glib::Propagation::Proceed;
                }
                self.save(true);
                glib::Propagation::Stop
            }
            _ => glib::Propagation::Proceed,
        }
    }

    /// Send what was changed to Auri. Nothing is saved when a value is
    /// refused; the user is told which. `then_close`: OK rather than Apply.
    fn save(self: &Rc<Self>, then_close: bool) {
        let mut values = serde_json::Map::new();
        for control in self.controls.borrow().iter() {
            if let Some(now) = control.changed() {
                values.insert(control.key.clone(), now);
            }
        }
        if values.get("keyboard.auri_keys").and_then(Value::as_array).is_some_and(Vec::is_empty) {
            let text = match self.description.borrow().settings.iter().find(|s| s.key == "keyboard.auri_keys") {
                Some(s) => {
                    let category = auri_i18n::setting_category_name(self.ctx.language.get(), &s.category);
                    self.ctx.text(Ui::InvalidSetting { category: &category, setting: &s.label, problem: &self.ctx.text(Ui::AtLeastOneAuriKey) })
                }
                None => self.ctx.text(Ui::AtLeastOneAuriKey),
            };
            dialogs::tell(&self.ctx.app, Some(&self.window), &self.ctx.text(Ui::InvalidConfiguration), &text, &self.ctx.text(Ui::Ok), || {});
            return;
        }
        if values.is_empty() {
            if then_close {
                close(&self.ctx);
            }
            return;
        }
        let win = self.clone();
        let sent = values.clone();
        self.ctx.link.call("config.set", json!({ "values": values }), move |done: Result<ConfigSetResult, Failure>| match done {
            Err(failure) => win.ctx.failed(Some(&win.window), failure),
            Ok(done) => {
                if done.applied {
                    // What was sent is what holds now: only a later change is sent again.
                    for control in win.controls.borrow().iter() {
                        if let Some(value) = sent.get(&control.key) {
                            *control.original.borrow_mut() = value.clone();
                        }
                    }
                }
                let parent = if done.applied && then_close { None } else { Some(win.window.clone()) };
                if done.applied && then_close {
                    close(&win.ctx);
                }
                report(&win.ctx, parent.as_ref(), &done, &win.description.borrow().settings);
            }
        });
    }
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
