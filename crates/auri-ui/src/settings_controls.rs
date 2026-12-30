//! The control of one setting: made from the kind of value the setting has.
//!
//! Every control has an accessible name that is set explicitly, and the
//! setting's description as its accessible description.

use crate::link::Failure;
use crate::Ctx;
use auri_protocol::{ChoiceList, Labelled, SettingInfo};
use gtk::glib;
use gtk::prelude::*;
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

/// Asked for a new list of choices, with the values it depends on.
type Reload = Rc<dyn Fn(serde_json::Map<String, Value>)>;
/// Registers something to run whenever the control's value changes.
type Subscribe = Rc<dyn Fn(Run)>;
/// What is run when a value changes.
type Run = Rc<dyn Fn()>;

/// One setting in the window.
pub struct Control {
    pub key: String,
    pub category: String,
    /// The kind of value the setting has, as Auri describes it.
    kind: String,
    /// The value the control shows now, as it is sent to Auri.
    pub read: Rc<dyn Fn() -> Value>,
    /// The value Auri has.
    pub original: RefCell<Value>,
    /// What takes the focus when the category is come to.
    pub focus: gtk::Widget,
    depends_on: Vec<String>,
    reload: Option<Reload>,
    subscribe: Option<Subscribe>,
    connected: Cell<bool>,
    /// The settings, and their values, it can be changed with only.
    requires: Vec<(String, Value)>,
}

impl Control {
    /// Run `run` whenever the control's value changes (a control that tells it: a drop-down).
    pub fn on_change(&self, run: Rc<dyn Fn()>) {
        if let Some(subscribe) = &self.subscribe {
            subscribe(run);
        }
    }

    /// The value the control shows, when it is not the one Auri has.
    pub fn changed(&self) -> Option<Value> {
        let now = (self.read)();
        (!same(&self.kind, &self.original.borrow(), &now)).then_some(now)
    }
}

/// Whether two values of a setting of `kind` are the same. The boxes
/// checked in a "choices" setting are a set: the order its values were
/// written in is no change.
fn same(kind: &str, one: &Value, other: &Value) -> bool {
    match (kind, one.as_array(), other.as_array()) {
        ("choices", Some(one), Some(other)) => one.iter().all(|v| other.contains(v)) && other.iter().all(|v| one.contains(v)),
        _ => one == other,
    }
}

pub(crate) fn name(widget: &impl IsA<gtk::Accessible>, setting: &SettingInfo) {
    widget.update_property(&[
        gtk::accessible::Property::Label(setting.label.as_str()),
        gtk::accessible::Property::Description(setting.description.as_str()),
    ]);
}

