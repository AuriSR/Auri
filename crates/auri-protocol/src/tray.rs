//! What Auri's interface asks about the icons in the system tray and the open windows.

use serde::{Deserialize, Serialize};

/// Result of `tray.describe`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayDescription {
    pub icons: Vec<TrayIcon>,
}

/// One icon in the system tray.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayIcon {
    /// Names the icon in the other requests.
    pub id: String,
    pub name: String,
    /// The icon is clicked with the pointer where it is on the screen: no
    /// window of the interface may lie over it by then.
    #[serde(default)]
    pub clicked: bool,
}

/// How an icon is pressed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum TrayPress {
    #[default]
    Left,
    LeftDouble,
    Right,
}

/// `tray.press`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayAct {
    pub id: String,
    pub press: TrayPress,
}

/// Result of `tray.press`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayPressed {
    /// The icon has a menu that the tray shows: `tray.menu` gives it.
    #[serde(default)]
    pub menu: bool,
}

/// `tray.menu`: what is in the menu of an icon, or in the submenu of its entry `under`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayMenuAsked {
    pub id: String,
    /// 0 is the menu itself.
    #[serde(default)]
    pub under: i32,
}

/// Result of `tray.menu`.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayMenu {
    pub entries: Vec<TrayMenuEntry>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayMenuEntry {
    pub id: i32,
    pub text: String,
    pub enabled: bool,
    /// A check item or a radio item, on or off.
    #[serde(default)]
    pub checked: Option<bool>,
    #[serde(default)]
    pub submenu: bool,
}

/// `tray.choose`: an entry of the menu of an icon.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayChosen {
    pub id: String,
    pub entry: i32,
}

/// `tray.menu-closed`: menus of an icon that `tray.menu` gave are no longer shown. Their program was told that they
/// opened, and may keep something up to date until it is told this.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TrayMenuClosed {
    pub id: String,
    /// The entries they are under, the deepest first; 0 is the menu itself.
    pub menus: Vec<i32>,
}

/// Result of `windows.describe`: the windows a taskbar would show.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWindows {
    /// `None`: this desktop tells no program which windows are open.
    pub windows: Option<Vec<OpenWindow>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct OpenWindow {
    pub id: u32,
    pub title: String,
}

/// `windows.activate`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowId {
    pub id: u32,
}
