//! Small windows that say something or ask a question.
//!
//! Each has a title, says what it asks in a label, has a default button,
//! and closes on Escape with the answer that changes nothing.

use gtk::prelude::*;
use gtk::{gdk, gio, glib};
use std::cell::RefCell;
use std::rc::Rc;

/// What is run with the answer to a question and its window, once.
type Answer = Rc<RefCell<Option<Box<dyn FnOnce(usize, gtk::Window)>>>>;

thread_local! {
    /// The questions and messages shown, held weakly: NVDA's modal message boxes.
    static SHOWN: RefCell<Vec<gtk::glib::WeakRef<gtk::Window>>> = const { RefCell::new(Vec::new()) };
}

/// The question or message shown last that still waits for an answer.
/// While there is one, NVDA's menu, settings and dialogs do not open.
pub fn pending() -> Option<gtk::Window> {
    SHOWN.with(|shown| {
        let mut shown = shown.borrow_mut();
        shown.retain(|w| w.upgrade().is_some_and(|w| w.is_visible()));
        shown.last().and_then(|w| w.upgrade())
    })
}

/// Show a question. `buttons` are its answers in order; Enter gives the
/// first of the two places given (the default), Escape and closing the
/// window the second (the answer that changes nothing). `then` is run
/// once, with the place of the answer in `buttons`.
pub fn ask(
    app: &gtk::Application,
    parent: Option<&gtk::Window>,
    title: &str,
    text: &str,
    buttons: &[String],
    answers: (usize, usize),
    then: impl FnOnce(usize) + 'static,
) {
    ask_with(app, parent, title, text, None, buttons, answers, then);
}

/// [`ask`], with `extra` (a check box) under the text, before the buttons.
#[allow(clippy::too_many_arguments)]
pub fn ask_with(
    app: &gtk::Application,
    parent: Option<&gtk::Window>,
    title: &str,
    text: &str,
    extra: Option<&gtk::Widget>,
    buttons: &[String],
    answers: (usize, usize),
    then: impl FnOnce(usize) + 'static,
) {
    ask_and_keep(app, parent, title, text, extra, buttons, answers, move |which, window| {
        window.destroy();
        then(which);
    });
}

/// [`ask_with`], with the window left to `then`, which takes it away: once another is there, so that the application
/// behind them does not get the focus in between. The window is given back, for who has to take it away unanswered.
#[allow(clippy::too_many_arguments)]
pub fn ask_and_keep(
    app: &gtk::Application,
    parent: Option<&gtk::Window>,
    title: &str,
    text: &str,
    extra: Option<&gtk::Widget>,
    buttons: &[String],
    (default, cancel): (usize, usize),
    then: impl FnOnce(usize, gtk::Window) + 'static,
) -> gtk::Window {
    let window =
        gtk::Window::builder().application(app).title(title).modal(true).resizable(false).accessible_role(gtk::AccessibleRole::AlertDialog).build();
    if let Some(parent) = parent {
        window.set_transient_for(Some(parent));
    }
    let content = gtk::Box::builder()
        .orientation(gtk::Orientation::Vertical)
        .spacing(12)
        .margin_top(16)
        .margin_bottom(16)
        .margin_start(16)
        .margin_end(16)
        .build();
    let label = gtk::Label::builder().label(text).wrap(true).max_width_chars(60).xalign(0.0).build();
    // A question that is all in its title has no text of its own.
    if !text.is_empty() {
        content.append(&label);
    }
    if let Some(extra) = extra {
        content.append(extra);
    }
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).halign(gtk::Align::End).build();
    let answer: Answer = Rc::new(RefCell::new(Some(Box::new(then))));
    // The buttons hold the dialog weakly: one that is closed is let go.
    let give = {
        let (answer, window) = (answer.clone(), window.downgrade());
        move |which: usize| {
            let then = answer.borrow_mut().take();
            if let (Some(then), Some(window)) = (then, window.upgrade()) {
                then(which, window);
            }
        }
    };
    let mut first = None;
    for (i, text) in buttons.iter().enumerate() {
        let button = gtk::Button::builder().label(text.as_str()).build();
        button.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
        let give = give.clone();
        button.connect_clicked(move |_| give(i));
        row.append(&button);
        if i == default {
            first = Some(button);
        }
    }
    content.append(&row);
    window.set_child(Some(&content));
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let give = give.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape {
                give(cancel);
                return gtk::glib::Propagation::Stop;
            }
            gtk::glib::Propagation::Proceed
        });
    }
    window.add_controller(keys);
    {
        let give = give.clone();
        window.connect_close_request(move |_| {
            give(cancel);
            gtk::glib::Propagation::Stop
        });
    }
    if let Some(button) = &first {
        window.set_default_widget(Some(button));
    }
    SHOWN.with(|shown| shown.borrow_mut().push(window.downgrade()));
    window.present();
    if let Some(button) = first {
        button.grab_focus();
    }
    crate::shown(&window);
    // One over no window of Auri's was opened by a key or came by itself:
    // the toolkit does not always report the focus of such a window, and
    // Auri would say nothing of a question that has the keyboard.
    if parent.is_none() {
        crate::opened_by_a_key(&window);
    }
    window
}

