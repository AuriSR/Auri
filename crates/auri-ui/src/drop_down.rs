//! The drop-downs of Auri's own windows.
//!
//! A combo box opens with Alt+Down and closes with Alt+Up; on Windows
//! either key does both. The drop-down of the toolkit opens with Space or
//! Enter only, so the two keys are given to it here: for every drop-down
//! of Auri's windows, whether or not Auri takes keys in the session.
//!
//! While the list is closed the arrows and the letters choose at once, as
//! in a combo box of Windows: another choice is chosen without opening it.
//!
//! The list that opens is gone through with the keys of a combo box as
//! well, and they are taken here rather than left to the toolkit. Observed
//! with GTK 4.24: the list opens with the focus on its first choice, not
//! on the one that is chosen, and when the two differ the first arrow key
//! pressed in it does nothing. Here the list opens on the choice that is
//! chosen, every key moves, and a letter goes to the next choice that
//! starts with it.
//!
//! The toolkit reports that another choice was chosen in a closed list the
//! first time only (GTK 4.24), and the choices after it would not be said.

use gtk::prelude::*;
use gtk::{gdk, glib};
use std::cell::Cell;
use std::rc::Rc;

/// With one of these held a key is not one that moves through the choices.
const MODIFIERS: gdk::ModifierType = gdk::ModifierType::CONTROL_MASK.union(gdk::ModifierType::ALT_MASK).union(gdk::ModifierType::SUPER_MASK);
/// Choices that Page Up and Page Down go by.
const PAGE: u32 = 10;

/// A drop-down that holds `labels`, and that Alt+Down and Alt+Up open and close.
pub fn drop_down(labels: &[&str]) -> gtk::DropDown {
    let chooser = gtk::DropDown::from_strings(labels);
    let keys = gtk::EventControllerKey::new();
    // Before what is inside has the key.
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let target = chooser.downgrade();
    keys.connect_key_pressed(move |_, key, _, state| match target.upgrade() {
        Some(chooser) if opens_or_closes(key, state) => {
            open_or_close(&chooser);
            glib::Propagation::Stop
        }
        Some(chooser) if !state.intersects(MODIFIERS) => {
            let (now, choices) = (chooser.selected(), self::labels(&chooser));
            match goes_to(key, now, &choices).filter(|_| !choices.is_empty()) {
                None => glib::Propagation::Proceed,
                Some(to) => {
                    if to != now {
                        chooser.set_selected(to);
                    }
                    glib::Propagation::Stop
                }
            }
        }
        _ => glib::Propagation::Proceed,
    });
    chooser.add_controller(keys);
    // A new label is reported as a new name each time, and Auri then reads what is chosen. The name itself stays the
    // one of the text beside the drop-down: each of them is labelled by one, which goes before a label of its own.
    chooser.connect_selected_notify(|chooser| {
        if let Some(choice) = chooser.selected_item().and_downcast::<gtk::StringObject>() {
            chooser.update_property(&[gtk::accessible::Property::Label(&choice.string())]);
        }
    });
    // The list is a surface of its own: a key pressed in it does not come
    // by the drop-down, and is heard on the list itself.
    if let Some(popup) = part::<gtk::Popover>(chooser.upcast_ref()) {
        listen_in_list(&popup, &chooser);
    }
    chooser
}

/// The first widget of kind `T` inside `of`, however deep.
fn part<T: IsA<gtk::Widget>>(of: &gtk::Widget) -> Option<T> {
    let mut child = of.first_child();
    while let Some(widget) = child {
        child = widget.next_sibling();
        match widget.downcast::<T>() {
            Ok(found) => return Some(found),
            Err(widget) => {
                if let Some(found) = part::<T>(&widget) {
                    return Some(found);
                }
            }
        }
    }
    None
}

