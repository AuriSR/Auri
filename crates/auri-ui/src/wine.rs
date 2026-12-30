//! The window of the Wine prefixes (Tools in Auri's menu): the prefixes
//! there are, as `auri wine list` finds them, and Auri set up in them and
//! removed, as `auri wine setup` and `unsetup` do it.
//!
//! The `auri` program does the work, in a process of its own: the window
//! answers meanwhile, and closing it stops nothing half way.

use crate::{dialogs, Ctx};
use auri_i18n::{wine_ui, Ui, WineUi};
use auri_protocol::{WinePrefix, WINE_IN_USE, WINE_UNKNOWN};
use gtk::prelude::*;
use gtk::{gio, glib};
use std::cell::{Cell, RefCell};
use std::ffi::OsString;
use std::path::PathBuf;
use std::rc::Rc;

/// The name of the window, by which the one that is open is found.
const WINDOW_NAME: &str = "auri-wine";

/// What is done to a prefix.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Change {
    SetUp,
    Remove,
}

/// The window's state; its handlers, and those of its dialogs, hold it weakly, and the window holds it until it is closed.
struct Win {
    ctx: Rc<Ctx>,
    window: glib::WeakRef<gtk::Window>,
    program: PathBuf,
    /// What is said above the list.
    note: gtk::Label,
    list: gtk::ListBox,
    client: gtk::CheckButton,
    set_up: gtk::Button,
    remove: gtk::Button,
    another: gtk::Button,
    refresh: gtk::Button,
    close: gtk::Button,
    prefixes: RefCell<Vec<WinePrefix>>,
    /// The `auri` program is at work.
    busy: Cell<bool>,
}

/// The `auri` program: beside this one, or else wherever the search path finds it.
pub fn program() -> PathBuf {
    let beside = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|dir| dir.join("auri")));
    beside.filter(|p| p.is_file()).unwrap_or_else(|| PathBuf::from("auri"))
}

/// Open the window; one at a time: the one that is open comes to the front.
pub fn open(ctx: &Rc<Ctx>) {
    ctx.close_menu();
    if let Some(open) = ctx.app.windows().into_iter().find(|w| w.widget_name() == WINDOW_NAME) {
        return crate::front::bring(&open);
    }
    show(ctx, program());
}

fn show(ctx: &Rc<Ctx>, program: PathBuf) -> Rc<Win> {
    let words = |text: WineUi<'_>| wine_ui(ctx.language.get(), text);
    let window = gtk::Window::builder()
        .application(&ctx.app)
        .name(WINDOW_NAME)
        .title(words(WineUi::Title).as_str())
        .default_width(640)
        .default_height(420)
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
    let note = gtk::Label::builder().label(words(WineUi::About)).xalign(0.0).wrap(true).build();
    all.append(&note);
    let name = words(WineUi::Prefixes);
    let heading = gtk::Label::builder().label(name.as_str()).xalign(0.0).build();
    all.append(&heading);
    let list = gtk::ListBox::builder().selection_mode(gtk::SelectionMode::Browse).activate_on_single_click(false).build();
    list.update_property(&[gtk::accessible::Property::Label(name.as_str())]);
    list.update_relation(&[gtk::accessible::Relation::LabelledBy(&[heading.upcast_ref()])]);
    all.append(&gtk::ScrolledWindow::builder().hscrollbar_policy(gtk::PolicyType::Never).vexpand(true).min_content_height(160).child(&list).build());
    let client = gtk::CheckButton::with_mnemonic(&words(WineUi::Client));
    all.append(&client);
    let button = |text: &str, row: &gtk::Box| {
        let b = gtk::Button::with_mnemonic(text);
        row.append(&b);
        b
    };
    let row = gtk::Box::builder().orientation(gtk::Orientation::Horizontal).spacing(8).build();
    let (set_up, remove) = (button(&words(WineUi::SetUp), &row), button(&words(WineUi::Remove), &row));
    let (another, refresh) = (button(&words(WineUi::Another), &row), button(&words(WineUi::Refresh), &row));
    all.append(&row);
    let closing = dialogs::closing_row();
    let close = button(&ctx.text(Ui::Close), &closing);
    all.append(&closing);
    window.set_child(Some(&all));
    let win = Rc::new(Win {
        ctx: ctx.clone(),
        window: window.downgrade(),
        program,
        note,
        list,
        client,
        set_up,
        remove,
        another,
        refresh,
        close,
        prefixes: RefCell::new(Vec::new()),
        busy: Cell::new(false),
    });
    win.connect(&window);
    let kept = RefCell::new(Some(win.clone()));
    window.connect_destroy(move |_| drop(kept.take()));
    window.present();
    win.list.grab_focus();
    crate::shown(&window);
    win.look(None);
    win
}

