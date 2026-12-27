//! The keyboard layout in use, in a Wayland session.
//!
//! The key helper gives Auri key codes: where a key is on the keyboard, not
//! what it types. What it types is the desktop's business, and no program
//! but the one with the focus is told by the compositor. So the layout is
//! read where each desktop keeps it, and followed as it changes there:
//!
//! * GNOME: the input sources of its settings; the one in use is the first
//!   of those most recently used (as the shell itself picks it).
//! * KDE Plasma: its keyboard configuration file, and the keyboard service
//!   on the session bus for which of the layouts is in use.
//! * Elsewhere: the layout of the system (the locale service). Without one,
//!   the names are left empty, which stands for the environment's
//!   `XKB_DEFAULT_*` and then the default of the system.
//!
//! One layout is handed on, the one in use: a change of layout is a change
//! of what is handed on.
//!
//! How a held key repeats is the desktop's too (GNOME's and Plasma's
//! keyboard settings): a key that Auri keeps repeats for Auri as a key
//! that it passes on repeats for the application.

use crate::session::Desktop;
use auri_input::helper::XkbNames;
use futures_util::StreamExt;
use std::process::Stdio;
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, BufReader};

/// How long a desktop may take to say its layout.
const ASK: Duration = Duration::from_secs(2);
/// Changes that come together (the sources, then which is in use) are one change.
const TOGETHER: Duration = Duration::from_millis(150);
const GNOME_SCHEMA: &str = "org.gnome.desktop.input-sources";

/// The layout in use now.
pub async fn read(desktop: Desktop) -> XkbNames {
    let read = async {
        match desktop {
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

/// Follow the layout as it changes: `tell` is called with each new one.
/// Returns at once; the following goes on for as long as Auri runs.
pub fn follow(desktop: Desktop, first: XkbNames, tell: impl Fn(XkbNames) + Send + 'static) {
    tokio::spawn(async move {
        let mut last = first;
        match desktop {
            Desktop::Gnome => {
                let child = tokio::process::Command::new("gsettings")
                    .args(["monitor", GNOME_SCHEMA])
                    .stdin(Stdio::null())
                    .stdout(Stdio::piped())
                    .stderr(Stdio::null())
                    .kill_on_drop(true)
                    .spawn();
                let Ok(mut child) = child else { return tracing::debug!("the keyboard layout is not followed: no gsettings") };
                let Some(out) = child.stdout.take() else { return };
                let mut lines = BufReader::new(out).lines();
                while let Ok(Some(_)) = lines.next_line().await {
                    if let Some(now) = changed(desktop, &mut last).await {
                        tell(now);
                    }
                }
            }
            Desktop::Kde => {
                let Ok(bus) = zbus::Connection::session().await else { return };
                let Ok(layouts) = kde_layouts(&bus).await else { return };
                let (Ok(mut switched), Ok(mut listed)) =
                    (layouts.receive_signal("layoutChanged").await, layouts.receive_signal("layoutListChanged").await)
                else {
                    return;
                };
                loop {
                    tokio::select! {
                        signal = switched.next() => if signal.is_none() { break },
                        signal = listed.next() => if signal.is_none() { break },
                    }
                    if let Some(now) = changed(desktop, &mut last).await {
                        tell(now);
                    }
                }
            }
            Desktop::Other => {}
        }
    });
}

/// How the desktop repeats a key that is held: after how long, and how
/// often. An interval of zero where it repeats none. `None` where the
/// desktop does not say: the usual values stay.
pub async fn repeat(desktop: Desktop) -> Option<(Duration, Duration)> {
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

/// The layout in use now, when it is another than `last`, which it then is.
async fn changed(desktop: Desktop, last: &mut XkbNames) -> Option<XkbNames> {
    tokio::time::sleep(TOGETHER).await;
    let now = read(desktop).await;
    if now == *last {
        return None;
    }
    tracing::debug!("the keyboard layout changed");
    *last = now.clone();
    Some(now)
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
    })
}

#[cfg(test)]
mod tests {
    use super::*;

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