/// The keys of the open list of `chooser`, heard on the `popup` that shows it.
fn listen_in_list(popup: &gtk::Popover, chooser: &gtk::DropDown) {
    // The choice the focus is on while the list is open.
    let at = Rc::new(Cell::new(0u32));
    let go = {
        let (popup, at) = (popup.downgrade(), at.clone());
        Rc::new(move |to: u32| {
            let Some(list) = popup.upgrade().and_then(|popup| part::<gtk::ListView>(popup.upcast_ref())) else { return false };
            at.set(to);
            // Shown as the arrow keys of the toolkit show it. What the
            // drop-down holds changes only when a choice is taken with Enter.
            list.scroll_to(to, gtk::ListScrollFlags::FOCUS | gtk::ListScrollFlags::SELECT, None);
            true
        })
    };
    {
        let (chooser, go) = (chooser.downgrade(), go.clone());
        popup.connect_map(move |_| {
            let Some(chooser) = chooser.upgrade() else { return };
            let chosen = Some(chooser.selected()).filter(|chosen| *chosen != gtk::INVALID_LIST_POSITION).unwrap_or(0);
            // Once the list has put the focus where it puts it by itself.
            let go = go.clone();
            glib::idle_add_local_once(move || {
                go(chosen);
            });
        });
    }
    let keys = gtk::EventControllerKey::new();
    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    let target = chooser.downgrade();
    keys.connect_key_pressed(move |_, key, _, state| {
        let Some(chooser) = target.upgrade() else { return glib::Propagation::Proceed };
        if opens_or_closes(key, state) {
            open_or_close(&chooser);
            return glib::Propagation::Stop;
        }
        if state.intersects(MODIFIERS) {
            return glib::Propagation::Proceed;
        }
        match goes_to(key, at.get(), &labels(&chooser)) {
            // Enter, Space, Escape, Tab: the list's own.
            None => glib::Propagation::Proceed,
            Some(to) if to == at.get() => glib::Propagation::Stop,
            Some(to) if go(to) => glib::Propagation::Stop,
            Some(_) => glib::Propagation::Proceed,
        }
    });
    popup.add_controller(keys);
}

/// Where `key` leads from the choice `at` of `labels`, when it is one that
/// moves: an arrow or a letter. No choice starts with the letter: it stays,
/// and the letter is not the toolkit's to search for.
fn goes_to(key: gdk::Key, at: u32, labels: &[String]) -> Option<u32> {
    match Step::of(key) {
        Some(step) => Some(step.from(at, labels.len() as u32)),
        None => {
            let letter = key.to_unicode().filter(|letter| !letter.is_whitespace() && !letter.is_control())?;
            Some(by_letter(letter, at, labels).unwrap_or(at))
        }
    }
}

/// What the choices of `chooser` are called, in their order.
fn labels(chooser: &gtk::DropDown) -> Vec<String> {
    let Some(model) = chooser.model() else { return Vec::new() };
    (0..model.n_items()).map(|i| model.item(i).and_downcast::<gtk::StringObject>().map(|s| s.string().to_string()).unwrap_or_default()).collect()
}

/// A key that moves through the choices of an open list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Step {
    By(i64),
    First,
    Last,
}

impl Step {
    fn of(key: gdk::Key) -> Option<Step> {
        Some(match key {
            gdk::Key::Down | gdk::Key::KP_Down => Step::By(1),
            gdk::Key::Up | gdk::Key::KP_Up => Step::By(-1),
            gdk::Key::Page_Down | gdk::Key::KP_Page_Down => Step::By(i64::from(PAGE)),
            gdk::Key::Page_Up | gdk::Key::KP_Page_Up => Step::By(-i64::from(PAGE)),
            gdk::Key::Home | gdk::Key::KP_Home => Step::First,
            gdk::Key::End | gdk::Key::KP_End => Step::Last,
            _ => return None,
        })
    }

    /// Where the step leads from the choice `at` of `count`: never past an end.
    fn from(self, at: u32, count: u32) -> u32 {
        let last = i64::from(count.saturating_sub(1));
        match self {
            Step::By(by) => (i64::from(at) + by).clamp(0, last) as u32,
            Step::First => 0,
            Step::Last => last as u32,
        }
    }
}

/// The next choice after `at` that starts with `letter`, around the end of
/// the list; the one at `at` itself when it is the only one. Capitals and
/// small letters are the same letter, in Turkish too (I and ı, İ and i).
fn by_letter(letter: char, at: u32, labels: &[String]) -> Option<u32> {
    let same =
        |other: char| letter.to_lowercase().next() == other.to_lowercase().next() || letter.to_uppercase().next() == other.to_uppercase().next();
    let count = labels.len() as u32;
    (1..=count).map(|by| (at + by) % count).find(|i| labels[*i as usize].trim_start().chars().next().is_some_and(same))
}

/// Alt with the arrow up or down, and with nothing else.
fn opens_or_closes(key: gdk::Key, state: gdk::ModifierType) -> bool {
    let others = gdk::ModifierType::CONTROL_MASK | gdk::ModifierType::SHIFT_MASK | gdk::ModifierType::SUPER_MASK;
    let arrow = matches!(key, gdk::Key::Down | gdk::Key::Up | gdk::Key::KP_Down | gdk::Key::KP_Up);
    arrow && state.contains(gdk::ModifierType::ALT_MASK) && !state.intersects(others)
}

