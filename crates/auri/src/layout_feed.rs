//! The keyboard layout in use, in a Wayland session.
//!
//! The key helper gives Auri key codes: where a key is on the keyboard, not
//! what it types. What it types is the desktop's business, and no program
//! but the one with the focus is told by the compositor. So the layout is
//! read where each desktop keeps it, and followed as it changes there:
//!
//! * GNOME: the input sources of its settings; the one in use is the first
//!   of those most recently used (as the shell itself picks it).
//! * Elsewhere: the compositor hands the description of its keyboard to every
//!   program (`layout_compositor.rs`). Which of its layouts is in use, Plasma
//!   tells on the session bus and sway through `swaymsg`; from other
//!   compositors it is not known, and is taken to be the first.
//! * Where the compositor gives none: Plasma's keyboard configuration file,
//!   and then the layout of the system (the locale service). Without one,
//!   the names are left empty, which stands for the environment's
//!   `XKB_DEFAULT_*` and then the default of the system.
//!
//! One layout is handed on, the one in use: a change of layout is a change
//! of what is handed on.
//!
//! How a held key repeats is the desktop's too (GNOME's settings, the
//! compositor elsewhere, else Plasma's settings): a key that Auri keeps repeats for Auri as a key
//! that it passes on repeats for the application.

use crate::layout_compositor::{self, Told};
use crate::session::Desktop;
use auri_input::helper::{GivenKeymap, XkbNames, VIRTUAL_NAME};
use futures_util::StreamExt;
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::sync::mpsc::{unbounded_channel, UnboundedReceiver};

/// How long a desktop may take to say its layout.
const ASK: Duration = Duration::from_secs(2);
/// Changes that come together (the sources, then which is in use) are one change.
const TOGETHER: Duration = Duration::from_millis(150);
/// How long the compositor may take to describe its keyboard.
const COMPOSITOR: Duration = Duration::from_millis(700);
const GNOME_SCHEMA: &str = "org.gnome.desktop.input-sources";

/// The keyboard of the desktop: its layout and how a held key repeats.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Keyboard {
    pub layout: XkbNames,
    /// After how long a held key repeats, and how often: an interval of zero
    /// where it does not. `None` where nobody says: the usual values stay.
    pub repeat: Option<(Duration, Duration)>,
}

/// Where the keyboard is asked, and what was told last.
pub struct Feed {
    desktop: Desktop,
    pub now: Keyboard,
    /// What the compositor tells, where it is asked.
    told: Option<UnboundedReceiver<Told>>,
    described: Option<Arc<str>>,
}

impl Feed {
    /// Ask for the keyboard as it is now.
    pub async fn open(desktop: Desktop) -> Feed {
        let told = match desktop {
            Desktop::Gnome => None,
            Desktop::Kde | Desktop::Other => tokio::task::spawn_blocking(layout_compositor::listen).await.ok().flatten(),
        };
        let mut feed = Feed { desktop, now: Keyboard::default(), told, described: None };
        // It tells of its keyboard at once, the layout first and then how keys repeat.
        let until = tokio::time::Instant::now() + COMPOSITOR;
        while feed.told.is_some() && (feed.described.is_none() || feed.now.repeat.is_none()) {
            match tokio::time::timeout_at(until, feed.heard()).await {
                Ok(true) => {}
                Ok(false) | Err(_) => break,
            }
        }
        feed.now.layout = feed.layout().await;
        if feed.now.repeat.is_none() {
            feed.now.repeat = repeat(desktop).await;
        }
        feed
    }

    /// Wait for what the compositor tells next. False once it tells no more.
    async fn heard(&mut self) -> bool {
        let Some(told) = &mut self.told else { return std::future::pending().await };
        let Some(news) = told.recv().await else {
            self.told = None;
            return false;
        };
        self.take(news);
        true
    }

    fn take(&mut self, news: Told) {
        match news {
            Told::Keymap(text) => self.described = Some(text),
            Told::Repeat(delay, interval) => self.now.repeat = Some((delay, interval)),
        }
    }

    /// What was told meanwhile: the last of it counts, and nothing piles up.
    fn catch_up(&mut self) {
        while let Some(news) = self.told.as_mut().and_then(|told| told.try_recv().ok()) {
            self.take(news);
        }
    }

