//! The Auri menu: a small window without decoration that holds a menu.
//!
//! It is made anew each time it is asked for, so that it comes up in front
//! with the keyboard in it. Up and Down move through the items and go
//! around at the ends, a letter goes to the next item that starts with it,
//! Enter does what the item says, Escape closes the menu. An item that
//! opens a submenu (Speech dictionaries and Remote Access, as NVDA has
//! them) opens it with Enter or Right; Left or Escape goes back to the
//! menu it is in.

use crate::{dialogs, settings, shortcuts, Ctx};
use auri_i18n::{addon_ui, agent_ui, profile_ui, remote_ui, update_ui, wine_ui, AddonUi, AgentUi, ProfileUi, RemoteUi, Ui, UpdateUi, WineUi};
use auri_protocol::{method, ConfigDescription, ConfigSetResult, RemoteDescription, RemoteMode, SpeechViewerPage};
use gtk::prelude::*;
use gtk::{gdk, glib};
use serde_json::json;
use std::rc::Rc;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Settings,
    Dictionaries,
    Symbols,
    Shortcuts,
    Remote,
    /// NVDA's Tools menu: the speech viewer.
    Tools,
    /// NVDA's Configuration Profiles dialog.
    Profiles,
    Reset,
    /// NVDA's Help menu: the user guide and About. On the login screen,
    /// where no browser is opened, About alone, in its place.
    Help,
    About,
    /// NVDA's "Install pending update", while one waits.
    Pending,
    Exit,
}

/// What the Help menu needs to know of the Auri that runs.
#[derive(Clone)]
struct Running {
    version: String,
    /// It is updated from its releases.
    updates: bool,
    /// Exit asks what is to be done.
    exit_options: bool,
}

/// An item of a menu as it is shown.
pub(crate) struct Entry {
    pub text: String,
    /// What it does; `None` for one that is unavailable now (NVDA greys it).
    pub act: Option<Rc<dyn Fn()>>,
    /// A check item, checked or not.
    pub checked: Option<bool>,
    /// It opens a submenu.
    pub submenu: bool,
}

/// Move the focus `by` items on from the one that has it, around the ends.
fn step(items: &[gtk::Button], by: isize) {
    let count = items.len() as isize;
    let now = items.iter().position(|b| b.has_focus()).map_or(-1, |i| i as isize);
    let next = if now < 0 { 0 } else { (now + by).rem_euclid(count) };
    items[next as usize].grab_focus();
}