/// Show a message with one button that closes it.
pub fn tell(app: &gtk::Application, parent: Option<&gtk::Window>, title: &str, text: &str, close: &str, then: impl FnOnce() + 'static) {
    ask(app, parent, title, text, &[close.to_string()], (0, 0), move |_| then());
}

/// The row of OK and Cancel at the foot of a window, on its right. It
/// spans the window, its buttons after a space that fills it: a row that
/// is itself put on the right under a row on the left is passed over by
/// Tab (observed with GTK 4.24).
pub fn closing_row() -> gtk::Box {
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).hexpand(true).build();
    row.append(&gtk::Box::builder().hexpand(true).build());
    row
}

/// GTK 4 moves from row to row of a list on Tab. Here, as in NVDA's lists,
/// Tab leaves the list for `next` and Shift+Tab for `previous`; Tab from
/// `into`, the field before it, goes to the row that is chosen.
pub fn tab_past_rows(list: &gtk::ListBox, previous: &gtk::Widget, next: &gtk::Widget, into: Option<&gtk::Widget>) {
    let back =
        |key: gtk::gdk::Key, state: gtk::gdk::ModifierType| state.contains(gtk::gdk::ModifierType::SHIFT_MASK) || key == gtk::gdk::Key::ISO_Left_Tab;
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let (previous, next) = (previous.downgrade(), next.downgrade());
        keys.connect_key_pressed(move |_, key, _, state| {
            if !matches!(key, gtk::gdk::Key::Tab | gtk::gdk::Key::ISO_Left_Tab) {
                return gtk::glib::Propagation::Proceed;
            }
            let to = if back(key, state) { previous.upgrade() } else { next.upgrade() };
            if let Some(to) = to {
                to.grab_focus();
            }
            gtk::glib::Propagation::Stop
        });
    }
    list.add_controller(keys);
    let Some(into) = into else { return };
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let list = list.downgrade();
    keys.connect_key_pressed(move |_, key, _, state| {
        let row = list.upgrade().and_then(|l| l.selected_row());
        match row {
            Some(row) if key == gtk::gdk::Key::Tab && !back(key, state) => {
                row.grab_focus();
                gtk::glib::Propagation::Stop
            }
            _ => gtk::glib::Propagation::Proceed,
        }
    });
    into.add_controller(keys);
}

/// Enter is OK in Auri's windows as in NVDA's settings dialogs: everywhere
/// but on a button, which it presses, and in a list a drop-down opened.
pub fn enter_is_ok(window: &gtk::Window, key: gtk::gdk::Key, state: gtk::gdk::ModifierType) -> bool {
    let modified = state.intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::ALT_MASK | gtk::gdk::ModifierType::SUPER_MASK);
    if !matches!(key, gtk::gdk::Key::Return | gtk::gdk::Key::KP_Enter) || modified {
        return false;
    }
    let focus = gtk::prelude::GtkWindowExt::focus(window);
    let in_popup = focus.as_ref().is_some_and(|w| w.ancestor(gtk::Popover::static_type()).is_some());
    !in_popup && !focus.as_ref().is_some_and(crate::enter_presses)
}