    async fn layout(&self) -> XkbNames {
        if let Some(text) = &self.described {
            let in_use = tokio::time::timeout(ASK, layout_in_use(self.desktop)).await.ok().flatten().unwrap_or(0);
            return XkbNames { given: Some(GivenKeymap { text: text.clone(), in_use }), ..XkbNames::default() };
        }
        let read = async {
            match self.desktop {
                Desktop::Gnome => gnome().await,
                Desktop::Kde => kde().await,
                Desktop::Other => None,
            }
        };
        match tokio::time::timeout(ASK * 2, read).await.ok().flatten() {
            Some(names) => names,
            None => tokio::time::timeout(ASK, system()).await.ok().flatten().unwrap_or_default(),
        }
    }

    /// Follow the keyboard as it changes: `tell` is called with it each time.
    /// Returns at once; the following goes on for as long as Auri runs.
    pub fn follow(mut self, tell: impl Fn(&Keyboard) + Send + 'static) {
        tokio::spawn(async move {
            let mut switched = Some(switches(self.desktop));
            while self.told.is_some() || switched.is_some() {
                let before = self.now.clone();
                tokio::select! {
                    _ = self.heard() => {}
                    more = next(&mut switched) => if more.is_none() {
                        switched = None;
                        continue;
                    },
                }
                tokio::time::sleep(TOGETHER).await;
                while switched.as_mut().is_some_and(|more| more.try_recv().is_ok()) {}
                self.catch_up();
                self.now.layout = self.layout().await;
                if self.now != before {
                    tracing::debug!("the keyboard layout changed");
                    tell(&self.now);
                }
            }
        });
    }
}

/// The next word of `from`, for ever waited for when nobody tells.
async fn next(from: &mut Option<UnboundedReceiver<()>>) -> Option<()> {
    match from {
        Some(from) => from.recv().await,
        None => std::future::pending().await,
    }
}

/// Which of the layouts of its description a desktop has in use, counted from zero.
async fn layout_in_use(desktop: Desktop) -> Option<u32> {
    if desktop == Desktop::Kde {
        let bus = zbus::Connection::session().await.ok()?;
        return kde_layouts(&bus).await.ok()?.call("getLayout", &()).await.ok();
    }
    std::env::var_os("SWAYSOCK")?;
    let asked = tokio::process::Command::new("swaymsg")
        .args(["--raw", "--type", "get_inputs"])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output();
    sway_layout(&serde_json::from_slice(&asked.await.ok()?.stdout).ok()?)
}

/// From the inputs sway lists: the layout of the keyboard the key helper types
/// on, which is the only one sway has keys from while Auri runs; before that
/// of any keyboard.
fn sway_layout(inputs: &serde_json::Value) -> Option<u32> {
    let layouts = || {
        let keyboards = inputs.as_array().into_iter().flatten();
        keyboards.filter_map(|input| Some((input.get("name")?.as_str()?, u32::try_from(input.get("xkb_active_layout_index")?.as_u64()?).ok()?)))
    };
    layouts().find(|(name, _)| *name == VIRTUAL_NAME).or_else(|| layouts().next()).map(|(_, layout)| layout)
}

/// A word each time the desktop may have another layout in use. It ends where nobody tells that.
fn switches(desktop: Desktop) -> UnboundedReceiver<()> {
    let (tell, told) = unbounded_channel();
    let lines_of = |program: &str, arguments: &[&str]| {
        let child = tokio::process::Command::new(program)
            .args(arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn();
        let Ok(mut child) = child else { return tracing::debug!(program, "the keyboard layout is not followed: the program is missing") };
        let Some(out) = child.stdout.take() else { return };
        let tell = tell.clone();
        tokio::spawn(async move {
            let _child = child;
            let mut lines = BufReader::new(out).lines();
            while let Ok(Some(_)) = lines.next_line().await {
                if tell.send(()).is_err() {
                    return;
                }
            }
        });
    };
    match desktop {
        Desktop::Gnome => lines_of("gsettings", &["monitor", GNOME_SCHEMA]),
        Desktop::Kde => {
            tokio::spawn(async move {
                let Ok(bus) = zbus::Connection::session().await else { return };
                let Ok(layouts) = kde_layouts(&bus).await else { return };
                let (Ok(mut switched), Ok(mut listed)) =
                    (layouts.receive_signal("layoutChanged").await, layouts.receive_signal("layoutListChanged").await)
                else {
                    return;
                };
                loop {
                    let signal = tokio::select! { signal = switched.next() => signal, signal = listed.next() => signal };
                    if signal.is_none() || tell.send(()).is_err() {
                        return;
                    }
                }
            });
        }
        Desktop::Other if std::env::var_os("SWAYSOCK").is_some() => lines_of("swaymsg", &["--raw", "--type", "subscribe", "--monitor", "[\"input\"]"]),
        Desktop::Other => {}
    }
    told
}

/// How the desktop's settings say a held key repeats.
async fn repeat(desktop: Desktop) -> Option<(Duration, Duration)> {
    match desktop {
        Desktop::Gnome => {
            let setting = |key: &'static str| async move {
                let asked = tokio::process::Command::new("gsettings")
                    .args(["get", "org.gnome.desktop.peripherals.keyboard", key])
                    .stdin(Stdio::null())
                    .stderr(Stdio::null())
                    .output();
                let output = tokio::time::timeout(ASK, asked).await.ok()?.ok()?;
                output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
            };
            let (delay, interval, repeats) = tokio::join!(setting("delay"), setting("repeat-interval"), setting("repeat"));
            gnome_repeat(&delay?, &interval?, repeats.as_deref())
        }
        Desktop::Kde => {
            let config = std::env::var_os("XDG_CONFIG_HOME")
                .filter(|c| !c.is_empty())
                .map(std::path::PathBuf::from)
                .or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config")))?;
            kde_repeat(&tokio::fs::read_to_string(config.join("kcminputrc")).await.ok()?)
        }
        Desktop::Other => None,
    }
}

