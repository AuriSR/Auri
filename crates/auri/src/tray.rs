//! The icons in the system tray, for the window that lists them.
//!
//! There are two kinds. An icon of the StatusNotifierItem protocol is an
//! object on the session bus: it is asked for its name and told that it was
//! pressed, wherever it is drawn. A desktop's panel keeps the list of them,
//! as `org.kde.StatusNotifierWatcher`. An icon of the older protocol is a
//! small X11 window inside the panel (`tray_x11.rs`), and is clicked with the
//! pointer.
//!
//! Where nothing shows tray icons, under a window manager without a panel for
//! example, the programs have nowhere to put them, and the user could not
//! reach them at all. Then Auri keeps the list itself, from the first time
//! the user asks for it (`tray_watcher.rs`).

use crate::configure::{params, result};
use crate::resources::sayable;
use auri_protocol::{
    method, ErrorKind, RpcError, TrayAct, TrayChosen, TrayDescription, TrayIcon, TrayMenuAsked, TrayMenuClosed, TrayPress, TrayPressed, WindowId,
};
use serde_json::Value as Json;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{Mutex, OnceCell};
use zbus::fdo::DBusProxy;
use zbus::{Connection, OwnedVariant, Variant};

#[path = "tray_menu.rs"]
mod menu;
#[path = "tray_watcher.rs"]
mod watcher;
#[path = "x11_window_list.rs"]
mod window_list;
#[path = "tray_x11.rs"]
mod x11;

const ITEM: &str = "org.kde.StatusNotifierItem";
/// Where an icon is when the list names only its program.
const ITEM_PATH: &str = "/StatusNotifierItem";
/// The path some programs give in place of a menu.
const NO_MENU: &str = "/NO_DBUSMENU";
/// How an old icon is named in the requests: this, and its window.
const X11_ID: &str = "x11:";
/// How long a program may take to answer one question.
const ANSWER: Duration = Duration::from_secs(1);
/// How long a program may take to act on a press.
const PRESSED: Duration = Duration::from_secs(2);
/// How long the bus itself may take, and how long the X server for all that is asked of it at one time.
const BUS: Duration = Duration::from_secs(3);
const X_SERVER: Duration = Duration::from_secs(4);
/// The most icons that are listed.
const MOST: usize = 64;
/// How much of a tooltip is looked at, in characters: its markup may be longer than its words.
const LONGEST_MARKUP: usize = 4096;
/// The longest list, in bytes, that is sure to fit one message to the interface.
const LIST_FITS: usize = auri_protocol::MAX_LINE - 1024;

/// What a program answered.
enum Answer<R> {
    Given(R),
    /// It said that it cannot do this, or it is gone.
    Refused,
    /// Nothing yet: it hangs, or waits for the user itself.
    Late,
}

impl<R> Answer<R> {
    fn given(self) -> Option<R> {
        match self {
            Answer::Given(answer) => Some(answer),
            Answer::Refused | Answer::Late => None,
        }
    }
}

async fn ask<B, R>(bus: &Connection, service: &str, path: &str, interface: &str, method: &str, body: &B, within: Duration) -> Answer<R>
where
    B: serde::Serialize + zbus::wire::DynamicType,
    R: for<'d> zbus::wire::DynamicDeserialize<'d>,
{
    match tokio::time::timeout(within, bus.call_method(Some(service), path, Some(interface), method, body)).await {
        Ok(Ok(reply)) => reply.body().deserialize::<R>().map_or(Answer::Refused, Answer::Given),
        Ok(Err(_)) => Answer::Refused,
        Err(_) => Answer::Late,
    }
}

async fn property(bus: &Connection, (service, path): (&str, &str), interface: &str, name: &str) -> Option<OwnedVariant> {
    ask(bus, service, path, "org.freedesktop.DBus.Properties", "Get", &(interface, name), ANSWER).await.given()
}

async fn text(bus: &Connection, item: (&str, &str), name: &str) -> String {
    property(bus, item, ITEM, name).await.and_then(|v| String::try_from(v).ok()).unwrap_or_default()
}

