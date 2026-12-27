//! Installing an add-on, as NVDA does from a file ("Install from external
//! source", or the file opened in the file manager): Auri looks into the
//! bundle without running anything of it; an add-on that cannot run here
//! is refused with the reason; for the others NVDA's question, "Add-on
//! Installation", with what Auri adds to it: that an add-on is a program,
//! what it asks to be allowed, and which version it replaces. Yes is the
//! default, as NVDA's, when the user asked for it; a question that came
//! by itself (a file someone opened) answers No to Enter, as Auri's other
//! questions that came by themselves do. Installed, the add-on runs at once, and the Add-ons
//! window shows it, chosen.

use super::{not_done, text, words, Win, CHANGE_WITHIN};
use crate::link::Failure;
use crate::{dialogs, Ctx};
use auri_i18n::{AddonUi, Ui};
use auri_protocol::{method, AddonChanged, AddonInspection, AddonStatus, AddonsDescription};
use gtk::prelude::*;
use gtk::{gio, glib};
use serde_json::json;
use std::rc::Rc;

/// The extension of an add-on's bundle.
const PATTERN: &str = "*.auri-addon";

/// The question about the bundle Auri was asked to show (`auri addon open`).
pub fn open(ctx: &Rc<Ctx>) {
    start(ctx, None, None);
}

/// "Install from external source": the file is chosen, then asked about.
pub(super) fn choose(win: &Rc<Win>) {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some(&words(&win.ctx, AddonUi::FileKind)));
    filter.add_pattern(PATTERN);
    let filters = gio::ListStore::new::<gtk::FileFilter>();
    filters.append(&filter);
    let dialog = gtk::FileDialog::builder().title(words(&win.ctx, AddonUi::ChooseFile)).modal(true).filters(&filters).default_filter(&filter).build();
    let (ctx, parent) = (win.ctx.clone(), win.window.downgrade());
    dialog.open(Some(&win.window), gio::Cancellable::NONE, move |chosen| {
        // Dismissed: nothing is asked.
        let Ok(file) = chosen else { return };
        match file.path().and_then(|p| p.to_str().map(str::to_string)) {
            Some(path) => start(&ctx, parent.upgrade(), Some(path)),
            None => tell(&ctx, parent.upgrade().as_ref(), &words(&ctx, AddonUi::CannotInstall)),
        }
    });
}

fn tell(ctx: &Rc<Ctx>, parent: Option<&gtk::Window>, text: &str) {
    dialogs::tell(&ctx.app, parent, &words(ctx, AddonUi::InstallTitle), text, &ctx.text(Ui::Ok), || {});
    heard(parent);
}

/// A question or message was just shown over `parent`. One over nothing
/// came by itself (a package opened in the file manager), in an interface
/// that may have run for long: the toolkit reports no focus for such a
/// window, and Auri would say nothing of a question that has the keyboard.
/// Its focus is reported once more when it is the active window.
fn heard(parent: Option<&gtk::Window>) {
    if parent.is_none() {
        if let Some(window) = dialogs::pending() {
            crate::focus_again_when_active(&window);
        }
    }
}

/// How much of what an add-on says of itself the question reads out.
const DESCRIPTION_SHOWN: usize = 200;

/// Ask Auri what the bundle at `path` holds (`None`: the one it was asked
/// to show), then ask the user.
pub(super) fn start(ctx: &Rc<Ctx>, parent: Option<gtk::Window>, path: Option<String>) {
    let asked = ctx.clone();
    let parent = parent.map(|p| p.downgrade());
    ctx.link.call(method::ADDONS_INSPECT, json!({ "path": path }), move |inspected: Result<AddonInspection, Failure>| {
        let parent = parent.as_ref().and_then(glib::WeakRef::upgrade);
        match inspected {
            Ok(found) => question(&asked, parent, found),
            Err(failure) => {
                not_done(&asked, parent.as_ref(), failure, |why| AddonUi::InstallFailed { why });
                heard(parent.as_ref());
            }
        }
    });
}

