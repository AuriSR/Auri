//! The keyboard shortcuts while Auri runs: describing them, trying a
//! change, putting the user's changes in force and into `keymap.toml`, and
//! asking the user to press a shortcut.

use super::addons::{addon_category, proposed_by};
use super::{language, layout_of, Configure, State};
use crate::keyboard::CaptureOutcome;
use auri_config::KeymapEntry;
use auri_input::user::{self, Check, Proposed, Refusal, UserBinding, LAYER_NAMES};
use auri_input::{Gesture, Layout};
use auri_protocol::{
    BindingInfo, EditOutcome, ErrorKind, KeymapCapture, KeymapCaptured, KeymapChange, KeymapCommand, KeymapDescribe, KeymapDescription, KeymapEdit,
    KeymapPreview, KeymapPreviewResult, KeymapSet, KeymapSetResult, Labelled, RpcError, MAX_CAPTURE_MS, MAX_LINE,
};
use std::path::Path;
use std::time::Duration;

/// How long the user has to press a shortcut unless the window says otherwise.
const DEFAULT_CAPTURE: Duration = Duration::from_secs(20);
/// Room the commands of one piece of the description may take on a line.
const DESCRIBE_BUDGET: usize = MAX_LINE * 3 / 4;
/// Changes one list may hold; the built-in shortcuts are a few hundred.
const MAX_CHANGES: usize = 2000;

/// Commands Auri had and has no more (flat review's toggles and DSR's
/// cursor gave way to NVDA's review cursor, 2026-11-24): a shortcut of the
/// user's for one is left out without a word, and leaves the file at the
/// next save.
fn removed_command(command: &str) -> bool {
    matches!(command, "review.toggle" | "review.toggle-restrict") || command.starts_with("auri-cursor.")
}

/// Whether `command` is one of Auri's: one of its list, or the command of a
/// configuration profile, named as a profile can be. Such a command of a
/// profile that is not there (any more) does nothing.
fn known(command: &str) -> bool {
    auri_core::lookup_command(command).is_some()
        || auri_core::profile_of(command).is_some_and(|name| auri_config::profile_name(name).is_ok_and(|filtered| filtered == name))
        // The command of an add-on, named as one can be: its add-on may not run now, and its key is kept for when it does.
        || auri_control::addon_command_parts(command).is_some()
}

/// The command of the configuration profile `name`.
pub(super) fn profile_command(name: &str) -> String {
    format!("{}{name}", auri_core::PROFILE_COMMAND)
}

/// The command of a profile, as the window of input gestures lists it: under
/// "Configuration profiles", by NVDA's description, which is its name too.
fn profile_listed(language: auri_i18n::Language, name: &str) -> KeymapCommand {
    let description = auri_i18n::profile_command_description(language, name);
    KeymapCommand {
        id: profile_command(name),
        category: auri_core::Category::ConfigurationProfiles.key().to_string(),
        name: description.clone(),
        description,
        listed: true,
    }
}

fn layer_name(layer: Option<usize>) -> Option<String> {
    layer.and_then(|i| LAYER_NAMES.get(i)).map(|n| n.to_string())
}

/// One change as the user's list holds it, or why it cannot be one.
fn understood(gesture: &str, command: &str, layout: Option<&str>, layer: Option<&str>, unbind: bool) -> Result<UserBinding, String> {
    let parsed = Gesture::parse(gesture).ok_or_else(|| format!("{gesture:?} is not a shortcut"))?;
    if !known(command) {
        return Err(format!("{command:?} is not a command"));
    }
    let layout = match layout {
        None => None,
        Some(name) => Some(Layout::parse(name).ok_or_else(|| format!("{name:?} is not a keyboard layout"))?),
    };
    // A key of a braille display: in no group, for every keyboard layout.
    if parsed.display_key().is_some() {
        if layout.is_some() || layer.is_some() {
            return Err(format!("{gesture:?} is a key of a braille display: it has no keyboard layout and no group of keys"));
        }
        return Ok(UserBinding { gesture: parsed, command: command.to_string(), layout: None, layer: None, unbind });
    }
    let layer = match layer {
        None => None,
        Some(name) => Some(user::layer_index(name).ok_or_else(|| format!("{name:?} is not a group of keys"))?),
    };
    if !user::editable(layer) {
        return Err(format!("the keys of the group {:?} cannot be changed", layer_name(layer).unwrap_or_default()));
    }
    match (layer, parsed.mods.auri) {
        (None, false) => return Err(format!("{gesture:?} has no Auri key and names no group of keys")),
        (Some(_), true) => return Err(format!("{gesture:?} has the Auri key and cannot belong to a group of plain keys")),
        _ => {}
    }
    // A plain key goes where its command lives, and nowhere else.
    if !unbind && layer.is_some() && user::place(&parsed, command) != Ok(layer) {
        return Err(format!("{command:?} does not belong to the group of keys it is put in"));
    }
    Ok(UserBinding { gesture: parsed, command: command.to_string(), layout, layer, unbind })
}

