//! What Auri says of a window Wine shows while it makes a prefix, or brings
//! one up to date: no program of the prefix runs yet, so nothing but the
//! window's title can be read of it. Turkish after Wine's own words.

use crate::catalog::get;
use crate::Language;

/// A window of Wine's own, shown before a prefix can be read.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WineWindow {
    /// The prefix is being made or brought up to date.
    Configuring,
    /// Whether to fetch Mono, for programs written for .NET.
    Mono,
    /// Whether to fetch Gecko, for programs that show pages.
    Gecko,
}

/// What the window says, and which keys answer it.
pub fn wine_window_text(language: Language, window: WineWindow) -> &'static str {
    let fixed = |text| get(language, text);
    match window {
        WineWindow::Configuring => fixed("Wine is updating its configuration, please wait"),
        WineWindow::Mono => fixed("Wine can download and install Mono, which .NET applications need. Enter: install, Escape: cancel"),
        WineWindow::Gecko => fixed("Wine can download and install Gecko, which applications that show web pages need. Enter: install, Escape: cancel"),
    }
}