/// A menu named `title` of `entries`. `back`: it is a submenu, and this goes back to its menu.
fn menu(ctx: &Rc<Ctx>, window: &gtk::Window, title: &str, entries: Vec<Entry>, back: Option<Rc<dyn Fn()>>) -> (gtk::Box, Vec<gtk::Button>) {
    let menu = gtk::Box::builder().orientation(gtk::Orientation::Vertical).accessible_role(gtk::AccessibleRole::Menu).build();
    menu.update_property(&[gtk::accessible::Property::Label(title)]);
    let mut items = Vec::new();
    let mut labels = Vec::new();
    for entry in &entries {
        let role = if entry.checked.is_some() { gtk::AccessibleRole::MenuItemCheckbox } else { gtk::AccessibleRole::MenuItem };
        let button = gtk::Button::builder().label(entry.text.as_str()).has_frame(false).accessible_role(role).build();
        if let Some(label) = button.child().and_downcast::<gtk::Label>() {
            label.set_xalign(0.0);
        }
        button.update_property(&[gtk::accessible::Property::Label(entry.text.as_str())]);
        if entry.submenu {
            button.update_property(&[gtk::accessible::Property::HasPopup(true)]);
        }
        if let Some(checked) = entry.checked {
            button.update_state(&[gtk::accessible::State::Checked(if checked {
                gtk::AccessibleTristate::True
            } else {
                gtk::AccessibleTristate::False
            })]);
        }
        // Unavailable, as NVDA's greyed items: still gone through, but it does nothing.
        if entry.act.is_none() {
            button.update_state(&[gtk::accessible::State::Disabled(true)]);
        }
        // The handlers hold the menu and its items weakly: a closed menu is let go.
        if let Some(act) = entry.act.clone() {
            let window = window.downgrade();
            let opens = entry.submenu;
            button.connect_clicked(move |_| {
                // The menu goes when what it opened is there: the application
                // behind it must not get the focus for a moment in between.
                if let (false, Some(window)) = (opens, window.upgrade()) {
                    window.set_sensitive(false);
                }
                act();
            });
        }
        menu.append(&button);
        labels.push(auri_i18n::lowercase(ctx.language.get(), &entry.text));
        items.push(button);
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (ctx, window, weak_items, opens): (_, _, Vec<glib::WeakRef<gtk::Button>>, Vec<bool>) =
            (Rc::downgrade(ctx), window.downgrade(), items.iter().map(|b| b.downgrade()).collect(), entries.iter().map(|e| e.submenu).collect());
        keys.connect_key_pressed(move |_, key, _, state| {
            if state.intersects(gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::ALT_MASK | gdk::ModifierType::SUPER_MASK) {
                return glib::Propagation::Proceed;
            }
            let items: Vec<gtk::Button> = weak_items.iter().filter_map(glib::WeakRef::upgrade).collect();
            let (Some(ctx), Some(window), false) = (ctx.upgrade(), window.upgrade(), items.len() < weak_items.len()) else {
                return glib::Propagation::Proceed;
            };
            let here = items.iter().position(|b| b.has_focus());
            // A menu opens towards the end of the line: to the left in a language written from right to left.
            let key = match (key, window.direction()) {
                (gdk::Key::Left | gdk::Key::KP_Left, gtk::TextDirection::Rtl) => gdk::Key::Right,
                (gdk::Key::Right | gdk::Key::KP_Right, gtk::TextDirection::Rtl) => gdk::Key::Left,
                (key, _) => key,
            };
            match key {
                gdk::Key::Escape | gdk::Key::Left | gdk::Key::KP_Left if back.is_some() => back.as_ref().map_or((), |b| b()),
                gdk::Key::Escape => {
                    window.destroy();
                    ctx.menu.borrow_mut().take();
                }
                gdk::Key::Right | gdk::Key::KP_Right => {
                    if let Some(i) = here.filter(|i| opens[*i]) {
                        items[i].emit_clicked();
                    }
                }
                gdk::Key::Down | gdk::Key::KP_Down => step(&items, 1),
                gdk::Key::Up | gdk::Key::KP_Up => step(&items, -1),
                gdk::Key::Home | gdk::Key::KP_Home => {
                    items[0].grab_focus();
                }
                gdk::Key::End | gdk::Key::KP_End => {
                    items[items.len() - 1].grab_focus();
                }
                // Tab has nowhere else to go in a menu.
                gdk::Key::Tab | gdk::Key::ISO_Left_Tab => {}
                other => {
                    // A letter: the next item that starts with it, around the end.
                    let Some(typed) = other.to_unicode().filter(|c| c.is_alphanumeric()) else { return glib::Propagation::Proceed };
                    let typed = auri_i18n::lowercase(ctx.language.get(), &typed.to_string());
                    let from = here.map_or(0, |i| i + 1);
                    let found = (0..items.len()).map(|n| (from + n) % items.len()).find(|i| labels[*i].starts_with(&typed));
                    if let Some(i) = found {
                        items[i].grab_focus();
                    }
                }
            }
            glib::Propagation::Stop
        });
    }
    menu.add_controller(keys);
    (menu, items)
}

/// The window of a menu named `title`, not shown yet, and the box its menus are put into.
/// One menu at a time: asked for again, it comes up anew.
pub(crate) fn window(ctx: &Rc<Ctx>, title: &str) -> (gtk::Window, gtk::Box) {
    ctx.close_menu();
    let window = gtk::Window::builder().application(&ctx.app).title(title).decorated(false).resizable(false).default_width(320).build();
    let shelf = gtk::Box::builder().orientation(gtk::Orientation::Vertical).build();
    window.set_child(Some(&shelf));
    (window, shelf)
}

/// Show a window of [`window`] with its first menu, which is given back.
pub(crate) fn show(ctx: &Rc<Ctx>, window: gtk::Window, shelf: &gtk::Box, title: &str, entries: Vec<Entry>) -> gtk::Box {
    let (main, items) = menu(ctx, &window, title, entries, None);
    shelf.append(&main);
    *ctx.menu.borrow_mut() = Some(window.clone());
    window.present();
    if let Some(first) = items.first() {
        first.grab_focus();
    }
    crate::shown(&window);
    main
}