/// What a handler of a window does with the window's state, while the
/// state is there. A handler on a widget of the window holds it weakly: the
/// state holds the window and its widgets, and a handler that held the
/// state would keep a closed window in memory for good.
pub fn weakly<T: 'static>(state: &Rc<T>, act: impl Fn(&Rc<T>) + 'static) -> impl Fn() + 'static {
    let weak = Rc::downgrade(state);
    move || {
        if let Some(state) = weak.upgrade() {
            act(&state);
        }
    }
}

/// Each key pressed in `widget` goes to `take` before anything in it gets
/// it. The state is held weakly (see [`weakly`]).
pub fn keys_to<T: 'static>(
    widget: &impl IsA<gtk::Widget>,
    state: &Rc<T>,
    take: impl Fn(&Rc<T>, gdk::Key, gdk::ModifierType) -> glib::Propagation + 'static,
) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = Rc::downgrade(state);
    keys.connect_key_pressed(move |_, key, _, modifiers| weak.upgrade().map_or(glib::Propagation::Proceed, |state| take(&state, key, modifiers)));
    widget.add_controller(keys);
}

/// Escape closes the window for good, wherever the focus is in it.
pub fn escape_destroys(window: &gtk::Window) {
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let weak = window.downgrade();
    keys.connect_key_pressed(move |_, key, _, _| match weak.upgrade() {
        Some(window) if key == gdk::Key::Escape => {
            window.destroy();
            glib::Propagation::Stop
        }
        _ => glib::Propagation::Proceed,
    });
    window.add_controller(keys);
}

/// `button` closes the window for good.
pub fn destroys(button: &gtk::Button, window: &gtk::Window) {
    let weak = window.downgrade();
    button.connect_clicked(move |_| {
        if let Some(window) = weak.upgrade() {
            window.destroy();
        }
    });
}

/// The context menu of a list, while it is open.
#[derive(Default)]
pub struct ContextMenu(Rc<RefCell<Option<gtk::PopoverMenu>>>);

impl ContextMenu {
    /// Open the menu of `model` at the row of `list` that is chosen.
    pub fn open(&self, list: &gtk::ListBox, model: &gio::Menu) {
        self.close();
        let popover = gtk::PopoverMenu::from_model(Some(model));
        popover.set_parent(list);
        popover.set_has_arrow(false);
        if let Some(bounds) = list.selected_row().and_then(|row| row.compute_bounds(list)) {
            let (x, y, width, height) = (bounds.x() as i32, bounds.y() as i32, bounds.width() as i32, bounds.height() as i32);
            popover.set_pointing_to(Some(&gdk::Rectangle::new(x, y, width, height)));
        }
        // Let go once closed, after what was chosen in it was done.
        let weak = Rc::downgrade(&self.0);
        popover.connect_closed(move |closed| {
            let (weak, closed) = (weak.clone(), closed.clone());
            glib::idle_add_local_once(move || {
                if let Some(open) = weak.upgrade().map(ContextMenu).filter(|open| open.0.borrow().as_ref() == Some(&closed)) {
                    open.close();
                }
            });
        });
        *self.0.borrow_mut() = Some(popover.clone());
        popover.popup();
    }

    /// Whether it is on the screen.
    pub fn is_open(&self) -> bool {
        self.0.borrow().as_ref().is_some_and(|menu| menu.is_visible())
    }

    /// Close it, if it is open, and let go of it.
    pub fn close(&self) {
        let menu = self.0.borrow_mut().take();
        if let Some(menu) = menu {
            menu.popdown();
            // GTK 4.14 leaves the focus in a menu that is gone, and the menu in memory with it.
            let window = menu.root().and_downcast::<gtk::Window>();
            let inside = window.and_then(|w| gtk::prelude::GtkWindowExt::focus(&w)).is_some_and(|focus| focus.is_ancestor(&menu));
            if let Some(list) = menu.parent().filter(|_| inside) {
                list.grab_focus();
            }
            menu.unparent();
        }
    }
}
