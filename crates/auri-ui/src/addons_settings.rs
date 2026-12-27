//! The window of an add-on's settings, made from what the add-on declared
//! (as Orca makes the page of an extension's preferences): a check box for
//! a toggle, a drop-down for a choice, a spin button for a number, a field
//! for a text, each named by its label and described by its description.
//! OK gives Auri the values that changed, which Auri checks, keeps, and
//! tells the add-on; Cancel and Escape change nothing.

use super::{not_done, words, Win};
use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::{AddonUi, Ui};
use auri_protocol::{method, AddonSetting, AddonSettingKind, AddonSettings};
use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::Cell;
use serde_json::{json, Map, Value};
use std::rc::Rc;

/// One setting in the window: how its value is read, and what it was.
struct Control {
    key: String,
    was: Value,
    read: Box<dyn Fn() -> Value>,
}

/// Ask Auri for the settings of the add-on chosen, and show them.
pub(super) fn open(win: &Rc<Win>) {
    let Some(addon) = win.chosen_addon().filter(|a| a.has_settings) else { return };
    let weak = Rc::downgrade(win);
    win.ctx.link.call(method::ADDONS_SETTINGS_DESCRIBE, json!({ "id": addon.id }), move |described: Result<AddonSettings, Failure>| {
        let Some(win) = weak.upgrade() else { return };
        match described {
            Ok(settings) => {
                show(&win.ctx, &win.window, settings);
            }
            // It stopped meanwhile: the list says so.
            Err(Failure::Unavailable(_)) => win.describe_again(Some(addon.id.clone())),
            Err(failure) => not_done(&win.ctx, Some(&win.window), failure, |why| AddonUi::SettingsNotSaved { why }),
        }
    });
}

fn name(widget: &(impl IsA<gtk::Widget> + IsA<gtk::Accessible>), setting: &AddonSetting) {
    widget.update_property(&[
        gtk::accessible::Property::Label(setting.label.as_str()),
        gtk::accessible::Property::Description(setting.description.as_str()),
    ]);
    // What the setting does, for who looks at it as well.
    if !setting.description.is_empty() {
        widget.set_tooltip_text(Some(setting.description.as_str()));
    }
}

/// A label and a control beside it.
fn labelled(panel: &gtk::Box, setting: &AddonSetting, control: &(impl IsA<gtk::Widget> + IsA<gtk::Accessible>)) {
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(12).build();
    let label = gtk::Label::builder().label(setting.label.as_str()).xalign(0.0).build();
    // Said outright as well: a control made of parts (a drop-down) is named
    // by what labels it, not by a name of its own.
    control.update_relation(&[gtk::accessible::Relation::LabelledBy(&[label.upcast_ref()])]);
    row.append(&label);
    control.set_hexpand(true);
    row.append(control);
    panel.append(&row);
}

/// The control of `setting`, put into `panel`.
fn control(setting: &AddonSetting, panel: &gtk::Box) -> Control {
    let read: Box<dyn Fn() -> Value> = match setting.kind {
        AddonSettingKind::Toggle => {
            let check = gtk::CheckButton::builder().label(setting.label.as_str()).active(setting.value.as_bool().unwrap_or(false)).build();
            name(&check, setting);
            panel.append(&check);
            let read = check.downgrade();
            Box::new(move || read.upgrade().map_or(Value::Null, |c| json!(c.is_active())))
        }
        AddonSettingKind::Choice => {
            let labels: Vec<&str> = setting.choices.iter().map(|c| c.label.as_str()).collect();
            let chooser = crate::drop_down::drop_down(&labels);
            // Auri describes no value that is not among the choices.
            if let Some(now) = setting.choices.iter().position(|c| Some(c.value.as_str()) == setting.value.as_str()) {
                chooser.set_selected(now as u32);
            }
            name(&chooser, setting);
            labelled(panel, setting, &chooser);
            let (read, values) = (chooser.downgrade(), setting.choices.iter().map(|c| c.value.clone()).collect::<Vec<_>>());
            Box::new(move || read.upgrade().and_then(|c| values.get(c.selected() as usize).cloned()).map_or(Value::Null, Value::String))
        }
        AddonSettingKind::Number => {
            // A range of one number (the add-on's slip) still makes a spin
            // button, to be read; it offers no number Auri would refuse.
            let (min, max) = (setting.min, setting.max.max(setting.min));
            let spin = gtk::SpinButton::with_range(min as f64, max as f64, 1.0);
            spin.set_editable(max > min);
            spin.set_value(setting.value.as_i64().unwrap_or(min) as f64);
            name(&spin, setting);
            labelled(panel, setting, &spin);
            let read = spin.downgrade();
            Box::new(move || {
                let Some(spin) = read.upgrade() else { return Value::Null };
                // A number typed is the spin button's value only once it is
                // entered, and the window takes Enter for OK before the spin
                // button sees it: it is entered here.
                spin.update();
                json!(spin.value().round() as i64)
            })
        }
        AddonSettingKind::Decimal => {
            let places = setting.places.min(6);
            let scale = 10f64.powi(i32::from(places));
            let (min, max) = (setting.min as f64 / scale, setting.max.max(setting.min) as f64 / scale);
            let spin = gtk::SpinButton::with_range(min, max, 1.0 / scale);
            spin.set_digits(u32::from(places));
            spin.set_editable(max > min);
            spin.set_value(setting.value.as_f64().unwrap_or(min));
            name(&spin, setting);
            labelled(panel, setting, &spin);
            let read = spin.downgrade();
            Box::new(move || {
                let Some(spin) = read.upgrade() else { return Value::Null };
                // Entered here, as the whole number is.
                spin.update();
                json!((spin.value() * scale).round() / scale)
            })
        }
        AddonSettingKind::Text => {
            let entry = gtk::Entry::builder().text(setting.value.as_str().unwrap_or("")).build();
            name(&entry, setting);
            labelled(panel, setting, &entry);
            let read = entry.downgrade();
            Box::new(move || read.upgrade().map_or(Value::Null, |e| json!(e.text().to_string())))
        }
    };
    let was = read();
    Control { key: setting.key.clone(), was, read }
}