/// From what GNOME's settings print: `uint32 500`, `uint32 30`, `true`.
fn gnome_repeat(delay: &str, interval: &str, repeats: Option<&str>) -> Option<(Duration, Duration)> {
    let number = |printed: &str| printed.split_whitespace().last()?.parse::<u64>().ok();
    let (delay, interval) = (number(delay)?, number(interval)?);
    let interval = if repeats == Some("false") { 0 } else { interval };
    Some((Duration::from_millis(delay), Duration::from_millis(interval)))
}

/// From Plasma's input configuration: the delay in milliseconds, and how
/// many times a second a key repeats.
fn kde_repeat(file: &str) -> Option<(Duration, Duration)> {
    let mut section = "";
    let (mut delay, mut rate, mut repeats) = (None, None, true);
    for line in file.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let (true, Some((key, value))) = (section == "Keyboard", line.split_once('=')) {
            match key.trim() {
                "RepeatDelay" => delay = value.trim().parse::<u64>().ok(),
                "RepeatRate" => rate = value.trim().parse::<f64>().ok(),
                "KeyRepeat" => repeats = value.trim() == "repeat",
                _ => {}
            }
        }
    }
    let interval = match rate.filter(|rate| repeats && *rate > 0.0) {
        Some(rate) => Duration::from_secs_f64(1.0 / rate),
        None if !repeats => Duration::ZERO,
        None => return delay.map(|delay| (Duration::from_millis(delay), Duration::from_millis(33))),
    };
    Some((Duration::from_millis(delay.unwrap_or(600)), interval))
}

/// What `gsettings get` prints for a key of the input sources.
async fn gsetting(key: &str) -> Option<String> {
    let asked = tokio::process::Command::new("gsettings").args(["get", GNOME_SCHEMA, key]).stdin(Stdio::null()).stderr(Stdio::null()).output();
    let output = tokio::time::timeout(ASK, asked).await.ok()?.ok()?;
    output.status.success().then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

async fn gnome() -> Option<XkbNames> {
    let (sources, recent, options, model) =
        tokio::join!(gsetting("sources"), gsetting("mru-sources"), gsetting("xkb-options"), gsetting("xkb-model"));
    let sources = pairs(&sources?);
    let (layout, variant) = gnome_source(&sources, &pairs(&recent.unwrap_or_default()))?;
    Some(XkbNames {
        rules: String::new(),
        model: model.map(|m| quoted(&m)).and_then(|m| m.into_iter().next()).unwrap_or_default(),
        layout,
        variant,
        options: options.map(|o| quoted(&o).join(",")).unwrap_or_default(),
        given: None,
    })
}

/// The layout and variant of the input source in use: the first of the
/// most recently used that is still a source, when there are several, and
/// otherwise the first source. A source of an input method stands for the
/// first layout there is: what it types is the method's.
fn gnome_source(sources: &[(String, String)], recent: &[(String, String)]) -> Option<(String, String)> {
    let in_use = recent.iter().find(|r| sources.len() > 1 && sources.contains(r)).or_else(|| sources.first())?;
    let (_, id) = if in_use.0 == "xkb" { in_use } else { sources.iter().find(|(kind, _)| kind == "xkb")? };
    let (layout, variant) = id.split_once('+').unwrap_or((id, ""));
    Some((layout.to_string(), variant.to_string()))
}

/// Every text in single quotes of what the settings print (`['a', 'b']`).
fn quoted(printed: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut chars = printed.chars();
    while let Some(c) = chars.next() {
        if c != '\'' {
            continue;
        }
        let mut text = String::new();
        loop {
            match chars.next() {
                Some('\\') => text.extend(chars.next()),
                Some('\'') | None => break,
                Some(c) => text.push(c),
            }
        }
        found.push(text);
    }
    found
}

/// The pairs of what the settings print for the sources (`[('xkb', 'tr')]`).
fn pairs(printed: &str) -> Vec<(String, String)> {
    quoted(printed).as_chunks::<2>().0.iter().map(|[kind, name]| (kind.clone(), name.clone())).collect()
}

async fn kde_layouts(bus: &zbus::Connection) -> zbus::Result<zbus::Proxy<'static>> {
    zbus::Proxy::new(bus, "org.kde.keyboard", "/Layouts", "org.kde.KeyboardLayouts").await
}