fn from_wire(entries: &[KeymapChange]) -> Result<Vec<UserBinding>, String> {
    if entries.len() > MAX_CHANGES {
        return Err("too many changes".into());
    }
    entries.iter().map(|e| understood(&e.gesture, &e.command, e.layout.as_deref(), e.layer.as_deref(), e.unbind)).collect()
}

fn to_wire(user: &[UserBinding]) -> Vec<KeymapChange> {
    user.iter()
        .map(|u| KeymapChange {
            gesture: u.gesture.to_string(),
            command: u.command.clone(),
            layout: u.layout.map(|l| l.name().to_string()),
            layer: layer_name(u.layer),
            unbind: u.unbind,
        })
        .collect()
}

fn to_file(user: &[UserBinding]) -> Vec<KeymapEntry> {
    to_wire(user)
        .into_iter()
        .map(|c| KeymapEntry { gesture: c.gesture, command: c.command, layout: c.layout, layer: c.layer, unbind: c.unbind })
        .collect()
}

/// Read the user's shortcuts from `path`. Entries that cannot be used are
/// left out; what was wrong is returned in words, for the log and for
/// `auri config check`. Only looking (`look_only`) finds what a start
/// would find, but leaves a file that cannot be parsed where it is.
pub fn load_user_keymap(path: &Path, look_only: bool) -> (Vec<UserBinding>, Vec<String>) {
    let loaded = if look_only { auri_config::inspect_keymap(path) } else { auri_config::load_keymap(path) };
    let mut problems: Vec<String> =
        loaded.problems.iter().map(|p| if p.key.is_empty() { p.message.clone() } else { format!("{}: {}", p.key, p.message) }).collect();
    let mut user = Vec::new();
    for (i, e) in loaded.entries.iter().enumerate() {
        if removed_command(&e.command) {
            continue;
        }
        match of_file(e) {
            Ok(binding) => user.push(binding),
            // Named by its place in the file, as the problems with its shape are.
            Err(why) => {
                let place = loaded.places.get(i).map_or("an entry", String::as_str);
                problems.push(format!("{place} ({} for {}): {why}; it is left out", e.gesture, e.command));
            }
        }
    }
    (user, problems)
}

/// The change an entry of the file makes, or why it cannot be one.
fn of_file(e: &KeymapEntry) -> Result<UserBinding, String> {
    understood(&e.gesture, &e.command, e.layout.as_deref(), e.layer.as_deref(), e.unbind)
}

fn refused(reason: &str) -> EditOutcome {
    EditOutcome { kind: "refused".into(), command: None, reason: Some(reason.into()) }
}

fn reason(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::NeedsAuri => "needs-auri",
        Refusal::ReadOnly => "read-only",
        Refusal::SameCommand => "same-command",
    }
}

/// Try `edit` on the user's changes, with what the add-ons propose in
/// force like built-in shortcuts. They are changed only when the outcome is "done".
fn edit(proposed: &[Proposed], user: &mut Vec<UserBinding>, edit: &KeymapEdit) -> EditOutcome {
    let done = EditOutcome { kind: "done".into(), command: None, reason: None };
    let layout_of = |name: &Option<String>| match name {
        None => Ok(None),
        Some(n) => Layout::parse(n).map(Some).ok_or(()),
    };
    match edit {
        KeymapEdit::Add { gesture, command, layout, reassign } => {
            let (Some(parsed), true, Ok(layout)) = (Gesture::parse(gesture), known(command), layout_of(layout)) else {
                return refused("invalid");
            };
            // A key of a braille display is for every keyboard layout.
            let layout = layout.filter(|_| parsed.display_key().is_none());
            match user::check_with(proposed, user, &parsed, command, layout) {
                Check::Refused(refusal) => refused(reason(refusal)),
                Check::Taken { command: other } if !reassign => EditOutcome { kind: "taken".into(), command: Some(other), reason: None },
                Check::Taken { .. } | Check::Free => {
                    user::add_with(proposed, user, parsed, command, layout);
                    done
                }
            }
        }
        KeymapEdit::Remove { gesture, command, layout, layer } => {
            let (Some(parsed), Ok(layout)) = (Gesture::parse(gesture), layout_of(layout)) else { return refused("invalid") };
            let layer = match layer {
                None => None,
                Some(name) => match user::layer_index(name) {
                    Some(i) => Some(i),
                    None => return refused("invalid"),
                },
            };
            if !user::editable(layer) {
                return refused("read-only");
            }
            user::remove_with(proposed, user, parsed, command, layout, layer);
            done
        }
    }
}

