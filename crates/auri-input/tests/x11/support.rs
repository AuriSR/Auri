//! What every test of the X11 backend stands on: the application window,
//! the injector, the backend under test, and what it reported.

use auri_input::x11::{X11Backend, X11Config};
use auri_input::{AuriKey, Gesture, InputError, InputEvent, KeyLayer, Keymap};
use std::process::Command;
use std::sync::mpsc::{channel, Receiver};
use std::sync::Mutex;
use std::time::Duration;
use x11rb::connection::Connection;
use x11rb::protocol::xkb::{self, ConnectionExt as _};
use x11rb::protocol::xproto::*;
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::protocol::Event;
use x11rb::rust_connection::RustConnection;

/// One X server, one keyboard: the tests must not overlap.
pub static SERIAL: Mutex<()> = Mutex::new(());

pub const INSERT: u32 = 0xff63;
pub const TAB: u32 = 0xff09;
pub const ESCAPE: u32 = 0xff1b;
pub const DOWN: u32 = 0xff54;
pub const SHIFT_L: u32 = 0xffe1;
pub const SHIFT_R: u32 = 0xffe2;
pub const CONTROL_L: u32 = 0xffe3;
pub const CAPS: u32 = 0xffe5;
pub const NUM_LOCK: u32 = 0xff7f;
/// The level-3 modifier (AltGr).
pub const LEVEL3: u32 = 0xfe03;
/// The key that goes to the next layout, where one is configured (Scroll Lock, by `Keyboard::set`).
pub const NEXT_LAYOUT: u32 = 0xfe08;
/// The core keyboard (an XKB constant).
const USE_CORE_KBD: u16 = 0x100;

/// The groups of plain keys the backend under test is started with, as the
/// bits that switch them.
pub const MOVING: u32 = 1;
pub const TYPING: u32 = 1 << 1;
pub const PROMPT: u32 = 1 << 2;
/// The keypad of flat review: in force only while Num Lock is off.
pub const REVIEW: u32 = 1 << 3;
/// The group in front of the others.
pub const FRONT: u32 = 1 << 4;
/// The keys that type but for some, as in a list gone through by first letters.
pub const FIRST_LETTER: u32 = 1 << 5;

pub fn isolated() -> bool {
    let ok = std::env::var("AURI_E2E_ROOT").is_ok()
        && std::env::var("DISPLAY").is_ok_and(|d| d != ":0" || std::env::var("AURI_E2E_ALLOW_DISPLAY0").is_ok());
    if !ok {
        eprintln!("skipped: not inside the isolated end-to-end session");
    }
    ok
}

pub struct World {
    pub app: RustConnection,
    pub inj: RustConnection,
    pub root: Window,
    pub min: u8,
    /// The first symbol of every keycode, from `min`.
    pub syms: Vec<u32>,
}

impl World {
    pub fn new() -> World {
        let (app, screen) = x11rb::connect(None).unwrap();
        let (inj, _) = x11rb::connect(None).unwrap();
        let root = app.setup().roots[screen].root;
        let win = app.generate_id().unwrap();
        let aux = CreateWindowAux::new().event_mask(EventMask::KEY_PRESS | EventMask::KEY_RELEASE).override_redirect(1);
        app.create_window(0, win, root, 10, 10, 300, 200, 0, WindowClass::INPUT_OUTPUT, 0, &aux).unwrap();
        app.map_window(win).unwrap();
        app.flush().unwrap();
        std::thread::sleep(Duration::from_millis(150));
        app.set_input_focus(InputFocus::POINTER_ROOT, win, x11rb::CURRENT_TIME).unwrap();
        app.flush().unwrap();
        let min = app.setup().min_keycode;
        let mut w = World { app, inj, root, min, syms: Vec::new() };
        w.read_mapping();
        std::thread::sleep(Duration::from_millis(100));
        w.app_presses();
        w
    }

    /// Read which key carries which symbol (again, after the keyboard changed).
    pub fn read_mapping(&mut self) {
        let max = self.app.setup().max_keycode;
        let map = self.app.get_keyboard_mapping(self.min, max - self.min + 1).unwrap().reply().unwrap();
        self.syms = map.keysyms.chunks(usize::from(map.keysyms_per_keycode)).map(|c| c[0]).collect();
    }

    pub fn code(&self, sym: u32) -> u8 {
        self.min + self.syms.iter().position(|s| *s == sym).unwrap_or_else(|| panic!("no key for {sym:#x}")) as u8
    }

    pub fn key_code(&self, press: bool, code: u8) {
        self.inj.xtest_fake_input(if press { 2 } else { 3 }, code, 0, self.root, 0, 0, 0).unwrap();
        self.inj.flush().unwrap();
        std::thread::sleep(Duration::from_millis(15));
    }

    pub fn key(&self, press: bool, sym: u32) {
        self.key_code(press, self.code(sym));
    }

