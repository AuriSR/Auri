//! What the Add-ons window says of an add-on: its row of the list, its
//! details, why it does not run, what it asks to be allowed.
//!
//! Whatever an add-on says of itself is shown as plain text, never as markup.

use super::words;
use crate::Ctx;
use auri_i18n::{AddonState, AddonUi};
use auri_protocol::{AddonInfo, AddonProblem, AddonStatus};

fn state(status: AddonStatus) -> AddonState {
    match status {
        AddonStatus::Enabled => AddonState::Enabled,
        AddonStatus::Disabled => AddonState::Disabled,
        AddonStatus::Incompatible => AddonState::Incompatible,
        AddonStatus::Failed => AddonState::Failed,
        AddonStatus::NotRunning => AddonState::NotRunning,
    }
}

/// The row of the list: the name, the status, the version (NVDA's columns).
pub(super) fn row(ctx: &Ctx, addon: &AddonInfo) -> String {
    words(ctx, AddonUi::Row { name: &addon.name, state: state(addon.status), version: &addon.version })
}

/// Why an add-on does not run.
pub(super) fn problem(ctx: &Ctx, problem: &AddonProblem) -> String {
    let text = match problem {
        AddonProblem::NeedsNewerAuri { minimum } => AddonUi::NeedsNewerAuri { minimum },
        AddonProblem::NeedsNewerInterface => AddonUi::NeedsNewerInterface,
        AddonProblem::TooOld => AddonUi::TooOld,
        AddonProblem::NoProgram { processor } => AddonUi::NoProgram { processor },
        AddonProblem::DidNotStart { why } => AddonUi::DidNotStart { why },
        AddonProblem::Stopped => AddonUi::Stopped,
    };
    words(ctx, text)
}

/// What an add-on asks to be allowed, one line each.
pub(super) fn permissions(ctx: &Ctx, asked: &[String]) -> String {
    if asked.is_empty() {
        return words(ctx, AddonUi::NoPermissions);
    }
    let mut lines = vec![words(ctx, AddonUi::AsksFor)];
    lines.extend(asked.iter().map(|p| format!("- {}", words(ctx, AddonUi::Permission(p)))));
    lines.join("\n")
}

/// The details of the add-on chosen, a line or a paragraph each.
pub(super) fn details(ctx: &Ctx, addon: &AddonInfo) -> String {
    let mut lines = Vec::new();
    if !addon.description.is_empty() {
        lines.push(addon.description.clone());
    }
    lines.push(format!("{} {}", words(ctx, AddonUi::Status), words(ctx, AddonUi::State(state(addon.status)))));
    if let Some(why) = &addon.problem {
        let text = problem(ctx, why);
        lines.push(match addon.status {
            AddonStatus::Incompatible => format!("{} {text}", words(ctx, AddonUi::IncompatibleReason)),
            _ => text,
        });
    }
    lines.push(format!("{} {}", words(ctx, AddonUi::Version), addon.version));
    if !addon.author.is_empty() {
        lines.push(format!("{} {}", words(ctx, AddonUi::Author), addon.author));
    }
    if let Some(url) = &addon.url {
        lines.push(format!("{} {url}", words(ctx, AddonUi::Homepage)));
    }
    lines.push(permissions(ctx, &addon.permissions));
    if !addon.commands.is_empty() {
        lines.push(words(ctx, AddonUi::Commands));
        lines.extend(addon.commands.iter().map(|c| match c.description.is_empty() {
            true => format!("- {}", c.name),
            false => format!("- {}: {}", c.name, c.description),
        }));
    }
    if let Some(changes) = addon.changelog.as_deref().filter(|c| !c.trim().is_empty()) {
        lines.push(format!("{}\n{}", words(ctx, AddonUi::Changes), changes.trim()));
    }
    lines.join("\n")
}