/// True for a command whose keys, as Auri comes, are all the moving keys of
/// a mode: an arrow, Home, End, Page Up or Page Down, alone or with Shift,
/// Control or Alt, but not with the Auri key and not with Control and Alt
/// together (a table's keys). Such commands are not in the window of input
/// gestures, as NVDA lists none of the keys of its caret (browse mode's
/// lines, characters and selection, a prompt's list).
fn moves_only(command: &str, defaults: &[BindingInfo]) -> bool {
    const MOVING: [&str; 8] = ["up", "down", "left", "right", "home", "end", "pageup", "pagedown"];
    let mut keys = defaults.iter().filter(|b| b.command == command).peekable();
    keys.peek().is_some()
        && keys.all(|b| {
            let parts: Vec<&str> = b.gesture.split('+').collect();
            let (key, mods) = parts.split_last().unwrap_or((&"", &[]));
            MOVING.contains(key) && !mods.contains(&"auri") && !(mods.contains(&"control") && mods.contains(&"alt"))
        })
}

fn bindings(proposed: &[Proposed], user: &[UserBinding]) -> Vec<BindingInfo> {
    user::listed_with(proposed, user)
        .into_iter()
        .map(|l| BindingInfo {
            command: l.command,
            gesture: l.gesture.to_string(),
            layout: l.layout.map(|x| x.name().to_string()),
            layer: layer_name(l.layer),
            user: l.user,
            editable: user::editable(l.layer),
        })
        .collect()
}

impl Configure {
    pub(super) async fn keymap_describe(&self, asked: KeymapDescribe) -> KeymapDescription {
        let settings = self.settings();
        let language = language(&settings);
        let all = auri_core::COMMANDS;
        let defaults = bindings(&[], &[]);
        // After Auri's commands, the command of each configuration profile there is.
        let profiles = self.profiles.lock().engine.names();
        let listed = all.iter().map(|c| KeymapCommand {
            id: c.id.to_string(),
            category: c.category().key().to_string(),
            name: auri_i18n::command_name(language, c.id, c.name),
            description: auri_i18n::command_description(language, c.id, c.description),
            listed: !moves_only(c.id, &defaults),
        });
        let mut commands = Vec::new();
        let mut used = 0usize;
        let mut next = None;
        // And the commands of each add-on that runs, under the add-on's name.
        let of_addons = self.addon_commands();
        let addon_listed = of_addons.iter().flat_map(|addon| {
            addon.commands.iter().map(|c| KeymapCommand {
                id: c.id.clone(),
                category: addon_category(&addon.id),
                name: c.name.clone(),
                description: if c.description.is_empty() { c.name.clone() } else { c.description.clone() },
                listed: true,
            })
        });
        let listed = listed.chain(profiles.iter().map(|name| profile_listed(language, name))).chain(addon_listed);
        for (i, command) in listed.enumerate().skip(asked.offset) {
            used += command.id.len() + command.category.len() + command.name.len() + command.description.len() + 64;
            if used > DESCRIBE_BUDGET && !commands.is_empty() {
                next = Some(i);
                break;
            }
            commands.push(command);
        }
        let categories = auri_core::Category::ALL
            .iter()
            .filter(|category| all.iter().any(|c| c.category() == **category))
            .map(|c| Labelled { id: c.key().to_string(), label: auri_i18n::category_name(language, c.key()).to_string() })
            .chain(of_addons.iter().map(|addon| Labelled { id: addon_category(&addon.id), label: addon.name.clone() }))
            .collect();
        KeymapDescription { commands, next, categories, layout: layout_of(&settings).name().to_string(), language: language.code().to_string() }
    }

