//! Auri's user guide, opened in the web browser as NVDA opens its own
//! (`gui.contextHelp.showHelp`): from the Help menu at its beginning, and
//! by F1 in the settings window at the setting that has the focus, or its
//! category. In Auri's language. The guide (made by build.rs from
//! docs/user-guide) is written into the session's runtime directory, with a
//! page beside it that goes on to the place: as NVDA found, a place after
//! `#` in the address a program hands the desktop may not reach the browser.
//! Not on the login screen, where NVDA opens no browser either.

use crate::Ctx;
use auri_i18n::Language;
use gtk::prelude::*;
use std::path::{Path, PathBuf};
use std::rc::Rc;

include!(concat!(env!("OUT_DIR"), "/guide_anchors.rs"));
const ENGLISH: &str = include_str!(concat!(env!("OUT_DIR"), "/guide-en.html"));
const TURKISH: &str = include_str!(concat!(env!("OUT_DIR"), "/guide-tr.html"));

/// Whether the guide has this place.
pub fn has(anchor: &str) -> bool {
    ANCHORS.contains(&anchor)
}

/// Open the guide at `anchor` (at its beginning: none), unless `secure`.
pub fn show(ctx: &Rc<Ctx>, parent: Option<&gtk::Window>, anchor: Option<&str>, secure: bool) {
    if secure {
        return;
    }
    let dir = gtk::glib::user_runtime_dir().join("auri-ui");
    let page = match write(&dir, ctx.language.get(), anchor.filter(|a| has(a))) {
        Ok(page) => page,
        Err(e) => return eprintln!("auri-ui: the user guide could not be written in {}: {e}", dir.display()),
    };
    let uri = gtk::gio::File::for_path(&page).uri();
    gtk::UriLauncher::new(&uri).launch(parent, gtk::gio::Cancellable::NONE, |done| {
        if let Err(e) = done {
            eprintln!("auri-ui: the user guide could not be opened: {e}");
        }
    });
}

/// Write the guide in `language` and the page that goes on to `anchor` into
/// `dir`, which only the user may enter; the page to open.
fn write(dir: &Path, language: Language, anchor: Option<&str>) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    let (name, guide) = match language {
        Language::English => ("guide-en.html", ENGLISH),
        Language::Turkish => ("guide-tr.html", TURKISH),
    };
    put(&dir.join(name), guide)?;
    let target = match anchor {
        Some(anchor) => format!("{name}#{anchor}"),
        None => name.to_string(),
    };
    let page = dir.join("help.html");
    put(&page, &format!("<!DOCTYPE html>\n<html><head><meta charset=\"utf-8\"><meta http-equiv=\"refresh\" content=\"0;url={target}\"><title>Auri</title></head><body><a href=\"{target}\">Auri</a></body></html>\n"))?;
    Ok(page)
}

/// Write `text` as `path` whole, by a new file put in its place: a browser
/// still reading the one before reads all of it.
fn put(path: &Path, text: &str) -> std::io::Result<()> {
    let new = path.with_extension("new");
    std::fs::write(&new, text)?;
    std::fs::rename(&new, path)
}

/// The Markdown build.rs makes the guide of, with its tests.
#[cfg(test)]
#[path = "../guide/markdown.rs"]
mod markdown;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_guide_has_a_place_for_every_setting_and_category() {
        for spec in ["speech.rate", "speech.rate_boost", "general.language", "settings-speech", "settings-vision", "Settings"] {
            assert!(has(spec), "{spec}");
        }
        assert!(!has("nowhere"));
        // Both languages, each in its own words.
        assert!(ENGLISH.contains("<html lang=\"en\">") && ENGLISH.contains("id=\"speech.rate\">Rate</h4>"));
        assert!(TURKISH.contains("<html lang=\"tr\">") && TURKISH.contains("id=\"speech.rate\">Hız</h4>"));
    }

    #[test]
    fn it_is_opened_through_a_page_that_goes_on_to_the_place() {
        let dir = std::env::temp_dir().join(format!("auri-ui-help-{}", std::process::id()));
        let page = write(&dir, Language::Turkish, Some("speech.rate")).expect("written");
        let text = std::fs::read_to_string(&page).unwrap();
        assert!(text.contains("content=\"0;url=guide-tr.html#speech.rate\""), "{text}");
        assert_eq!(std::fs::read_to_string(dir.join("guide-tr.html")).unwrap(), TURKISH);
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        assert!(std::fs::read_to_string(write(&dir, Language::English, None).unwrap()).unwrap().contains("url=guide-en.html\""));
        // Nothing half written is left beside them.
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["guide-en.html", "guide-tr.html", "help.html"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
