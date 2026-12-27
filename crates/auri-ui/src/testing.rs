//! What the tests of the interface share: the one thread they use the main
//! loop and the toolkit from, and an interface whose requests to Auri are
//! kept instead of sent.
//!
//! The toolkit needs a display. It is never the user's own: windows opened
//! there would take the focus from the user, be read by the screen reader in
//! use and set off whatever the desktop does for a new window, hundreds of
//! times in a run. Outside the isolated end-to-end session the tests start a
//! display of their own (Xvfb). Where there is none, a test of the toolkit
//! says so and checks nothing; the tests of the main loop alone still run.

use crate::link::{Job, Link};
use crate::Ctx;
use auri_i18n::Language;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Mutex, OnceLock};

type Check = Box<dyn FnOnce() + Send>;
type Done = Sender<std::thread::Result<()>>;

/// The thread that owns the main loop in the tests, and whether the toolkit
/// could be started on it.
struct MainThread {
    checks: Mutex<Sender<(Check, Done)>>,
    toolkit: bool,
}

/// Point the toolkit at a display of the tests' own, or at none. In the
/// isolated end-to-end session the display is already not the user's.
fn leave_the_users_display() -> Option<std::process::Child> {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    if std::env::var_os("AURI_E2E_ROOT").is_some() {
        return None;
    }
    std::env::remove_var("WAYLAND_DISPLAY");
    std::env::remove_var("DISPLAY");
    std::env::set_var("GDK_BACKEND", "x11");
    // Nor are the windows told to the screen reader the user works with.
    std::env::set_var("GTK_A11Y", "none");
    // The server names the display it took, and ends when the tests leave it.
    let mut server = Command::new("Xvfb")
        .args(["-displayfd", "1", "-terminate", "-nolisten", "tcp", "-screen", "0", "1280x1024x24"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut number = String::new();
    let read = server.stdout.take().map(|out| BufReader::new(out).read_line(&mut number));
    match (read, number.trim().parse::<u32>()) {
        (Some(Ok(_)), Ok(number)) => {
            std::env::set_var("DISPLAY", format!(":{number}"));
            Some(server)
        }
        _ => {
            let _ = server.kill();
            let _ = server.wait();
            None
        }
    }
}

fn main_thread() -> &'static MainThread {
    static THREAD: OnceLock<MainThread> = OnceLock::new();
    THREAD.get_or_init(|| {
        let (checks, work) = channel::<(Check, Done)>();
        let (started, toolkit) = channel();
        std::thread::spawn(move || {
            // The toolkit takes the main loop for its thread as it starts;
            // without a display the thread takes it by itself.
            let server = leave_the_users_display();
            let usable = gtk::init().is_ok();
            if let Some(mut server) = server.filter(|_| !usable) {
                // Nothing will connect to it and so end it.
                let _ = server.kill();
                let _ = server.wait();
            }
            let main = gtk::glib::MainContext::default();
            let _owned = (!usable).then(|| main.acquire());
            let _ = started.send(usable);
            for (check, done) in work {
                let _ = done.send(std::panic::catch_unwind(std::panic::AssertUnwindSafe(check)));
            }
        });
        MainThread { checks: Mutex::new(checks), toolkit: toolkit.recv().unwrap_or(false) }
    })
}

/// Run `check` on the thread that owns the main loop, and fail as it fails.
pub fn on_main_loop(check: impl FnOnce() + Send + 'static) {
    let (done, result) = channel();
    let checks = main_thread().checks.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
    checks.send((Box::new(check), done)).expect("the thread of the main loop runs");
    drop(checks);
    if let Err(failure) = result.recv().expect("the check ends") {
        std::panic::resume_unwind(failure);
    }
}

/// As [`on_main_loop`], for a check that needs the toolkit. Without a
/// display it is not run.
pub fn with_toolkit(check: impl FnOnce() + Send + 'static) {
    if !main_thread().toolkit {
        eprintln!("no display: a check of the toolkit was not run");
        return;
    }
    on_main_loop(check);
}

/// An interface as Auri started it, whose requests to Auri come out of the
/// receiver instead of being sent. On the main loop's thread, with the toolkit.
/// Each has an application of its own: two with the same name could not both
/// be registered on the bus.
pub fn interface() -> (Rc<Ctx>, Receiver<Job>) {
    static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let n = MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let app = gtk::Application::builder().application_id(format!("org.auri.Test{n}")).flags(gtk::gio::ApplicationFlags::NON_UNIQUE).build();
    gtk::prelude::ApplicationExt::register(&app, None::<&gtk::gio::Cancellable>).expect("the application can hold windows");
    let (link, asked) = Link::recording();
    let ctx = Ctx {
        app,
        link,
        language: Cell::new(Language::English),
        allowed: Cell::new(Some(true)),
        asked: RefCell::new(Vec::new()),
        ready_at: std::time::Instant::now(),
        menu: RefCell::new(None),
        settings: RefCell::new(None),
        synthesizer: RefCell::new(None),
        shortcuts: RefCell::new(None),
        dictionaries: RefCell::new(Vec::new()),
        dictionaries_asked: RefCell::new(Vec::new()),
        symbols: RefCell::new(None),
        elements: RefCell::new(None),
        find: RefCell::new(None),
        profiles: RefCell::new(None),
        profiles_asked: Cell::new(false),
        speech_viewer: RefCell::new(None),
        addons: RefCell::new(None),
        addons_asked: Cell::new(false),
        agent_chat: RefCell::new(None),
    };
    (Rc::new(ctx), asked)
}

/// Weak references to a window and to every widget inside it, by kind: what
/// [`left_alive`] checks once the window is closed.
pub fn everything_in(window: &gtk::Window) -> Vec<(String, gtk::glib::WeakRef<gtk::Widget>)> {
    use gtk::prelude::*;
    fn walk(widget: &gtk::Widget, out: &mut Vec<(String, gtk::glib::WeakRef<gtk::Widget>)>) {
        out.push((widget.type_().name().to_string(), widget.downgrade()));
        let mut child = widget.first_child();
        while let Some(c) = child {
            walk(&c, out);
            child = c.next_sibling();
        }
    }
    let mut out = Vec::new();
    walk(window.upcast_ref(), &mut out);
    out
}

/// After the main loop has run a little: the kinds of what is still in
/// memory of what [`everything_in`] took. A closed window leaves nothing.
pub fn left_alive(widgets: &[(String, gtk::glib::WeakRef<gtk::Widget>)]) -> Vec<String> {
    let main = gtk::glib::MainContext::default();
    for _ in 0..100 {
        main.iteration(false);
    }
    widgets.iter().filter(|(_, w)| w.upgrade().is_some()).map(|(kind, _)| kind.clone()).collect()
}

/// Answer every request the interface made, as Auri would: `answer` gives
/// the answer to each method. A request left unanswered would hold what is
/// waiting for its answer, as it does until Auri answers.
pub fn answer_all(asked: &Receiver<Job>, answer: impl Fn(&str) -> serde_json::Value) {
    while let Ok(job) = asked.try_recv() {
        let value = answer(job.method());
        job.answer(Ok(value));
    }
}

/// Every request the interface made, with what it was asked with, each
/// answered with nothing.
pub fn calls(asked: &Receiver<Job>) -> Vec<(String, serde_json::Value)> {
    let mut out = Vec::new();
    while let Ok(job) = asked.try_recv() {
        out.push((job.method().to_string(), job.params().clone()));
        job.answer(Ok(serde_json::Value::Null));
    }
    out
}
