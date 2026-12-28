//! Auri's user guide, opened in the web browser as NVDA opens its own
//! (`gui.contextHelp.showHelp`): from the Help menu at its beginning, and
//! by F1 in the settings window at the setting that has the focus, or its
//! category. In Auri's language. The guide (made by build.rs from
//! docs/user-guide) is written into the session's runtime directory.
//!
//! It is given to the browser, not to the program for HTML files: that may
//! be an editor or a reader of documents, where the guide does not come up
//! or its links do not work. A browser that may not read the file (a snap)
//! gets the address of the same guide on the web, and so does any browser
//! when the file cannot be written. When nothing opens it, a message says
//! where it is.
//! Not on the login screen, where NVDA opens no browser either.

use crate::Ctx;
use auri_i18n::{Language, Ui};
use gtk::prelude::*;
use std::path::{Path, PathBuf};
use std::rc::Rc;

include!(concat!(env!("OUT_DIR"), "/guide_anchors.rs"));
const ENGLISH: &str = include_str!(concat!(env!("OUT_DIR"), "/guide-en.html"));
const TURKISH: &str = include_str!(concat!(env!("OUT_DIR"), "/guide-tr.html"));

/// The guide of this version on the web: `<language>/<page>` comes after it.
const ON_THE_WEB: &str = concat!("https://github.com/whoknowsla/Auri/blob/v", env!("CARGO_PKG_VERSION"), "/docs/user-guide");

/// Whether the guide has this place.
pub fn has(anchor: &str) -> bool {
    ANCHORS.iter().any(|(place, _)| *place == anchor)
}

/// Open the guide at `anchor` (at its beginning: none), unless `secure`.
pub fn show(ctx: &Rc<Ctx>, parent: Option<&gtk::Window>, anchor: Option<&str>, secure: bool) {
    if secure {
        return;
    }
    let (language, anchor) = (ctx.language.get(), anchor.filter(|a| has(a)));
    let dir = gtk::glib::user_runtime_dir().join("auri-ui");
    let written = write(&dir, language, anchor);
    if let Err(e) = &written {
        eprintln!("auri-ui: the user guide could not be written in {}: {e}", dir.display());
    }
    let file = written.ok().map(|page| gtk::gio::File::for_path(page).uri().to_string());
    let web = on_the_web(language, anchor);
    let browser = gtk::gio::AppInfo::default_for_uri_scheme("https").or_else(|| gtk::gio::AppInfo::default_for_uri_scheme("http"));
    let confined = browser.as_ref().is_some_and(is_a_snap);
    let context = gtk::gdk::Display::default().map(|display| display.app_launch_context());
    for address in addresses(file.as_deref(), &web, confined) {
        let opened = match &browser {
            Some(browser) => browser.launch_uris(&[address], context.as_ref()),
            // No browser is set: whatever the desktop has for the address.
            None => gtk::gio::AppInfo::launch_default_for_uri(address, context.as_ref()),
        };
        match opened {
            Ok(()) => return,
            Err(e) => eprintln!("auri-ui: the user guide could not be opened: {e}"),
        }
    }
    let text = ctx.text(Ui::UserGuideNotOpened { address: &web });
    crate::dialogs::tell(&ctx.app, parent, &ctx.text(Ui::Error), &text, &ctx.text(Ui::Ok), || {});
}

/// What the browser is asked to open, one after another until it opens: the
/// guide on this computer, then the one on the web. A `confined` browser
/// would start and then say that it may not read the file.
fn addresses<'a>(file: Option<&'a str>, web: &'a str, confined: bool) -> Vec<&'a str> {
    file.filter(|_| !confined).into_iter().chain([web]).collect()
}

/// Whether this browser is a snap: it may read neither the runtime directory nor hidden folders.
fn is_a_snap(browser: &gtk::gio::AppInfo) -> bool {
    let command = browser.commandline().map(|c| c.display().to_string()).unwrap_or_default();
    command.contains("/snap/") || browser.id().is_some_and(|id| id.contains("snap"))
}