impl Win {
    fn words(&self, text: WineUi<'_>) -> String {
        wine_ui(self.ctx.language.get(), text)
    }

    fn connect(self: &Rc<Self>, window: &gtk::Window) {
        use dialogs::weakly;
        // The check box is of the prefix come to; what the user makes of it stays until then.
        let come_to = weakly(self, |w| {
            w.client.set_active(w.chosen().is_none_or(|p| p.client));
            w.update();
        });
        self.list.connect_row_selected(move |_, _| come_to());
        let press = |button: &gtk::Button, act: fn(&Rc<Win>)| {
            let act = weakly(self, act);
            button.connect_clicked(move |_| act());
        };
        press(&self.set_up, |w| w.with_chosen(|w, p| w.change(Change::SetUp, WinePrefix { client: w.client.is_active(), ..p }, None)));
        press(&self.remove, |w| w.with_chosen(|w, p| w.change(Change::Remove, p, None)));
        press(&self.another, Win::choose_prefix);
        press(&self.refresh, |w| w.look(w.chosen().map(|p| p.path)));
        dialogs::destroys(&self.close, window);
        dialogs::escape_destroys(window);
        dialogs::tab_past_rows(&self.list, self.close.upcast_ref(), self.client.upcast_ref(), Some(self.close.upcast_ref()));
    }

    fn chosen(&self) -> Option<WinePrefix> {
        let at = self.list.selected_row().and_then(|r| usize::try_from(r.index()).ok())?;
        self.prefixes.borrow().get(at).cloned()
    }

    fn with_chosen(self: &Rc<Self>, act: impl FnOnce(&Rc<Self>, WinePrefix)) {
        if let Some(prefix) = self.chosen() {
            act(self, prefix);
        }
    }

    /// The check box and the buttons can be used as the prefix chosen has it.
    fn update(&self) {
        let (chosen, idle) = (self.chosen(), !self.busy.get());
        self.client.set_sensitive(idle && chosen.is_some());
        self.set_up.set_sensitive(idle && chosen.is_some());
        self.remove.set_sensitive(idle && chosen.is_some_and(|p| p.set_up));
        self.another.set_sensitive(idle);
        self.refresh.set_sensitive(idle);
    }

    /// Have the `auri` program do something, and then `then` with its exit status, and what it wrote; nothing else is
    /// begun meanwhile.
    fn run(self: &Rc<Self>, arguments: Vec<OsString>, then: impl FnOnce(&Rc<Self>, Option<i32>, String, String) + 'static) {
        if self.busy.replace(true) {
            return;
        }
        // The buttons go out of use: the keyboard stays in the window.
        self.list.grab_focus();
        self.update();
        let all: Vec<OsString> = std::iter::once(self.program.clone().into_os_string()).chain(arguments).collect();
        let words: Vec<&std::ffi::OsStr> = all.iter().map(OsString::as_os_str).collect();
        // Held until the program has ended: how it went is said though the window was closed meanwhile.
        let win = self.clone();
        let done = move |status: Option<i32>, out: String, err: String| {
            win.busy.set(false);
            win.update();
            then(&win, status, out, err);
        };
        match gio::Subprocess::newv(&words, gio::SubprocessFlags::STDOUT_PIPE | gio::SubprocessFlags::STDERR_PIPE) {
            Ok(process) => {
                let asked = process.clone();
                asked.communicate_utf8_async(None, gio::Cancellable::NONE, move |read| {
                    let status = process.has_exited().then(|| process.exit_status());
                    match read {
                        Ok((out, err)) => done(status, out.unwrap_or_default().into(), err.unwrap_or_default().into()),
                        Err(e) => done(None, String::new(), e.to_string()),
                    }
                });
            }
            Err(e) => done(None, String::new(), e.to_string()),
        }
    }

    /// Look for the prefixes, and list them, on the one at `path`.
    fn look(self: &Rc<Self>, path: Option<String>) {
        self.run(vec!["wine".into(), "list".into(), "--json".into()], move |win, status, out, err| {
            if win.window.upgrade().is_none() {
                return;
            }
            match serde_json::from_str::<Vec<WinePrefix>>(&out).ok().filter(|_| status == Some(0)) {
                Some(prefixes) => win.fill(prefixes, path.as_deref()),
                None => win.not_done(&err),
            }
        });
    }