pub fn open(ctx: &Rc<Ctx>, description: &ConfigDescription) {
    let title = ctx.text(Ui::MenuTitle);
    let (window, shelf) = window(ctx, &title);
    let running = Running { version: description.version.clone(), updates: description.updates.is_some(), exit_options: crate::exit::asks(description) };
    let item = |which: Item, text: String| {
        let (ctx, window, running, shelf) = (ctx.clone(), window.downgrade(), running.clone(), shelf.downgrade());
        let submenu = matches!(which, Item::Remote | Item::Dictionaries | Item::Tools | Item::Help);
        let act = move || {
            if let (Some(window), Some(shelf)) = (window.upgrade(), shelf.upgrade()) {
                activate(&ctx, &window, &shelf, which, &running);
            }
        };
        Entry { text, act: Some(Rc::new(act)), checked: None, submenu }
    };
    let label = |which: Item| match which {
        Item::Settings => ctx.text(Ui::MenuSettings),
        Item::Dictionaries => ctx.text(Ui::MenuDictionaries),
        Item::Symbols => ctx.text(Ui::MenuSymbols),
        Item::Shortcuts => ctx.text(Ui::MenuShortcuts),
        Item::Remote => remote_ui(ctx.language.get(), RemoteUi::MenuItem).replace('_', ""),
        Item::Tools => ctx.text(Ui::MenuTools),
        Item::Profiles => profile_ui(ctx.language.get(), ProfileUi::MenuItem),
        Item::Reset => ctx.text(Ui::MenuReset),
        Item::Help => ctx.text(Ui::MenuHelp),
        Item::About => ctx.text(Ui::MenuAbout),
        Item::Pending => update_ui(ctx.language.get(), UpdateUi::MenuPending),
        Item::Exit => ctx.text(Ui::MenuExit),
    };
    // In secure mode, on the login screen, NVDA's menu has none of what it blocks there.
    let waits = description.updates.as_ref().is_some_and(|updates| updates.pending.is_some());
    let shown = |which: &&Item| {
        let blocked = matches!(which, Item::Dictionaries | Item::Symbols | Item::Shortcuts | Item::Remote | Item::Tools | Item::Profiles);
        !(description.secure && blocked) && (waits || **which != Item::Pending)
    };
    let secure = description.secure;
    let entries = ORDER.iter().filter(shown).map(|which| if *which == Item::Help && secure { Item::About } else { *which }).map(|which| item(which, label(which))).collect();
    show(ctx, window, &shelf, &title, entries);
}

/// The submenu of Remote Access, as NVDA's: what can be done depends on the
/// session, and is asked of Auri when it opens.
fn open_remote(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box) {
    let (ctx, window, shelf) = (ctx.clone(), window.downgrade(), shelf.downgrade());
    let asker = ctx.clone();
    asker.link.call("remote.describe", serde_json::Value::Null, move |described: Result<RemoteDescription, _>| {
        // A menu closed meanwhile has no submenu to show.
        let (Some(window), Some(shelf)) = (window.upgrade(), shelf.upgrade()) else { return };
        let d = described.unwrap_or_default();
        let words = |text: RemoteUi<'_>| remote_ui(ctx.language.get(), text).replace('_', "");
        let run = |id: &'static str, available: bool| -> Option<Rc<dyn Fn()>> {
            let ctx = ctx.clone();
            available.then(|| {
                Rc::new(move || {
                    let done = ctx.clone();
                    ctx.link.call("command.run", json!({ "id": id }), move |_: Result<serde_json::Value, _>| done.close_menu());
                }) as Rc<dyn Fn()>
            })
        };
        let leader = d.connected && d.mode == Some(RemoteMode::Leader);
        let settings: Rc<dyn Fn()> = {
            let ctx = ctx.clone();
            Rc::new(move || ctx.request(crate::What::RemoteSettings))
        };
        let plain = |text: String, act: Option<Rc<dyn Fn()>>| Entry { text, act, checked: None, submenu: false };
        let entries = vec![
            if d.connected {
                plain(words(RemoteUi::Disconnect), run("remote.disconnect", true))
            } else {
                plain(words(RemoteUi::Connect), run("remote.connect", true))
            },
            Entry { text: words(RemoteUi::MuteRemote), act: run("remote.mute", leader), checked: Some(d.muted), submenu: false },
            plain(words(RemoteUi::SendClipboard), run("remote.push-clipboard", d.connected)),
            plain(words(RemoteUi::CopyLink), run("remote.copy-link", d.connected)),
            plain(words(RemoteUi::SendCtrlAltDel), run("remote.send-sas", leader)),
            plain(words(RemoteUi::Settings), Some(settings)),
        ];
        submenu(&ctx, &window, &shelf, &words(RemoteUi::MenuItem), entries);
    });
}