async fn kde() -> Option<XkbNames> {
    let config = std::env::var_os("XDG_CONFIG_HOME")
        .filter(|c| !c.is_empty())
        .map(std::path::PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|home| std::path::PathBuf::from(home).join(".config")))?;
    let file = tokio::fs::read_to_string(config.join("kxkbrc")).await.ok()?;
    let in_use = match zbus::Connection::session().await {
        Ok(bus) => match kde_layouts(&bus).await {
            Ok(layouts) => layouts.call::<_, _, u32>("getLayout", &()).await.unwrap_or(0),
            Err(_) => 0,
        },
        Err(_) => 0,
    };
    kde_names(&file, in_use as usize)
}

/// The layout of Plasma's keyboard configuration that is in use. `None`
/// when the file leaves the layout to the system.
fn kde_names(file: &str, in_use: usize) -> Option<XkbNames> {
    let mut section = "";
    let mut value = std::collections::HashMap::new();
    for line in file.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            section = name;
        } else if let (true, Some((key, v))) = (section == "Layout", line.split_once('=')) {
            value.insert(key.trim(), v.trim());
        }
    }
    let nth = |list: &str| value.get(list).and_then(|l| l.split(',').nth(in_use)).unwrap_or("").trim().to_string();
    let layout =
        Some(nth("LayoutList")).filter(|l| !l.is_empty()).or_else(|| Some(value.get("LayoutList")?.split(',').next()?.trim().to_string()))?;
    if layout.is_empty() || value.get("Use").is_some_and(|u| u.eq_ignore_ascii_case("false")) {
        return None;
    }
    Some(XkbNames {
        rules: String::new(),
        model: value.get("Model").map(|m| m.to_string()).unwrap_or_default(),
        layout,
        variant: nth("VariantList"),
        options: value.get("Options").map(|o| o.to_string()).unwrap_or_default(),
        given: None,
    })
}

