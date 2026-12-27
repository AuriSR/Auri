//! What Auri says of a window Wine shows while it makes a prefix, or brings
//! one up to date: no program of the prefix runs yet, so nothing but the
//! window's title can be read of it. Turkish after Wine's own words.

use crate::Language::{self, English, Turkish};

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
    match (window, language) {
        (WineWindow::Configuring, English) => "Wine is updating its configuration, please wait",
        (WineWindow::Configuring, Turkish) => "Wine yapılandırması güncelleniyor, lütfen bekleyin",
        (WineWindow::Mono, English) => "Wine can download and install Mono, which .NET applications need. Enter: install, Escape: cancel",
        (WineWindow::Mono, Turkish) => ".NET uygulamalarının gerektirdiği Mono'yu Wine indirip kurabilir. Enter: kur, Escape: iptal",
        (WineWindow::Gecko, English) => {
            "Wine can download and install Gecko, which applications that show web pages need. Enter: install, Escape: cancel"
        }
        (WineWindow::Gecko, Turkish) => "Web sayfası gösteren uygulamaların gerektirdiği Gecko'yu Wine indirip kurabilir. Enter: kur, Escape: iptal",
    }
}