/// The address of the guide on the web, at `anchor`: there it is a page for each chapter.
fn on_the_web(language: Language, anchor: Option<&str>) -> String {
    let code = language.code();
    match anchor.and_then(|a| ANCHORS.iter().find(|(place, _)| *place == a)) {
        Some((place, page)) => format!("{ON_THE_WEB}/{code}/{page}#{place}"),
        None => format!("{ON_THE_WEB}/{code}/SUMMARY.md"),
    }
}

/// Write the guide in `language` into `dir`, which only the user may enter;
/// the page to open. It goes to `anchor` itself, by a line at its end: a
/// place after `#` in the address a program hands the desktop may not reach
/// the browser (as NVDA found), and a second page that leads there cannot
/// be read by a browser that was given leave for this file alone (Flatpak).
fn write(dir: &Path, language: Language, anchor: Option<&str>) -> std::io::Result<PathBuf> {
    use std::os::unix::fs::{DirBuilderExt, PermissionsExt};
    std::fs::DirBuilder::new().recursive(true).mode(0o700).create(dir)?;
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700))?;
    let (name, guide) = match language {
        Language::Turkish => ("guide-tr.html", TURKISH),
        // The guide is written in English and Turkish only.
        _ => ("guide-en.html", ENGLISH),
    };
    let page = dir.join(name);
    match anchor {
        Some(anchor) => put(&page, &guide.replacen("</body>", &format!("<script>location.hash = \"{anchor}\";</script>\n</body>"), 1))?,
        None => put(&page, guide)?,
    }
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
        // They stand in a script when the guide is opened at one of them.
        assert!(ANCHORS.iter().all(|(place, _)| place.chars().all(|c| c.is_ascii_alphanumeric() || "-_.".contains(c))));
    }

    #[test]
    fn it_is_one_page_that_goes_to_the_place_itself() {
        let dir = std::env::temp_dir().join(format!("auri-ui-help-{}", std::process::id()));
        let page = write(&dir, Language::Turkish, Some("speech.rate")).expect("written");
        assert_eq!(page, dir.join("guide-tr.html"));
        let text = std::fs::read_to_string(&page).unwrap();
        assert!(text.ends_with("<script>location.hash = \"speech.rate\";</script>\n</body>\n</html>\n"));
        use std::os::unix::fs::PermissionsExt;
        assert_eq!(std::fs::metadata(&dir).unwrap().permissions().mode() & 0o777, 0o700);
        // At its beginning it is the guide as it was made.
        assert_eq!(std::fs::read_to_string(write(&dir, Language::Turkish, None).unwrap()).unwrap(), TURKISH);
        assert_eq!(std::fs::read_to_string(write(&dir, Language::English, None).unwrap()).unwrap(), ENGLISH);
        // Nothing half written is left beside them.
        let mut names: Vec<_> = std::fs::read_dir(&dir).unwrap().map(|e| e.unwrap().file_name()).collect();
        names.sort();
        assert_eq!(names, ["guide-en.html", "guide-tr.html"]);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_browser_that_may_not_read_the_file_gets_the_guide_on_the_web() {
        let (file, web) = ("file:///run/user/1000/auri-ui/guide-en.html", on_the_web(Language::English, None));
        assert_eq!(addresses(Some(file), &web, false), [file, web.as_str()]);
        assert_eq!(addresses(Some(file), &web, true), [web.as_str()]);
        assert_eq!(addresses(None, &web, false), [web.as_str()]);
        assert!(web.ends_with("/docs/user-guide/en/SUMMARY.md"), "{web}");
        let at = on_the_web(Language::Turkish, Some("speech.rate"));
        assert!(at.ends_with("/docs/user-guide/tr/settings.md#speech.rate"), "{at}");
    }
}