/// Show a submenu in place of the menu it is in, which it goes back to on the item that opened it. The submenu is given back.
pub(crate) fn submenu(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box, title: &str, entries: Vec<Entry>) -> gtk::Box {
    let main = shelf.last_child();
    let at = main.as_ref().and_then(|main| std::iter::successors(main.first_child(), |w| w.next_sibling()).position(|w| w.has_focus())).unwrap_or(0);
    let back: Rc<dyn Fn()> = {
        let (shelf, main) = (shelf.downgrade(), main.as_ref().map(|m| m.downgrade()));
        Rc::new(move || {
            let (Some(shelf), main) = (shelf.upgrade(), main.as_ref().and_then(glib::WeakRef::upgrade)) else { return };
            // Back to the menu it is in, on the item that opened it.
            if let Some(sub) = shelf.last_child().filter(|w| Some(w) != main.as_ref()) {
                shelf.remove(&sub);
            }
            if let Some(main) = &main {
                main.set_visible(true);
                let opener = std::iter::successors(main.first_child(), |w| w.next_sibling()).nth(at);
                if let Some(opener) = opener {
                    opener.grab_focus();
                }
            }
        })
    };
    let (sub, items) = menu(ctx, window, title, entries, Some(back));
    if let Some(main) = &main {
        main.set_visible(false);
    }
    shelf.append(&sub);
    if let Some(first) = items.first() {
        first.grab_focus();
    }
    sub
}

/// The items of the menu in the order they are shown: NVDA's Preferences menu, then the rest
/// (NVDA's Configuration profiles before its Reset).
const ORDER: [Item; 11] = [
    Item::Settings,
    Item::Dictionaries,
    Item::Symbols,
    Item::Shortcuts,
    Item::Remote,
    Item::Tools,
    Item::Profiles,
    Item::Reset,
    Item::Help,
    Item::Pending,
    Item::Exit,
];

/// NVDA's submenu of speech dictionaries, and Auri's application dictionary
/// in it: that of the application the user was in before the menu.
fn open_dictionaries(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box) {
    use crate::dictionary::Which;
    let open = |which: Which| -> Option<Rc<dyn Fn()>> {
        let ctx = ctx.clone();
        Some(Rc::new(move || ctx.request(crate::What::Dictionary(which))) as Rc<dyn Fn()>)
    };
    let plain = |text: String, act: Option<Rc<dyn Fn()>>| Entry { text, act, checked: None, submenu: false };
    let entries = vec![
        plain(ctx.text(Ui::MenuDefaultDictionary), open(Which::Default)),
        plain(ctx.text(Ui::MenuVoiceDictionary), open(Which::Voice)),
        plain(ctx.text(Ui::MenuTemporaryDictionary), open(Which::Temporary)),
        plain(ctx.text(Ui::MenuApplicationDictionary), open(Which::Application)),
    ];
    submenu(ctx, window, shelf, &ctx.text(Ui::MenuDictionaries), entries);
}

/// NVDA's Tools menu: its check item turns the speech viewer on and off, as
/// NVDA's does, without a word; the window it opens comes up without the keyboard.
/// Under it the add-ons, where NVDA has its add-on store.
fn open_tools(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box) {
    let (ctx, window, shelf) = (ctx.clone(), window.downgrade(), shelf.downgrade());
    let asker = ctx.clone();
    // Asked only whether it is on: nothing that was said.
    asker.link.call(method::SPEECH_VIEWER_GET, json!({ "since": u64::MAX }), move |page: Result<SpeechViewerPage, _>| {
        let (Some(window), Some(shelf)) = (window.upgrade(), shelf.upgrade()) else { return };
        let shown = page.is_ok_and(|p| p.shown);
        let toggle: Rc<dyn Fn()> = {
            let ctx = ctx.clone();
            Rc::new(move || {
                let done = ctx.clone();
                ctx.link.call(method::SPEECH_VIEWER_SET, json!({ "shown": !shown }), move |set: Result<serde_json::Value, _>| {
                    done.close_menu();
                    if set.is_ok() && !shown {
                        done.request(crate::What::SpeechViewer);
                    }
                });
            })
        };
        let addons: Rc<dyn Fn()> = {
            let ctx = ctx.clone();
            Rc::new(move || ctx.request(crate::What::Addons))
        };
        let wine: Rc<dyn Fn()> = {
            let ctx = ctx.clone();
            Rc::new(move || ctx.request(crate::What::Wine))
        };
        // Auri Agent's chat; turned off, the window that comes says so. Auri opens it, as its key
        // does: with the conversation of the application the user came from. Should Auri not
        // do so, the window comes all the same.
        let agent: Rc<dyn Fn()> = {
            let ctx = ctx.clone();
            Rc::new(move || {
                ctx.close_menu();
                let then = ctx.clone();
                ctx.link.call(method::AGENT_OPEN, serde_json::Value::Null, move |opened: Result<serde_json::Value, _>| {
                    if opened.is_err() {
                        then.request(crate::What::AgentChat);
                    }
                });
            })
        };
        let entries = vec![
            Entry { text: ctx.text(Ui::MenuSpeechViewer), act: Some(toggle), checked: Some(shown), submenu: false },
            Entry { text: addon_ui(ctx.language.get(), AddonUi::MenuItem), act: Some(addons), checked: None, submenu: false },
            Entry { text: agent_ui(ctx.language.get(), AgentUi::MenuItem), act: Some(agent), checked: None, submenu: false },
            Entry { text: wine_ui(ctx.language.get(), WineUi::MenuItem), act: Some(wine), checked: None, submenu: false },
        ];
        submenu(&ctx, &window, &shelf, &ctx.text(Ui::MenuTools), entries);
    });
}