/// A label and a control beside it.
pub(crate) fn labelled(panel: &gtk::Box, setting: &SettingInfo, control: &(impl IsA<gtk::Widget> + IsA<gtk::Accessible>)) {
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

pub(crate) fn control(setting: &SettingInfo, focus: &impl IsA<gtk::Widget>, read: impl Fn() -> Value + 'static) -> Control {
    Control {
        key: setting.key.clone(),
        category: setting.category.clone(),
        kind: setting.kind.clone(),
        read: Rc::new(read),
        original: RefCell::new(setting.value.clone()),
        focus: focus.clone().upcast(),
        depends_on: setting.depends_on.clone(),
        reload: None,
        subscribe: None,
        connected: Cell::new(false),
        requires: setting.requires.clone(),
    }
}

fn drop_down(labels: &[&str]) -> gtk::DropDown {
    crate::drop_down::drop_down(labels)
}

/// Make the control of `setting` and put it into `panel`.
pub fn make(ctx: &Rc<Ctx>, setting: &SettingInfo, panel: &gtk::Box) -> Control {
    match setting.kind.as_str() {
        "bool" => {
            let check = gtk::CheckButton::builder().label(setting.label.as_str()).active(setting.value.as_bool().unwrap_or(false)).build();
            name(&check, setting);
            panel.append(&check);
            let read = check.downgrade();
            let mut made = control(setting, &check, move || json!(read.upgrade().is_some_and(|c| c.is_active())));
            let toggled = check.downgrade();
            made.subscribe = Some(Rc::new(move |run: Run| {
                if let Some(toggled) = toggled.upgrade() {
                    toggled.connect_toggled(move |_| run());
                }
            }));
            made
        }
        "choice" => {
            let labels: Vec<&str> = setting.choices.iter().map(|c| c.label.as_str()).collect();
            let chooser = drop_down(&labels);
            let now = setting.choices.iter().position(|c| Some(c.id.as_str()) == setting.value.as_str()).unwrap_or(0);
            chooser.set_selected(now as u32);
            name(&chooser, setting);
            labelled(panel, setting, &chooser);
            let (read, ids) = (chooser.downgrade(), setting.choices.iter().map(|c| c.id.clone()).collect::<Vec<_>>());
            let mut made =
                control(setting, &chooser, move || read.upgrade().and_then(|r| ids.get(r.selected() as usize).map(|id| json!(id))).unwrap_or(Value::Null));
            made.subscribe = Some(subscribe_to(&chooser));
            made
        }
        "choices" => {
            // A plain group of check boxes, named by the setting.
            let group = gtk::Box::builder().orientation(gtk::Orientation::Vertical).spacing(4).accessible_role(gtk::AccessibleRole::Group).build();
            name(&group, setting);
            group.append(&gtk::Label::builder().label(format!("{}:", setting.label)).xalign(0.0).build());
            let chosen: Vec<&str> = setting.value.as_array().map(|a| a.iter().filter_map(Value::as_str).collect()).unwrap_or_default();
            let mut boxes = Vec::new();
            for choice in &setting.choices {
                let check = gtk::CheckButton::builder().label(choice.label.as_str()).active(chosen.contains(&choice.id.as_str())).build();
                check.update_property(&[gtk::accessible::Property::Label(choice.label.as_str())]);
                group.append(&check);
                boxes.push((choice.id.clone(), check));
            }
            panel.append(&group);
            let focus: gtk::Widget = boxes.first().map_or_else(|| group.clone().upcast(), |(_, c)| c.clone().upcast());
            let boxes: Vec<(String, glib::WeakRef<gtk::CheckButton>)> = boxes.iter().map(|(id, c)| (id.clone(), c.downgrade())).collect();
            control(setting, &focus, move || {
                let on = |c: &glib::WeakRef<gtk::CheckButton>| c.upgrade().is_some_and(|c| c.is_active());
                json!(boxes.iter().filter(|(_, c)| on(c)).map(|(id, _)| id.clone()).collect::<Vec<_>>())
            })
        }
        "integer" => number(setting, panel),
        "word" | "name" if setting.dynamic => chosen_from_auri(ctx, setting, panel),
        "folder" => folder(ctx, setting, panel),
        "word" | "name" => {
            let entry = gtk::Entry::builder().text(setting.value.as_str().unwrap_or("")).build();
            name(&entry, setting);
            labelled(panel, setting, &entry);
            let read = entry.downgrade();
            control(setting, &entry, move || match read.upgrade().map(|e| e.text().trim().to_string()).as_deref() {
                None | Some("") => Value::Null,
                Some(text) => json!(text),
            })
        }
        _ => {
            // A kind of setting this window does not know: shown, not changed.
            let shown = gtk::Label::builder().label(setting.value.to_string()).xalign(0.0).selectable(true).build();
            name(&shown, setting);
            labelled(panel, setting, &shown);
            let value = setting.value.clone();
            control(setting, &shown, move || value.clone())
        }
    }
}

/// A folder: its path, to be typed, and a button beside it that opens the
/// desktop's window for choosing one.
fn folder(ctx: &Rc<Ctx>, setting: &SettingInfo, panel: &gtk::Box) -> Control {
    let entry = gtk::Entry::builder().text(setting.value.as_str().unwrap_or("")).hexpand(true).build();
    name(&entry, setting);
    labelled(panel, setting, &entry);
    let words = ctx.text(auri_i18n::Ui::Browse);
    let browse = gtk::Button::builder().label(words.as_str()).build();
    browse.update_property(&[gtk::accessible::Property::Label(words.as_str())]);
    if let Some(row) = entry.parent().and_downcast::<gtk::Box>() {
        row.append(&browse);
    }
    let (field, title) = (entry.downgrade(), setting.label.clone());
    browse.connect_clicked(move |browse| {
        let window = browse.root().and_downcast::<gtk::Window>();
        let field = field.clone();
        let dialog = gtk::FileDialog::builder().title(title.as_str()).modal(true).build();
        dialog.select_folder(window.as_ref(), gtk::gio::Cancellable::NONE, move |chosen| {
            if let (Some(field), Some(path)) = (field.upgrade(), chosen.ok().and_then(|f| f.path())) {
                field.set_text(&path.to_string_lossy());
            }
        });
    });
    let read = entry.downgrade();
    control(setting, &entry, move || match read.upgrade().map(|e| e.text().trim().to_string()).as_deref() {
        None | Some("") => Value::Null,
        Some(text) => json!(text),
    })
}

/// A number: a slider for a scale of the speech server, a spin button for
/// any other, where it is typed or stepped.
fn number(setting: &SettingInfo, panel: &gtk::Box) -> Control {
    let (min, max) = (setting.min.unwrap_or(i64::MIN / 2) as f64, setting.max.unwrap_or(i64::MAX / 2) as f64);
    let value = setting.value.as_i64().unwrap_or(0) as f64;
    if (min, max) == (-100.0, 100.0) {
        let scale = gtk::Scale::with_range(gtk::Orientation::Horizontal, min, max, 1.0);
        scale.set_increments(1.0, 10.0);
        scale.set_digits(0);
        scale.set_draw_value(true);
        scale.set_value(value);
        name(&scale, setting);
        labelled(panel, setting, &scale);
        let read = scale.downgrade();
        control(setting, &scale, move || read.upgrade().map_or(Value::Null, |s| json!(s.value().round() as i64)))
    } else {
        let spin = gtk::SpinButton::with_range(min, max, step(setting, min, max));
        spin.set_value(value);
        name(&spin, setting);
        labelled(panel, setting, &spin);
        let read = spin.downgrade();
        control(setting, &spin, move || {
            let Some(read) = read.upgrade() else { return Value::Null };
            // A number typed is the spin button's value only once it is
            // entered, and the window takes Enter and Control+S for OK and
            // Apply before the spin button sees them: it is entered here.
            read.update();
            json!(read.value().round() as i64)
        })
    }
}

/// How far Up and Down step a number typed into a spin button: by 50
/// over a wide range, but by 1 where NVDA's own spin control does (the
/// duration of the indentation tone: Up from 40 is 41).
fn step(setting: &SettingInfo, min: f64, max: f64) -> f64 {
    const BY_ONE: &[&str] = &["formatting.indent_tone_duration"];
    if max - min > 500.0 && !BY_ONE.contains(&setting.key.as_str()) {
        50.0
    } else {
        1.0
    }
}

fn subscribe_to(chooser: &gtk::DropDown) -> Subscribe {
    let chooser = chooser.downgrade();
    Rc::new(move |run: Rc<dyn Fn()>| {
        if let Some(chooser) = chooser.upgrade() {
            chooser.connect_selected_notify(move |_| run());
        }
    })
}

/// A setting whose choices Auri lists on request (the synthesizers, the
/// voices): a drop-down that holds "not set" and the value that is set
/// until the list has come.
fn chosen_from_auri(ctx: &Rc<Ctx>, setting: &SettingInfo, panel: &gtk::Box) -> Control {
    let not_set = auri_i18n::choice_label(ctx.language.get(), &setting.key, "");
    let now = setting.value.as_str().unwrap_or("").to_string();
    let ids: Rc<RefCell<Vec<String>>> = Rc::new(RefCell::new(vec![String::new()]));
    let chooser = drop_down(&[not_set.as_str()]);
    // While the list is put in, a change of what is selected is not the user's.
    let filling = Rc::new(Cell::new(false));
    // What reads or fills the drop-down holds it weakly: it is tied to the
    // handlers of other controls, and a closed window is let go.
    let fill = {
        let (ids, chooser, filling) = (ids.clone(), chooser.downgrade(), filling.clone());
        Rc::new(move |choices: Vec<Labelled>, keep: &str| {
            let Some(chooser) = chooser.upgrade() else { return };
            filling.set(true);
            let labels: Vec<&str> = choices.iter().map(|c| c.label.as_str()).collect();
            chooser.set_model(Some(&gtk::StringList::new(&labels)));
            *ids.borrow_mut() = choices.iter().map(|c| c.id.clone()).collect();
            chooser.set_selected(choices.iter().position(|c| c.id == keep).unwrap_or(0) as u32);
            filling.set(false);
        })
    };
    let mut first = vec![Labelled { id: String::new(), label: not_set }];
    if !now.is_empty() {
        first.push(Labelled { id: now.clone(), label: now.clone() });
    }
    fill(first, &now);
    name(&chooser, setting);
    labelled(panel, setting, &chooser);
    let selected = {
        let (ids, chooser) = (ids.clone(), chooser.downgrade());
        Rc::new(move || chooser.upgrade().and_then(|c| ids.borrow().get(c.selected() as usize).cloned()).unwrap_or_default())
    };
    // What lists its own choices by what is chosen here (the variants by the voice).
    let dependents: Rc<RefCell<Vec<Run>>> = Rc::new(RefCell::new(Vec::new()));
    let reload: Reload = {
        let (ctx, key, selected, fill, dependents) = (ctx.clone(), setting.key.clone(), selected.clone(), fill.clone(), dependents.clone());
        Rc::new(move |given: serde_json::Map<String, Value>| {
            let (selected, fill, dependents) = (selected.clone(), fill.clone(), dependents.clone());
            ctx.link.call("config.choices", json!({ "key": key, "given": given }), move |listed: Result<ChoiceList, Failure>| {
                // Without a list the drop-down keeps what it has.
                if let Ok(listed) = listed {
                    let keep = selected();
                    fill(listed.choices, &keep);
                    // The new list does not hold what was chosen: what is chosen now is another.
                    if selected() != keep {
                        let dependents: Vec<Run> = dependents.borrow().clone();
                        dependents.iter().for_each(|run| run());
                    }
                }
            });
        })
    };
    reload(serde_json::Map::new());
    let read = selected.clone();
    let mut made = control(setting, &chooser, move || match read().as_str() {
        "" => Value::Null,
        id => json!(id),
    });
    made.reload = Some(reload);
    let (chooser, filling) = (chooser.downgrade(), filling);
    made.subscribe = Some(Rc::new(move |run: Rc<dyn Fn()>| {
        let filling = filling.clone();
        dependents.borrow_mut().push(run.clone());
        let Some(chooser) = chooser.upgrade() else { return };
        chooser.connect_selected_notify(move |_| {
            if !filling.get() {
                run();
            }
        });
    }));
    made
}

/// A setting required: how its value is read, the value wanted, and
/// whether the control is hidden while it is not (else greyed out).
type Required = (Rc<dyn Fn() -> Value>, Value, bool);

/// Make each control that requires other settings follow them, as NVDA's
/// panels do: while a check box it requires is not checked it cannot be
/// changed, and while a choice it requires has another value it is not
/// shown (the host of an existing server, the port of one hosted here).
/// A choice required to have any of several values, or any but one, greys
/// it out instead (the tone's duration while line indentation has no
/// tones). Its value is kept meanwhile. `rows` holds what each control was
/// put into its panel as.
pub fn connect_requirements(controls: &[Control], rows: &[(String, gtk::Widget)]) {
    for dependent in controls.iter().filter(|c| !c.requires.is_empty()) {
        let Some(row) = rows.iter().find(|(key, _)| *key == dependent.key).map(|(_, w)| w.clone()) else { continue };
        let hides = |c: &Control, wanted: &Value| c.kind == "choice" && !wanted.is_array() && (!wanted.is_object() || wanted.get("one_of").is_some());
        let sources: Vec<Required> = dependent
            .requires
            .iter()
            .filter_map(|(key, wanted)| controls.iter().find(|c| c.key == *key).map(|c| (c.read.clone(), wanted.clone(), hides(c, wanted))))
            .collect();
        if sources.len() != dependent.requires.len() {
            continue;
        }
        let row = row.downgrade();
        let follow: Run = Rc::new(move || {
            let Some(row) = row.upgrade() else { return };
            let holds = |hidden: bool| {
                sources.iter().filter(|(_, _, h)| *h == hidden).all(|(read, wanted, _)| auri_protocol::requirement_met(&read(), wanted))
            };
            row.set_sensitive(holds(false));
            row.set_visible(holds(true));
        });
        follow();
        for (key, _) in &dependent.requires {
            if let Some(subscribe) = controls.iter().find(|c| c.key == *key).and_then(|c| c.subscribe.clone()) {
                subscribe(follow.clone());
            }
        }
    }
}

/// Where the choices of one setting depend on the value of another (the
/// voices on the synthesizer), list them anew when that value changes.
pub fn connect_dependencies(_ctx: &Rc<Ctx>, controls: &[Control]) {
    for dependent in controls.iter().filter(|c| !c.connected.get() && c.reload.is_some() && !c.depends_on.is_empty()) {
        let sources: Vec<&Control> = dependent.depends_on.iter().filter_map(|key| controls.iter().find(|c| c.key == *key)).collect();
        if sources.len() != dependent.depends_on.len() {
            continue; // a setting it depends on is in a category not shown yet
        }
        dependent.connected.set(true);
        let Some(reload) = dependent.reload.clone() else { continue };
        let readers: Vec<(String, Rc<dyn Fn() -> Value>)> = sources.iter().map(|s| (s.key.clone(), s.read.clone())).collect();
        let run: Rc<dyn Fn()> = Rc::new(move || reload(readers.iter().map(|(key, read)| (key.clone(), read())).collect()));
        for source in sources {
            if let Some(subscribe) = &source.subscribe {
                subscribe(run.clone());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_keys_checked_in_another_order_are_no_change() {
        // config.toml may list the Auri keys in any order; the boxes are checked in the order of the choices.
        assert!(same("choices", &json!(["capslock", "insert"]), &json!(["insert", "capslock"])));
        assert!(!same("choices", &json!(["insert"]), &json!(["insert", "capslock"])));
        assert!(!same("choices", &json!(["insert", "capslock"]), &json!(["capslock"])));
        assert!(same("choice", &json!("desktop"), &json!("desktop")));
        assert!(!same("choice", &json!("desktop"), &json!("laptop")));
    }

    #[test]
    fn a_number_typed_and_not_entered_yet_is_what_ok_and_apply_send() {
        crate::testing::with_toolkit(|| {
            let setting = SettingInfo {
                key: "keyboard.timeout".into(),
                category: "keyboard".into(),
                kind: "integer".into(),
                min: Some(0),
                max: Some(10_000),
                value: json!(500),
                ..SettingInfo::default()
            };
            let control = number(&setting, &gtk::Box::new(gtk::Orientation::Vertical, 0));
            let spin = control.focus.clone().downcast::<gtk::SpinButton>().expect("a number is typed into a spin button");
            assert_eq!(control.changed(), None);
            // Typed, then Enter or Control+S, which the window takes for itself.
            spin.set_text("1500");
            assert_eq!(control.changed(), Some(json!(1500)));
        });
    }

    #[test]
    fn the_indent_tone_duration_steps_by_one_as_nvdas_and_other_wide_numbers_by_fifty() {
        crate::testing::with_toolkit(|| {
            let up_from = |key: &str, max: i64, value: i64| {
                let setting =
                    SettingInfo { key: key.into(), kind: "integer".into(), min: Some(10), max: Some(max), value: json!(value), ..SettingInfo::default() };
                let control = number(&setting, &gtk::Box::new(gtk::Orientation::Vertical, 0));
                let spin = control.focus.clone().downcast::<gtk::SpinButton>().expect("a spin button");
                spin.spin(gtk::SpinType::StepForward, 0.0);
                (control.read)()
            };
            assert_eq!(up_from("formatting.indent_tone_duration", 2000, 40), json!(41));
            assert_eq!(up_from("keyboard.timeout", 10_000, 500), json!(550));
            assert_eq!(up_from("speech.something", 400, 40), json!(41));
        });
    }

    #[test]
    fn line_indentation_greys_out_what_it_does_not_use_as_nvdas_panel_does() {
        crate::testing::with_toolkit(|| {
            let (ctx, _asked) = crate::testing::interface();
            let modes = ["off", "speech", "tones", "speech-and-tones"];
            let formatting = |key: &str, kind: &str, value: Value| SettingInfo {
                key: key.into(),
                category: "formatting".into(),
                kind: kind.into(),
                value,
                label: key.into(),
                ..SettingInfo::default()
            };
            let settings = [
                SettingInfo {
                    choices: modes.iter().map(|m| Labelled { id: m.to_string(), label: m.to_string() }).collect(),
                    ..formatting("formatting.line_indentation", "choice", json!("off"))
                },
                SettingInfo {
                    requires: vec![("formatting.line_indentation".into(), json!({ "not": "off" }))],
                    ..formatting("formatting.ignore_blank_lines", "bool", json!(true))
                },
                SettingInfo {
                    min: Some(10),
                    max: Some(2000),
                    requires: vec![("formatting.line_indentation".into(), json!(["tones", "speech-and-tones"]))],
                    ..formatting("formatting.indent_tone_duration", "integer", json!(40))
                },
            ];
            // As the window puts them into a panel.
            let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let mut rows = Vec::new();
            let mut controls = Vec::new();
            for setting in &settings {
                controls.push(make(&ctx, setting, &panel));
                rows.push((setting.key.clone(), panel.last_child().expect("a row")));
            }
            connect_requirements(&controls, &rows);
            let chooser = controls[0].focus.clone().downcast::<gtk::DropDown>().expect("a drop-down");
            let state = || (rows[1].1.is_sensitive(), rows[2].1.is_sensitive(), rows[1].1.is_visible() && rows[2].1.is_visible());
            assert_eq!(state(), (false, false, true), "off: both greyed out, and still shown");
            let expected = [(true, false), (true, true), (true, true), (false, false)];
            for (i, (ignore, duration)) in [1u32, 2, 3, 0].into_iter().zip(expected) {
                chooser.set_selected(i);
                assert_eq!(state(), (ignore, duration, true), "{}", modes[i as usize]);
            }
            // The values are kept while they cannot be changed.
            assert_eq!((controls[1].read)(), json!(true));
            assert_eq!((controls[2].read)(), json!(40));
        });
    }

    #[test]
    fn what_only_some_synthesizers_have_is_shown_while_one_of_them_is_chosen() {
        crate::testing::with_toolkit(|| {
            let (ctx, _asked) = crate::testing::interface();
            let values = ["speech_dispatcher", "espeak", "eloquence"];
            let setting = |key: &str, kind: &str, value: Value, requires: Vec<(String, Value)>| SettingInfo {
                key: key.into(),
                category: "speech".into(),
                kind: kind.into(),
                value,
                label: key.into(),
                requires,
                ..SettingInfo::default()
            };
            let speaks = |wanted: Value| vec![("speech.synthesizer".to_string(), wanted)];
            let settings = [
                SettingInfo {
                    choices: values.iter().map(|m| Labelled { id: m.to_string(), label: m.to_string() }).collect(),
                    ..setting("speech.synthesizer", "choice", json!("speech_dispatcher"), Vec::new())
                },
                setting("speech.rate_boost", "bool", json!(false), speaks(json!({ "one_of": ["espeak", "eloquence"] }))),
                setting("speech.voice_tags", "bool", json!(false), speaks(json!("eloquence"))),
            ];
            let panel = gtk::Box::new(gtk::Orientation::Vertical, 0);
            let made: Vec<(Control, gtk::Widget)> =
                settings.iter().map(|s| (make(&ctx, s, &panel), panel.last_child().expect("a row"))).collect();
            let rows: Vec<(String, gtk::Widget)> = made.iter().map(|(c, row)| (c.key.clone(), row.clone())).collect();
            let controls: Vec<Control> = made.into_iter().map(|(c, _)| c).collect();
            connect_requirements(&controls, &rows);
            let chooser = controls[0].focus.clone().downcast::<gtk::DropDown>().expect("a drop-down");
            for (i, shown) in [(0, (false, false)), (1, (true, false)), (2, (true, true)), (0, (false, false))] {
                chooser.set_selected(i);
                assert_eq!((rows[1].1.is_visible(), rows[2].1.is_visible()), shown, "{}", values[i as usize]);
            }
        });
    }
}