/// The values that are not what they were when the window opened.
fn changes(controls: &[Control]) -> Map<String, Value> {
    controls.iter().map(|c| (c, (c.read)())).filter(|(c, now)| &c.was != now).map(|(c, now)| (c.key.clone(), now)).collect()
}

/// The tallest the settings are shown without scrolling, in pixels.
const SETTINGS_HEIGHT: i32 = 480;

pub(super) fn show(ctx: &Rc<Ctx>, parent: &gtk::Window, settings: AddonSettings) -> gtk::Window {
    let title = words(ctx, AddonUi::SettingsTitle { name: &settings.name });
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .title(title.as_str())
        .modal(true)
        .transient_for(parent)
        .default_width(480)
        .accessible_role(gtk::AccessibleRole::Dialog)
        .build();
    let all = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(8)
        .margin_top(12)
        .margin_bottom(12)
        .margin_start(12)
        .margin_end(12)
        .build();
    // An add-on may have many settings: they scroll, and the buttons stay on the screen.
    let panel = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(8).build();
    let controls: Rc<Vec<Control>> = Rc::new(settings.settings.iter().map(|s| control(s, &panel)).collect());
    let scrolled = gtk::ScrolledWindow::builder()
        .hscrollbar_policy(gtk::PolicyType::Never)
        .propagate_natural_height(true)
        .max_content_height(SETTINGS_HEIGHT)
        .child(&panel)
        .build();
    all.append(&scrolled);
    all.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    let closing = dialogs::closing_row();
    let button = |text: String| {
        let b = gtk::Button::builder().label(text.as_str()).build();
        b.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        closing.append(&b);
        b
    };
    let (ok, cancel) = (button(ctx.text(Ui::Ok)), button(ctx.text(Ui::Cancel)));
    all.append(&closing);
    window.set_child(Some(&all));
    window.set_default_widget(Some(&ok));
    // OK: what changed is given to Auri; the window closes once Auri kept it.
    let accept: Rc<dyn Fn()> = {
        let (ctx, window, controls, id) = (ctx.clone(), window.downgrade(), controls.clone(), settings.id.clone());
        // Auri is being asked: Enter pressed again asks nothing more.
        let asking = Rc::new(Cell::new(false));
        Rc::new(move || {
            let Some(shown) = window.upgrade() else { return };
            if asking.get() {
                return;
            }
            let values = changes(&controls);
            if values.is_empty() {
                shown.destroy();
                return;
            }
            asking.set(true);
            let (asked, window, asking, id_asked) = (ctx.clone(), window.clone(), asking.clone(), id.clone());
            ctx.link.call(method::ADDONS_SETTINGS_SET, json!({ "id": id, "values": values }), move |done: Result<Value, Failure>| {
                asking.set(false);
                let shown = window.upgrade();
                match done {
                    Ok(_) => {
                        if let Some(shown) = shown {
                            shown.destroy();
                        }
                    }
                    // It stopped meanwhile: there is nothing to set, and the list says so.
                    Err(Failure::Unavailable(_)) => {
                        if let Some(shown) = shown {
                            shown.destroy();
                        }
                        let open = asked.addons.borrow().clone();
                        if let Some(win) = open {
                            win.describe_again(Some(id_asked));
                        }
                    }
                    Err(failure) => not_done(&asked, shown.as_ref(), failure, |why| AddonUi::SettingsNotSaved { why }),
                }
            });
        })
    };
    {
        let accept = accept.clone();
        ok.connect_clicked(move |_| accept());
    }
    dialogs::destroys(&cancel, &window);
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let window = window.downgrade();
        keys.connect_key_pressed(move |_, key, _, state| {
            let Some(window) = window.upgrade() else { return glib::Propagation::Proceed };
            let in_popup = gtk::prelude::GtkWindowExt::focus(&window).is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
            if key == gdk::Key::Escape && !in_popup {
                window.destroy();
                return glib::Propagation::Stop;
            }
            if dialogs::enter_is_ok(&window, key, state) {
                accept();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    window.present();
    // The first setting has the focus, or OK where there is none.
    match panel.first_child().filter(|_| !controls.is_empty()) {
        Some(first) => {
            first.child_focus(gtk::DirectionType::TabForward);
        }
        None => {
            ok.grab_focus();
        }
    }
    crate::shown(&window);
    window
}