/// What the question says. Auri's own words come first: NVDA's question,
/// that an add-on is a program, what it asks to be allowed, the version it
/// replaces. What the add-on says of itself comes last, named as its own
/// and cut short: it cannot pass for Auri's words, nor push them away.
pub(super) fn question_text(ctx: &Ctx, found: &AddonInspection) -> String {
    let addon = &found.addon;
    let mut lines = vec![words(ctx, AddonUi::InstallQuestion { name: &addon.name, version: &addon.version })];
    lines.push(words(ctx, AddonUi::IsAProgram));
    lines.push(text::permissions(ctx, &addon.permissions));
    match &found.installed {
        Some(installed) if found.older => lines.push(words(ctx, AddonUi::ReplacesNewer { installed })),
        Some(installed) => lines.push(words(ctx, AddonUi::Replaces { installed })),
        None => {}
    }
    if !addon.author.is_empty() {
        lines.push(format!("{} {}", words(ctx, AddonUi::Author), addon.author));
    }
    let said = addon.description.lines().map(str::trim).find(|line| !line.is_empty()).unwrap_or_default();
    if !said.is_empty() {
        let mut shown: String = said.chars().take(DESCRIPTION_SHOWN).collect();
        if said.chars().count() > DESCRIPTION_SHOWN || addon.description.trim().lines().count() > 1 {
            shown.push('…');
        }
        lines.push(format!("{} {shown}", words(ctx, AddonUi::Description)));
    }
    lines.join("\n")
}

pub(super) fn question(ctx: &Rc<Ctx>, parent: Option<gtk::Window>, found: AddonInspection) {
    ctx.close_menu();
    // It cannot run here: said with the reason, and not installed.
    if found.addon.status == AddonStatus::Incompatible {
        let why = found.addon.problem.as_ref().map(|p| text::problem(ctx, p)).unwrap_or_default();
        let refusal = format!("{}\n{} {}\n{why}", words(ctx, AddonUi::CannotInstall), found.addon.name, found.addon.version);
        tell(ctx, parent.as_ref(), refusal.trim_end());
        return;
    }
    let came_by_itself = parent.is_none();
    let buttons = [ctx.text(Ui::Yes), ctx.text(Ui::No)];
    let (asked, over) = (ctx.clone(), parent.as_ref().map(|p| p.downgrade()));
    let title = words(ctx, AddonUi::InstallTitle);
    // What a key meant for another window answers is No.
    let answers = if came_by_itself { (1, 1) } else { (0, 1) };
    dialogs::ask(&ctx.app, parent.as_ref(), &title, &question_text(ctx, &found), &buttons, answers, move |answer| {
        if answer != 0 {
            return;
        }
        let (ctx, id) = (asked.clone(), found.addon.id.clone());
        // With the add-on that was asked about: a file that holds another by now is not installed.
        let which = json!({ "path": found.path, "id": found.addon.id, "version": found.addon.version });
        asked.link.call_within(method::ADDONS_INSTALL, which, CHANGE_WITHIN, move |done: Result<AddonChanged, Failure>| {
            let parent = over.as_ref().and_then(glib::WeakRef::upgrade);
            match done {
                Ok(changed) => installed(&ctx, &id, changed),
                Err(failure) => not_done(&ctx, parent.as_ref(), failure, |why| AddonUi::InstallFailed { why }),
            }
        });
    });
    if came_by_itself {
        heard(None);
    }
}

/// The add-on `id` was installed: the Add-ons window shows it, chosen; one
/// that was not open is opened.
fn installed(ctx: &Rc<Ctx>, id: &str, changed: AddonChanged) {
    let open = ctx.addons.borrow().clone();
    if let Some(win) = open {
        win.window.present();
        win.changed(id, changed);
        return;
    }
    let (asked, id) = (ctx.clone(), id.to_string());
    ctx.link.call(method::ADDONS_DESCRIBE, serde_json::Value::Null, move |described: Result<AddonsDescription, Failure>| match described {
        // One that was opened meanwhile is brought up to date instead.
        Ok(d) => super::show(&asked, d, Some(&id)).say_unbound(&changed.unbound),
        Err(failure) => asked.failed(None, failure),
    });
}