    pub fn tap(&self, sym: u32) {
        self.key(true, sym);
        self.key(false, sym);
    }

    pub fn tap_code(&self, code: u8) {
        self.key_code(true, code);
        self.key_code(false, code);
    }

    /// Hold `modifier`, tap each of `keys`, release.
    pub fn chord(&self, modifier: u32, keys: &[u32]) {
        self.key(true, modifier);
        for k in keys {
            self.tap(*k);
        }
        self.key(false, modifier);
    }

    /// Hold every one of `modifiers`, tap each of `keys`, release.
    pub fn with(&self, modifiers: &[u32], keys: &[u32]) {
        modifiers.iter().for_each(|m| self.key(true, *m));
        keys.iter().for_each(|k| self.tap(*k));
        modifiers.iter().rev().for_each(|m| self.key(false, *m));
    }

    /// Keysyms of the key presses the application received since the last call.
    pub fn app_presses(&self) -> Vec<u32> {
        std::thread::sleep(Duration::from_millis(80));
        let mut out = Vec::new();
        while let Ok(Some(e)) = self.app.poll_for_event() {
            if let Event::KeyPress(k) = e {
                out.push(self.syms[usize::from(k.detail - self.min)]);
            }
        }
        out
    }

    pub fn lock_on(&self) -> bool {
        let p = self.app.query_pointer(self.root).unwrap().reply().unwrap();
        u16::from(p.mask) & u16::from(KeyButMask::LOCK) != 0
    }

    pub fn num_lock(&self, on: bool) {
        let p = self.app.query_pointer(self.root).unwrap().reply().unwrap();
        if (u16::from(p.mask) & u16::from(KeyButMask::MOD2) != 0) != on {
            self.tap(NUM_LOCK);
            std::thread::sleep(Duration::from_millis(40));
        }
    }

    pub fn caps_lock(&self, on: bool) {
        if self.lock_on() != on {
            self.tap(CAPS);
            std::thread::sleep(Duration::from_millis(40));
        }
        assert_eq!(self.lock_on(), on, "Caps Lock");
    }

    /// Switch Caps Lock as a program does that sets it itself: with no key.
    pub fn set_caps_lock(&self, on: bool) {
        let lock = ModMask::LOCK;
        self.inj.xkb_use_extension(1, 0).unwrap().reply().unwrap();
        self.inj
            .xkb_latch_lock_state(USE_CORE_KBD, lock, if on { lock } else { ModMask::from(0u16) }, false, xkb::Group::M1, ModMask::from(0u16), false, 0)
            .unwrap()
            .check()
            .unwrap();
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(self.lock_on(), on, "Caps Lock");
    }

    fn on_second_layout(&self) -> bool {
        self.inj.xkb_use_extension(1, 0).unwrap().reply().unwrap();
        self.inj.xkb_get_state(USE_CORE_KBD).unwrap().reply().unwrap().group != xkb::Group::M1
    }

    /// Make the first (false) or the second (true) layout of the keyboard
    /// the one in use, with the key that switches them (see `Keyboard::set`):
    /// as a user does, so that every device of the server follows.
    pub fn second_layout(&self, on: bool) {
        if self.on_second_layout() != on {
            self.tap(NEXT_LAYOUT);
            std::thread::sleep(Duration::from_millis(60));
        }
        assert_eq!(self.on_second_layout(), on, "the layout in use");
    }
}

/// Another keyboard layout for the isolated server, until dropped: then the
/// one the session started with is back, with its first layout in use and
/// Caps Lock off.
pub struct Keyboard<'a> {
    world: &'a mut World,
}

impl<'a> Keyboard<'a> {
    /// `layout` as `setxkbmap` names it ("tr", "us,tr"); Scroll Lock goes to the next one.
    pub fn set(world: &'a mut World, layout: &str) -> Keyboard<'a> {
        Keyboard::with_option(world, layout, "grp:sclk_toggle")
    }

    /// `layout` with one option of `xkeyboard-config`.
    pub fn with_option(world: &'a mut World, layout: &str, option: &str) -> Keyboard<'a> {
        let status = Command::new("setxkbmap").args(["-layout", layout, "-option", option]).status().expect("setxkbmap runs");
        assert!(status.success(), "setxkbmap {layout}");
        // The backend hears of it and takes its keys again.
        std::thread::sleep(Duration::from_millis(400));
        world.read_mapping();
        Keyboard { world }
    }
}

impl std::ops::Deref for Keyboard<'_> {
    type Target = World;
    fn deref(&self) -> &World {
        self.world
    }
}

impl Drop for Keyboard<'_> {
    fn drop(&mut self) {
        if self.world.lock_on() {
            self.world.tap(CAPS);
        }
        if self.world.on_second_layout() {
            self.world.tap(NEXT_LAYOUT);
        }
        // Also when the test failed: the tests after it need the keyboard they expect.
        let _ = Command::new("setxkbmap").args(["-layout", "us", "-option", ""]).status();
        std::thread::sleep(Duration::from_millis(400));
        self.world.read_mapping();
    }
}