/// The program and the object an identifier of the list names.
fn parts(id: &str) -> (&str, &str) {
    match id.find('/') {
        Some(at) => id.split_at(at),
        None => (id, ITEM_PATH),
    }
}

/// The title and the text of a tooltip: (icon, pictures, title, text).
fn tooltip(value: &Variant<'_>) -> (String, String) {
    let Variant::Structure(tooltip) = value else { return Default::default() };
    match tooltip.fields() {
        [_, _, Variant::Str(title), Variant::Str(text)] => (title.to_string(), unmarked(text)),
        _ => Default::default(),
    }
}

/// `text` without the markup a tooltip may have. Only its beginning is looked at: more is not said of an icon, and
/// each mark that is not closed would be looked for to the end.
fn unmarked(text: &str) -> String {
    let text = text.char_indices().nth(LONGEST_MARKUP).map_or(text, |(end, _)| &text[..end]);
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('<') {
        out.push_str(&rest[..start]);
        // Only what looks like a tag: "a < b" stays.
        let tag = rest[start + 1..].starts_with(|c: char| c.is_ascii_alphabetic() || c == '/').then(|| rest[start..].find('>')).flatten();
        match tag {
            Some(end) => {
                out.push(' ');
                rest = &rest[start + end + 1..];
            }
            None => {
                out.push('<');
                rest = &rest[start + 1..];
            }
        }
    }
    out.push_str(rest);
    for (written, meant) in [("&nbsp;", " "), ("&lt;", "<"), ("&gt;", ">"), ("&quot;", "\""), ("&apos;", "'"), ("&amp;", "&")] {
        out = out.replace(written, meant);
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// What an icon is called: its title and what its tooltip adds to it. With
/// neither, the name its program gives it, unless that is one of Chromium's
/// numbers, or else the program's own.
fn named(title: &str, (tip_title, tip_text): (&str, &str), id: &str, program: Option<String>) -> Option<String> {
    let mut parts: Vec<String> = Vec::new();
    for part in [title, tip_title, tip_text].into_iter().filter_map(sayable) {
        let lower = part.to_lowercase();
        if parts.iter().any(|p| p.to_lowercase().contains(&lower)) {
            continue;
        }
        parts.retain(|p| !lower.contains(&p.to_lowercase()));
        parts.push(part);
    }
    if !parts.is_empty() {
        return sayable(&parts.join(", "));
    }
    sayable(id).filter(|id| !id.starts_with("chrome_status_icon")).or(program)
}

/// As much of a list as one message holds: a longer one would not arrive at all. The texts in it are other programs',
/// and may take up to four bytes for each character.
fn fitting<T: serde::Serialize>(list: impl IntoIterator<Item = T>) -> Vec<T> {
    let mut left = LIST_FITS;
    let fits = |entry: &T| {
        // And the comma after it.
        let size = serde_json::to_vec(entry).map_or(usize::MAX, |written| written.len() + 1);
        let fits = size <= left;
        left -= if fits { size } else { 0 };
        fits
    };
    list.into_iter().filter(fits).collect()
}

/// What answers for the system tray.
#[derive(Default)]
pub(crate) struct Tray {
    /// Whether the X server shows everything there is: not in a Wayland session.
    x11: bool,
    /// Held while the X server is asked something: one that hangs holds one thread, however often the user tries.
    x11_asked: Arc<Mutex<()>>,
    bus: OnceCell<Connection>,
    /// The list, while Auri keeps it.
    own: Mutex<Option<watcher::Watcher>>,
}

impl Tray {
    pub(crate) fn new(x11: bool) -> Tray {
        Tray { x11, ..Default::default() }
    }

    async fn bus(&self) -> Option<&Connection> {
        let connect = || zbus::connection::Builder::session().method_timeout(BUS).build();
        tokio::time::timeout(ANSWER, self.bus.get_or_try_init(connect)).await.ok().and_then(Result::ok)
    }

    /// Ask the X server on a thread that may wait; `None` where it does not show everything, and when it does not
    /// answer in time. `ask` is told when that is over: it is to change nothing any more after that.
    async fn x11<T: Send + 'static>(&self, ask: impl FnOnce(Instant) -> T + Send + 'static) -> Option<T> {
        if !self.x11 {
            return None;
        }
        let until = tokio::time::Instant::now() + X_SERVER;
        let asked = async {
            let turn = self.x11_asked.clone().lock_owned().await;
            let answer = tokio::task::spawn_blocking(move || {
                let _turn = turn;
                ask(until.into_std())
            });
            answer.await.ok()
        };
        tokio::time::timeout_at(until, asked).await.ok().flatten()
    }

    /// The icons on the bus, as the panel lists them, or Auri where there is no tray at all.
    async fn listed(&self, bus: &Connection) -> Vec<String> {
        // Not known while the X server hangs: then all stays as it is.
        let old_tray = if self.x11 { self.x11(|_| x11::is_there(None)).await } else { Some(false) };
        let mut own = self.own.lock().await;
        if let Some(kept) = own.as_ref() {
            if old_tray != Some(true) && kept.still_wanted(bus).await {
                return kept.items();
            }
            // A panel came: its tray is the one the programs are to use.
            if let Some(kept) = own.take() {
                kept.stop(bus).await;
                tokio::time::sleep(watcher::QUIET).await;
            }
        }
        let owner = async { DBusProxy::new(bus).await.ok()?.get_name_owner(watcher::NAME.try_into().ok()?).await.ok() };
        match tokio::time::timeout(ANSWER, owner).await.ok().flatten() {
            Some(panel) => {
                let listed = property(bus, (&panel, watcher::PATH), watcher::NAME, "RegisteredStatusNotifierItems").await;
                listed.and_then(|v| Vec::<String>::try_from(v).ok()).unwrap_or_default()
            }
            None if old_tray != Some(false) => Vec::new(),
            None => {
                *own = watcher::Watcher::start(bus).await;
                match own.as_ref() {
                    Some(kept) => {
                        tracing::debug!("no system tray: Auri keeps the list of the icons");
                        kept.settled().await;
                        kept.items()
                    }
                    None => Vec::new(),
                }
            }
        }
    }

    pub(crate) async fn describe(&self) -> TrayDescription {
        let mut icons = Vec::new();
        if let Some(bus) = self.bus().await {
            let mut listed = self.listed(bus).await;
            listed.truncate(MOST);
            icons = futures_util::future::join_all(listed.into_iter().map(|id| describe_item(bus, id))).await.into_iter().flatten().collect();
        }
        let old = self.x11(|_| x11::icons(None)).await.unwrap_or_default();
        icons.extend(old.into_iter().take(MOST).map(|icon| TrayIcon { id: format!("{X11_ID}{}", icon.window), name: icon.name, clicked: true }));
        TrayDescription { icons: fitting(icons) }
    }

    /// Press an icon as a mouse would; `None` when it does not respond.
    async fn press(&self, TrayAct { id, press }: TrayAct) -> Option<TrayPressed> {
        if let Some(window) = id.strip_prefix(X11_ID) {
            let window = window.parse().ok()?;
            return self.x11(move |until| x11::press(None, window, press, until)).await?.then_some(TrayPressed::default());
        }
        let bus = self.bus().await?;
        let item @ (service, path) = parts(&id);
        let menu = TrayPressed { menu: true };
        let has_menu = menu_of(bus, item).await.is_some();
        let method = match press {
            TrayPress::Right if has_menu => return Some(menu),
            TrayPress::Right => "ContextMenu",
            // An icon that is only its menu, and one that knows nothing but its menu.
            _ if has_menu && property(bus, item, ITEM, "ItemIsMenu").await.is_some_and(|v| bool::try_from(v).unwrap_or(false)) => return Some(menu),
            _ => "Activate",
        };
        match ask::<_, ()>(bus, service, path, ITEM, method, &(0i32, 0i32), PRESSED).await {
            Answer::Given(()) => Some(TrayPressed::default()),
            // Some answer only once the window they opened is closed.
            Answer::Late => Some(TrayPressed::default()),
            Answer::Refused => has_menu.then_some(menu),
        }
    }

    /// A request of the interface.
    pub(crate) async fn call(&self, name: &str, value: Json) -> Result<Json, RpcError> {
        let silent = || ErrorKind::Unavailable.error("the icon does not respond");
        match name {
            method::TRAY_DESCRIBE => result(self.describe().await),
            method::TRAY_PRESS => result(self.press(params(value)?).await.ok_or_else(silent)?),
            method::TRAY_MENU => {
                let TrayMenuAsked { id, under } = params(value)?;
                let bus = self.bus().await.ok_or_else(silent)?;
                let menu = menu_of(bus, parts(&id)).await.ok_or_else(silent)?;
                result(menu::entries(bus, (parts(&id).0, &menu), under).await.ok_or_else(silent)?)
            }
            method::TRAY_CHOOSE => {
                let TrayChosen { id, entry } = params(value)?;
                let bus = self.bus().await.ok_or_else(silent)?;
                let menu = menu_of(bus, parts(&id)).await.ok_or_else(silent)?;
                result(menu::choose(bus, (parts(&id).0, &menu), entry).await.then_some(()).ok_or_else(silent)?)
            }
            method::TRAY_MENU_CLOSED => {
                let TrayMenuClosed { id, menus } = params(value)?;
                let bus = self.bus().await.ok_or_else(silent)?;
                let menu = menu_of(bus, parts(&id)).await.ok_or_else(silent)?;
                menu::closed(bus, (parts(&id).0, &menu), &menus).await;
                result(())
            }
            method::WINDOWS_DESCRIBE => {
                let windows = self.x11(|_| window_list::windows(None)).await.flatten();
                result(auri_protocol::OpenWindows { windows: windows.map(fitting) })
            }
            method::WINDOWS_ACTIVATE => {
                let WindowId { id } = params(value)?;
                let done = self.x11(move |until| window_list::activate(None, id, until)).await.unwrap_or(false);
                result(done.then_some(()).ok_or_else(|| ErrorKind::Unavailable.error("the window did not come to the front"))?)
            }
            _ => Err(ErrorKind::MethodNotFound.error(format!("no method {name:?}"))),
        }
    }
}

/// The object of an icon's menu that the tray is to show, when it has one.
async fn menu_of(bus: &Connection, item: (&str, &str)) -> Option<String> {
    let menu = match &*property(bus, item, ITEM, "Menu").await? {
        Variant::ObjectPath(path) => path.to_string(),
        Variant::Str(path) => path.to_string(),
        _ => return None,
    };
    (menu.len() > 1 && menu.starts_with('/') && menu != NO_MENU).then_some(menu)
}

/// An icon on the bus; `None` for one that does not answer, or that its program hides for now.
async fn describe_item(bus: &Connection, id: String) -> Option<TrayIcon> {
    let item = parts(&id);
    let status = property(bus, item, ITEM, "Status").await?;
    if String::try_from(status).is_ok_and(|status| status == "Passive") {
        return None;
    }
    let (title, tip, own) = tokio::join!(text(bus, item, "Title"), property(bus, item, ITEM, "ToolTip"), text(bus, item, "Id"));
    let (tip_title, tip_text) = tip.as_deref().map(tooltip).unwrap_or_default();
    let program = async {
        let pid = DBusProxy::new(bus).await.ok()?.get_connection_unix_process_id(item.0.try_into().ok()?).await.ok()?;
        program_of(pid)
    };
    let program = tokio::time::timeout(ANSWER, program).await.ok().flatten();
    let name = named(&title, (&tip_title, &tip_text), &own, program)?;
    Some(TrayIcon { id, name, clicked: false })
}

/// The name of a process.
fn program_of(pid: u32) -> Option<String> {
    sayable(&std::fs::read_to_string(format!("/proc/{pid}/comm")).ok()?)
}

#[cfg(test)]
#[path = "tray_tests.rs"]
mod tests;