/// The layout of the system: the first of those the locale service has.
async fn system() -> Option<XkbNames> {
    let bus = zbus::Connection::system().await.ok()?;
    let locale = zbus::Proxy::new(&bus, "org.freedesktop.locale1", "/org/freedesktop/locale1", "org.freedesktop.locale1").await.ok()?;
    let property = async |name: &str| locale.get_property::<String>(name).await.unwrap_or_default();
    let first = |list: String| list.split(',').next().unwrap_or("").trim().to_string();
    let layout = first(property("X11Layout").await);
    if layout.is_empty() {
        return None;
    }
    Some(XkbNames {
        rules: String::new(),
        model: property("X11Model").await,
        layout,
        variant: first(property("X11Variant").await),
        options: property("X11Options").await,
        given: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn of_what_the_compositor_told_meanwhile_the_last_counts() {
        let (tell, told) = unbounded_channel();
        let mut feed = Feed { desktop: Desktop::Other, now: Keyboard::default(), told: Some(told), described: None };
        let repeat = |delay| Told::Repeat(Duration::from_millis(delay), Duration::from_millis(30));
        for news in [Told::Keymap("us".into()), repeat(200), Told::Keymap("tr".into()), repeat(600)] {
            tell.send(news).unwrap();
        }
        feed.catch_up();
        assert_eq!((feed.described.as_deref(), feed.now.repeat), (Some("tr"), Some((Duration::from_millis(600), Duration::from_millis(30)))));
        assert!(feed.told.unwrap().try_recv().is_err());
    }

    fn source(printed_sources: &str, printed_recent: &str) -> Option<(String, String)> {
        gnome_source(&pairs(printed_sources), &pairs(printed_recent))
    }

    #[test]
    fn the_source_in_use_is_the_most_recently_used_one_that_is_still_a_source() {
        let both = "[('xkb', 'us'), ('xkb', 'tr+f')]";
        assert_eq!(source(both, "[('xkb', 'tr+f'), ('xkb', 'us')]"), Some(("tr".into(), "f".into())));
        assert_eq!(source(both, "[('xkb', 'us'), ('xkb', 'tr+f')]"), Some(("us".into(), String::new())));
        // Nothing used yet, or what was used is no source any more: the first.
        assert_eq!(source(both, "@a(ss) []"), Some(("us".into(), String::new())));
        assert_eq!(source(both, "[('xkb', 'de')]"), Some(("us".into(), String::new())));
        // One source is in use whatever was used before.
        assert_eq!(source("[('xkb', 'tr')]", "[('xkb', 'us')]"), Some(("tr".into(), String::new())));
        // An input method types through the first layout there is.
        assert_eq!(source("[('ibus', 'anthy'), ('xkb', 'jp')]", "[('ibus', 'anthy')]"), Some(("jp".into(), String::new())));
        assert_eq!(source("@a(ss) []", ""), None);
    }

    #[test]
    fn sway_tells_the_layout_of_the_keyboard_the_key_helper_types_on() {
        let keyboard = |name: &str, layout: u32| serde_json::json!({ "name": name, "type": "keyboard", "xkb_active_layout_index": layout });
        let mouse = serde_json::json!({ "name": "A mouse", "type": "pointer" });
        assert_eq!(sway_layout(&serde_json::json!([mouse, keyboard("A keyboard", 0), keyboard(VIRTUAL_NAME, 1)])), Some(1));
        assert_eq!(sway_layout(&serde_json::json!([mouse, keyboard("A keyboard", 2)])), Some(2));
        assert_eq!(sway_layout(&serde_json::json!([mouse])), None);
    }

    #[test]
    fn what_the_settings_print_is_read_quote_by_quote() {
        assert_eq!(quoted("['caps:escape', 'grp:alt_shift_toggle']"), ["caps:escape", "grp:alt_shift_toggle"]);
        assert_eq!(quoted("@as []"), Vec::<String>::new());
        assert_eq!(quoted("'pc105+inet'"), ["pc105+inet"]);
        assert_eq!(quoted(r"['it\'s']"), ["it's"]);
    }

    #[test]
    fn how_a_held_key_repeats_is_read_from_the_desktop_s_settings() {
        let ms = Duration::from_millis;
        assert_eq!(gnome_repeat("uint32 500", "uint32 30", Some("true")), Some((ms(500), ms(30))));
        assert_eq!(gnome_repeat("uint32 250", "uint32 20", Some("false")), Some((ms(250), Duration::ZERO)), "no key repeats");
        assert_eq!(gnome_repeat("", "uint32 30", None), None);
        assert_eq!(kde_repeat("[Keyboard]\nRepeatDelay=600\nRepeatRate=25\n"), Some((ms(600), ms(40))));
        assert_eq!(kde_repeat("[Keyboard]\nKeyRepeat=nothing\nRepeatDelay=300\n"), Some((ms(300), Duration::ZERO)));
        assert_eq!(kde_repeat("[Keyboard]\nRepeatDelay=400\n"), Some((ms(400), ms(33))));
        assert_eq!(kde_repeat("[Mouse]\nX=1\n"), None);
    }

    #[test]
    fn plasma_s_file_names_the_layouts_and_the_service_says_which_is_in_use() {
        let file = "[$Version]\nupdate_info=x\n\n[Layout]\nLayoutList=us,tr\nVariantList=,f\nOptions=caps:escape\nModel=pc105\nUse=true\n";
        let second = kde_names(file, 1).expect("a layout");
        assert_eq!(
            (second.layout.as_str(), second.variant.as_str(), second.options.as_str(), second.model.as_str()),
            ("tr", "f", "caps:escape", "pc105")
        );
        assert_eq!(kde_names(file, 0).map(|n| (n.layout, n.variant)), Some(("us".into(), String::new())));
        // A place the list does not have: the first layout.
        assert_eq!(kde_names(file, 7).map(|n| n.layout), Some("us".into()));
        // The layout is left to the system.
        assert_eq!(kde_names("[Layout]\nUse=false\nLayoutList=us\n", 0), None);
        assert_eq!(kde_names("[Other]\nLayoutList=us\n", 0), None);
    }
}