/// Close the list of the drop-down when it is open, and open it when it
/// is not: through the button of it, which shows the list while it is
/// pressed in. At once, where activating the drop-down would wait for the
/// button to be shown pressed first.
fn open_or_close(chooser: &gtk::DropDown) {
    match chooser.first_child().and_then(|part| part.downcast::<gtk::ToggleButton>().ok()) {
        Some(button) => button.set_active(!button.is_active()),
        None => {
            chooser.activate();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list of the drop-down, while it is shown.
    fn open_list(chooser: &gtk::DropDown) -> Option<gtk::Popover> {
        part::<gtk::Popover>(chooser.upcast_ref()).filter(|list| list.is_visible())
    }

    #[test]
    fn only_alt_with_an_arrow_up_or_down_opens_and_closes() {
        let alt = gdk::ModifierType::ALT_MASK;
        assert!(opens_or_closes(gdk::Key::Down, alt) && opens_or_closes(gdk::Key::Up, alt) && opens_or_closes(gdk::Key::KP_Down, alt));
        // Lock keys that are on change nothing.
        assert!(opens_or_closes(gdk::Key::Down, alt | gdk::ModifierType::LOCK_MASK));
        assert!(!opens_or_closes(gdk::Key::Down, gdk::ModifierType::empty()), "the arrow alone goes through the choices");
        assert!(!opens_or_closes(gdk::Key::Down, alt | gdk::ModifierType::CONTROL_MASK));
        assert!(!opens_or_closes(gdk::Key::Left, alt) && !opens_or_closes(gdk::Key::space, alt));
    }

    #[test]
    fn the_keys_of_the_list_move_by_one_by_a_page_and_to_the_ends() {
        let step = |key, at| Step::of(key).map(|step| step.from(at, 142));
        assert_eq!(step(gdk::Key::Down, 124), Some(125));
        assert_eq!(step(gdk::Key::Up, 124), Some(123));
        assert_eq!(step(gdk::Key::Page_Down, 124), Some(134));
        assert_eq!(step(gdk::Key::Page_Up, 124), Some(114));
        assert_eq!((step(gdk::Key::Home, 124), step(gdk::Key::End, 124)), (Some(0), Some(141)));
        // Never past an end.
        assert_eq!((step(gdk::Key::Down, 141), step(gdk::Key::Page_Down, 135)), (Some(141), Some(141)));
        assert_eq!((step(gdk::Key::Up, 0), step(gdk::Key::Page_Up, 4)), (Some(0), Some(0)));
        // A list without choices has nowhere to go.
        assert_eq!(Step::By(1).from(0, 0), 0);
        // Enter, Space and Escape stay the list's own.
        assert_eq!((step(gdk::Key::Return, 3), step(gdk::Key::space, 3), step(gdk::Key::Escape, 3)), (None, None, None));
    }

    #[test]
    fn a_letter_goes_to_the_next_choice_that_starts_with_it_and_around() {
        let labels: Vec<String> = ["Default", "Tamil, ta", "Tatar, tt", "Turkish, tr", "Urdu, ur", "İnterlingua", "Irish"].map(String::from).to_vec();
        assert_eq!(by_letter('t', 0, &labels), Some(1));
        assert_eq!(by_letter('t', 1, &labels), Some(2));
        assert_eq!(by_letter('T', 3, &labels), Some(1), "after the last of them, the first again");
        assert_eq!(by_letter('u', 4, &labels), Some(4), "the only one stays");
        assert_eq!(by_letter('x', 2, &labels), None);
        // Turkish: the dotted and the dotless i, each with its capital.
        assert_eq!(by_letter('i', 0, &labels), Some(5));
        assert_eq!(by_letter('ı', 0, &labels), Some(6));
        assert_eq!(by_letter('t', 0, &[]), None);
    }

    #[test]
    fn the_keys_open_a_drop_down_that_is_closed_and_close_one_that_is_open() {
        crate::testing::with_toolkit(|| {
            let window = gtk::Window::new();
            let chooser = drop_down(&["desktop", "laptop"]);
            window.set_child(Some(&chooser));
            window.present();
            assert!(open_list(&chooser).is_none(), "it starts closed");
            open_or_close(&chooser);
            assert!(open_list(&chooser).is_some(), "the key opened it");
            open_or_close(&chooser);
            assert!(open_list(&chooser).is_none(), "the key closed it");
            window.destroy();
        });
    }
}