    pub(super) async fn keymap_preview(&self, asked: KeymapPreview) -> Result<KeymapPreviewResult, RpcError> {
        let mut user = match &asked.entries {
            Some(entries) => from_wire(entries).map_err(|why| ErrorKind::InvalidParams.error(why))?,
            None => self.state.lock().await.user.clone(),
        };
        // A shortcut is given to the command of a profile that is there.
        let missing = |command: &str| auri_core::profile_of(command).is_some_and(|name| !self.profiles.lock().engine.contains(name));
        // And to the command of an add-on that runs.
        let of_addons = self.addon_commands();
        let stopped = |command: &str| command.starts_with(auri_control::ADDON_COMMAND) && !of_addons.iter().any(|a| a.commands.iter().any(|c| c.id == command));
        let proposed = proposed_by(&of_addons);
        let outcome = asked.edit.as_ref().map(|e| match e {
            KeymapEdit::Add { command, .. } if missing(command) || stopped(command) => refused("invalid"),
            e => edit(&proposed, &mut user, e),
        });
        Ok(KeymapPreviewResult { entries: to_wire(&user), bindings: bindings(&proposed, &user), outcome })
    }

    /// Replace the user's changes: in force for the next key, and written to
    /// the file. What the file holds that this Auri cannot use stays in it,
    /// and so do the changes written into it since Auri read it, unless
    /// `reset` asks for every change this Auri knows to go.
    pub(super) async fn keymap_set(&self, wanted: KeymapSet, reset: bool) -> KeymapSetResult {
        let user = match from_wire(&wanted.entries) {
            Ok(user) => user,
            Err(why) => return KeymapSetResult { applied: false, saved: false, problems: vec![why] },
        };
        let mut state = self.state.lock().await;
        let (saved, problems) = match self.keep_shortcuts(&mut state, user, reset).await {
            Ok(true) => (true, Vec::new()),
            Ok(false) => (false, vec!["Auri was started without its files: the shortcuts are not saved".to_string()]),
            Err(e) => (false, vec![format!("The shortcuts are in force but were not saved: {e}")]),
        };
        KeymapSetResult { applied: true, saved, problems }
    }

    /// Put the user's changes `user` in force for the next key and write
    /// them to the file, with the state locked. False when there is no file
    /// (Auri runs without its files); they are in force all the same.
    pub(super) async fn keep_shortcuts(&self, state: &mut State, user: Vec<UserBinding>, reset: bool) -> Result<bool, String> {
        let bindings = self.keys(&self.settings(), &user);
        if let Some(keyboard) = &self.keyboard {
            keyboard.set_bindings(&bindings);
        }
        self.display_keys.set(bindings.display);
        let saved = match &state.keymap_path {
            None => Ok(false),
            Some(path) => {
                let (path, entries, before, after) = (path.clone(), to_file(&user), state.user.clone(), user.clone());
                // An entry of the file is the window's to take away when it is one of the changes Auri had or has now.
                let kept = move |e: &KeymapEntry| {
                    !removed_command(&e.command) && of_file(e).map_or(true, |binding| !reset && !before.contains(&binding) && !after.contains(&binding))
                };
                // Writing waits for the disk: not on a thread that serves others.
                let written = tokio::task::spawn_blocking(move || auri_config::save_keymap(&path, &entries, kept).map_err(|e| e.to_string()));
                written.await.unwrap_or_else(|_| Err("the file could not be written".into())).map(|()| true)
            }
        };
        if let Err(e) = &saved {
            tracing::warn!(error = %e, "the shortcuts file was not written");
        }
        state.user = user;
        saved
    }

    /// Hold the keyboard until the user has pressed a shortcut, or a key of the braille display.
    pub(super) async fn keymap_capture(&self, asked: KeymapCapture) -> KeymapCaptured {
        let timeout = asked.timeout_ms.map_or(DEFAULT_CAPTURE, Duration::from_millis).min(Duration::from_millis(MAX_CAPTURE_MS));
        let answer = |outcome: &str, gesture: Option<String>| KeymapCaptured { outcome: outcome.into(), gesture };
        let Some(keyboard) = self.keyboard.clone() else { return answer("unavailable", None) };
        let display = self.display_keys.wait();
        // Waiting for a key is not for a thread that serves others.
        let captured = tokio::task::spawn_blocking(move || keyboard.capture(timeout, &display)).await;
        self.display_keys.stop_waiting();
        match captured {
            Ok(CaptureOutcome::DisplayKey(name)) => answer("gesture", Some(auri_braille::key_names::gesture(name))),
            Ok(CaptureOutcome::Gesture(gesture)) => {
                // Only a shortcut that can be written down and read again can be kept.
                let text = gesture.to_string();
                if Gesture::parse(&text) == Some(gesture) {
                    answer("gesture", Some(text))
                } else {
                    answer("unusable", None)
                }
            }
            Ok(CaptureOutcome::Cancelled) => answer("cancelled", None),
            Ok(CaptureOutcome::TimedOut) => answer("timeout", None),
            Ok(CaptureOutcome::Unavailable) | Err(_) => answer("unavailable", None),
        }
    }
}