pub fn start(keys: Vec<AuriKey>) -> (Result<X11Backend, InputError>, Receiver<InputEvent>) {
    let (tx, rx) = channel();
    let group = |keys: &[(&str, &str)], characters: bool, exclusive: bool| {
        let mut keymap = Keymap::empty();
        for (key, command) in keys {
            keymap.bind(Gesture::parse(key).unwrap(), *command);
        }
        KeyLayer { keymap, characters, exclusive, ..KeyLayer::default() }
    };
    let layers = vec![
        group(&[("h", "nav.heading.next"), ("shift+h", "nav.heading.previous"), ("down", "browse.next")], false, false),
        // A second group that takes every key that types, and binds one of them.
        group(&[("escape", "modal.cancel"), ("x", "nav.check-box.next")], true, false),
        // A third that stands alone, as one of Auri's prompts does, and shares a key with the first.
        group(&[("down", "modal.next"), ("escape", "modal.cancel"), ("enter", "modal.accept"), ("shift+home", "modal.first")], true, true),
        // A fourth that is the keypad of flat review: its keys are Auri's only while Num Lock is off.
        KeyLayer {
            num_lock_off: true,
            ..group(&[("kp7", "review.previous-line"), ("kp5", "review.current-word"), ("kpminus", "review.toggle")], false, false)
        },
        // A fifth in front of the others, as the Resource Monitor's is.
        KeyLayer { front: true, ..group(&[("h", "resources.cpu"), ("escape", "resources.exit")], false, false) },
        KeyLayer { but: auri_input::keymap::LEFT_TO_LISTS, ..group(&[], true, false) },
    ];
    let cfg = X11Config { auri_keys: keys, keymap: Keymap::defaults(), layers, double_press: Duration::from_millis(400), display: None };
    let backend = X11Backend::start(cfg, move |e| {
        let _ = tx.send(e);
    });
    std::thread::sleep(Duration::from_millis(100));
    (backend, rx)
}

/// Everything reported since the last call, with everything it says except the time.
pub fn told(rx: &Receiver<InputEvent>) -> Vec<String> {
    std::thread::sleep(Duration::from_millis(80));
    rx.try_iter()
        .filter(|e| !matches!(e, InputEvent::CommandKey { .. }))
        .map(|e| match e {
            InputEvent::CommandKey { .. } => unreachable!("left out above"),
            InputEvent::KeyPressed { cancels, class, .. } => format!("key {class:?} cancels={cancels}"),
            InputEvent::KeyReleased { .. } => "released".into(),
            InputEvent::Command { id, repeat, .. } => format!("command {id} x{repeat}"),
            InputEvent::Typed { character, .. } => format!("typed {character}"),
            InputEvent::TypedThrough { character, .. } => format!("typed through {character}"),
            InputEvent::CapsLock { on } => format!("capslock on={on}"),
            InputEvent::NumLock { on } => format!("numlock on={on}"),
            InputEvent::ScrollLock { on } => format!("scrolllock on={on}"),
            InputEvent::Unbound => "unbound".into(),
            InputEvent::Panic => "panic".into(),
            InputEvent::Lost(_) => "lost".into(),
            InputEvent::Modifier { held, .. } => format!("modifier held={held}"),
            InputEvent::RemoteKey { code, pressed, .. } => format!("remote key {code} pressed={pressed}"),
        })
        .collect()
}

/// Events reported since the last call: what kind, without the class of a
/// key, and without the holds of the keyboard and the releases.
pub fn seen(rx: &Receiver<InputEvent>) -> Vec<String> {
    told(rx)
        .into_iter()
        .filter(|e| !e.starts_with("modifier") && e != "released")
        .map(|e| match e.split_once(" cancels=") {
            Some((_, cancels)) if e.starts_with("key ") => format!("key cancels={cancels}"),
            _ => e,
        })
        .collect()
}

/// The names of the command keys reported since the last call (see `auri_input::command_key`).
pub fn names(rx: &Receiver<InputEvent>) -> Vec<String> {
    std::thread::sleep(Duration::from_millis(80));
    rx.try_iter().filter_map(|e| if let InputEvent::CommandKey { name, .. } = e { Some(name.to_string()) } else { None }).collect()
}

/// What Auri took for itself since the last call: the commands and the characters typed to it.
pub fn ours(rx: &Receiver<InputEvent>) -> Vec<String> {
    told(rx).into_iter().filter(|e| e.starts_with("command") || e.starts_with("typed")).collect()
}

/// The characters typed to Auri since the last call, as one text.
pub fn typed(rx: &Receiver<InputEvent>) -> String {
    told(rx).iter().filter_map(|e| e.strip_prefix("typed ")).collect()
}