    fn fill(&self, prefixes: Vec<WinePrefix>, path: Option<&str>) {
        // The rows go while the prefixes of before are still there, as each that is chosen meanwhile is read of them.
        self.list.remove_all();
        for p in &prefixes {
            let text = self.words(WineUi::Row { name: &p.name, launcher: &p.launcher, set_up: p.set_up, path: &p.path });
            let row = gtk::ListBoxRow::new();
            row.set_child(Some(&gtk::Label::builder().label(text.as_str()).xalign(0.0).wrap(true).build()));
            row.update_property(&[gtk::accessible::Property::Label(text.as_str())]);
            self.list.append(&row);
        }
        self.note.set_label(&self.words(if prefixes.is_empty() { WineUi::Nothing } else { WineUi::About }));
        let at = path.and_then(|path| prefixes.iter().position(|p| p.path == path)).unwrap_or(0);
        *self.prefixes.borrow_mut() = prefixes;
        match self.list.row_at_index(at as i32) {
            Some(row) => {
                self.list.select_row(Some(&row));
                row.grab_focus();
            }
            None => {
                self.another.grab_focus();
            }
        }
        self.update();
    }

    /// Set the prefix up, with Auri's client library when `prefix.client` says so (the check box is of the prefix chosen
    /// in the list, which may be another), or remove Auri from it; say so, and list the prefixes anew. `loader` is the prefix's own Wine, when the user had to show it.
    fn change(self: &Rc<Self>, change: Change, prefix: WinePrefix, loader: Option<PathBuf>) {
        if change == Change::SetUp && prefix.wine.is_none() && loader.is_none() {
            return self.choose_wine(change, prefix);
        }
        let mut arguments: Vec<OsString> = vec!["wine".into(), if change == Change::SetUp { "setup" } else { "unsetup" }.into()];
        if change == Change::SetUp && !prefix.client {
            arguments.push("--no-client".into());
        }
        if let Some(loader) = loader {
            arguments.extend(["--loader".into(), loader.into_os_string()]);
        }
        arguments.extend(["--".into(), prefix.path.clone().into()]);
        self.list.announce(&self.words(WineUi::Working), gtk::AccessibleAnnouncementPriority::Medium);
        self.run(arguments, move |win, status, _, err| match status.and_then(|s| u8::try_from(s).ok()) {
            Some(0) => {
                let weak = Rc::downgrade(win);
                let name = &prefix.name;
                let done = win.words(if change == Change::SetUp { WineUi::Done { name } } else { WineUi::Removed { name } });
                win.tell(&done, move || {
                    if let Some(win) = weak.upgrade().filter(|w| w.window.upgrade().is_some()) {
                        win.look(Some(prefix.path));
                    }
                });
            }
            Some(WINE_IN_USE) => win.tell(&win.words(WineUi::InUse { name: &prefix.name }), || {}),
            Some(WINE_UNKNOWN) => win.choose_wine(change, prefix),
            _ => win.not_done(&err),
        });
    }

    fn tell(&self, text: &str, then: impl FnOnce() + 'static) {
        dialogs::tell(&self.ctx.app, self.window.upgrade().as_ref(), &self.words(WineUi::Title), text, &self.ctx.text(Ui::Ok), then);
    }

    fn not_done(&self, why: &str) {
        let why = why.trim();
        self.tell(&self.words(WineUi::NotDone { why: why.strip_prefix("auri: ").unwrap_or(why) }), || {});
    }

    /// Have the user show the prefix's own Wine, which its launcher's files do not name, and change it with that.
    fn choose_wine(self: &Rc<Self>, change: Change, prefix: WinePrefix) {
        let dialog = gtk::FileDialog::builder().title(self.words(WineUi::ChooseWine { name: &prefix.name })).modal(true).build();
        let weak = Rc::downgrade(self);
        dialog.open(self.window.upgrade().as_ref(), gio::Cancellable::NONE, move |chosen| {
            if let (Some(win), Some(wine)) = (weak.upgrade(), chosen.ok().and_then(|f| f.path())) {
                win.change(change, prefix, Some(wine));
            }
        });
    }

    /// Have the user show the folder of a prefix that is not listed.
    fn choose_prefix(self: &Rc<Self>) {
        let dialog = gtk::FileDialog::builder().title(self.words(WineUi::Title)).modal(true).build();
        let weak = Rc::downgrade(self);
        dialog.select_folder(self.window.upgrade().as_ref(), gio::Cancellable::NONE, move |chosen| {
            if let (Some(win), Some(folder)) = (weak.upgrade(), chosen.ok().and_then(|f| f.path())) {
                win.add(folder);
            }
        });
    }

    /// Set up the prefix in `folder`. Where there is none, Wine would make one: not in a folder chosen by mistake.
    fn add(self: &Rc<Self>, folder: PathBuf) {
        let path = folder.display().to_string();
        if !folder.join("system.reg").is_file() || folder.to_str().is_none() {
            return self.tell(&self.words(WineUi::NoPrefix { path: &path }), || {});
        }
        let name = folder.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.clone());
        // Which Wine is its own the `auri` program finds, or asks for.
        self.change(Change::SetUp, WinePrefix { path, name, client: true, wine: Some(String::new()), ..WinePrefix::default() }, None);
    }
}

#[cfg(test)]
#[path = "wine_tests.rs"]
mod tests;