/// NVDA's Help menu: its user guide, opened in the browser, its check for updates, and About.
fn open_help(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box, running: &Running) {
    let guide: Rc<dyn Fn()> = {
        let ctx = ctx.clone();
        Rc::new(move || {
            ctx.close_menu();
            crate::help::show(&ctx, None, None, false);
        })
    };
    let about: Rc<dyn Fn()> = {
        let (ctx, window, shelf, running) = (ctx.clone(), window.downgrade(), shelf.downgrade(), running.clone());
        Rc::new(move || {
            if let (Some(window), Some(shelf)) = (window.upgrade(), shelf.upgrade()) {
                activate(&ctx, &window, &shelf, Item::About, &running);
            }
        })
    };
    let plain = |text: String, act: Rc<dyn Fn()>| Entry { text, act: Some(act), checked: None, submenu: false };
    let mut entries = vec![plain(ctx.text(Ui::MenuUserGuide), guide)];
    if running.updates {
        let ctx = ctx.clone();
        entries.push(plain(update_ui(ctx.language.get(), UpdateUi::MenuCheck), Rc::new(move || ctx.request(crate::What::UpdateCheck))));
    }
    entries.push(plain(ctx.text(Ui::MenuAbout), about));
    submenu(ctx, window, shelf, &ctx.text(Ui::MenuHelp), entries);
}

fn activate(ctx: &Rc<Ctx>, window: &gtk::Window, shelf: &gtk::Box, item: Item, running: &Running) {
    match item {
        Item::Settings => ctx.request(crate::What::Settings),
        Item::Dictionaries => open_dictionaries(ctx, window, shelf),
        Item::Symbols => ctx.request(crate::What::Symbols),
        Item::Shortcuts => ctx.request(crate::What::Shortcuts),
        Item::Profiles => ctx.request(crate::What::Profiles),
        Item::Remote => open_remote(ctx, window, shelf),
        Item::Tools => open_tools(ctx, window, shelf),
        Item::Help => open_help(ctx, window, shelf, running),
        Item::Pending => ctx.request(crate::What::UpdatePending),
        Item::About => {
            dialogs::tell(&ctx.app, None, &ctx.text(Ui::AboutTitle), &ctx.text(Ui::AboutText { version: &running.version }), &ctx.text(Ui::Close), || {});
            ctx.close_menu();
        }
        Item::Exit if running.exit_options => ctx.request(crate::What::Exit),
        Item::Exit => {
            // Auri says that it exits; the interface ends with it.
            ctx.close_menu();
            crate::exit::quit(ctx);
        }
        Item::Reset => {
            let answers = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
            let ctx = ctx.clone();
            let (app, title, question) = (ctx.app.clone(), ctx.text(Ui::ResetConfigurationTitle), ctx.text(Ui::ResetConfigurationQuestion));
            let menu = ctx.clone();
            dialogs::ask(&app, None, &title, &question, &answers, (1, 1), move |answer| {
                if answer != 0 {
                    return;
                }
                // Open windows show values that no longer hold.
                settings::close(&ctx);
                shortcuts::close(&ctx);
                let for_answer = ctx.clone();
                ctx.link.call("config.reset", serde_json::Value::Null, move |done: Result<ConfigSetResult, _>| match done {
                    Ok(done) => {
                        // The reset ends every profile: an open Configuration Profiles dialog shows it.
                        let profiles = for_answer.profiles.borrow().clone();
                        if let Some(profiles) = profiles {
                            profiles.describe_again();
                        }
                        settings::report(&for_answer, None, &done, &[]);
                    }
                    Err(failure) => for_answer.failed(None, failure),
                });
            });
            menu.close_menu();
        }
    }
}

#[cfg(test)]
#[path = "menu_tests.rs"]
mod tests;
