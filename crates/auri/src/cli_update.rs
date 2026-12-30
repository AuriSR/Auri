//! `auri update`: a newer version of Auri looked for, downloaded and installed.
//!
//! Auri itself and its windows do it with these commands too, with the
//! options that are not in the help.

use crate::cli::{emit, EXIT_FAILURE, EXIT_OK, EXIT_USAGE};
use auri_protocol::{UPDATE_NOBODY_ASKS, UPDATE_NO_NETWORK, UPDATE_REFUSED};
use auri_update::{AsRoot, Error, Failure, Kind, Server, Updater};
use clap::Subcommand;
use std::ffi::OsString;
use std::io::{IsTerminal, Write};
use std::path::PathBuf;

const RUNNING: &str = env!("CARGO_PKG_VERSION");

#[derive(Subcommand)]
pub enum UpdateAction {
    /// Say whether there is a newer version than this one.
    Check {
        #[arg(long)]
        json: bool,
        /// Internal: do not tell of a version that was dismissed.
        #[arg(long, hide = true)]
        automatic: bool,
    },
    /// Download the newest version, without installing it.
    Download {
        /// Internal: print each new percentage as a line of its own.
        #[arg(long, hide = true)]
        progress: bool,
    },
    /// Install the newest version; it is downloaded first when it was not yet.
    Install {
        /// Internal: install what was downloaded, and ask nothing on the terminal.
        #[arg(long, hide = true)]
        unattended: bool,
    },
    /// Internal: what the last check found.
    #[command(hide = true)]
    Status,
    /// Internal: tell of the version found again.
    #[command(hide = true)]
    Remind,
    /// Internal: do not tell of the version found again.
    #[command(hide = true)]
    Dismiss,
    /// Internal: what only the administrator may do of an update.
    #[command(hide = true)]
    AsRoot {
        #[arg(long)]
        kind: String,
        #[arg(long)]
        prefix: PathBuf,
        #[arg(long)]
        key_helper: bool,
        #[arg(long)]
        only_key_helper: bool,
        /// Each file as SHA256=PATH.
        files: Vec<OsString>,
    },
}

/// What went wrong, and the exit status that says it.
struct Wrong(String, u8);

impl From<Error> for Wrong {
    fn from(e: Error) -> Wrong {
        Wrong(e.to_string(), if matches!(e, Error::Network(_)) { UPDATE_NO_NETWORK } else { EXIT_FAILURE })
    }
}

impl From<Failure> for Wrong {
    fn from(e: Failure) -> Wrong {
        let status = match e {
            Failure::Refused => UPDATE_REFUSED,
            Failure::NobodyAsks => UPDATE_NOBODY_ASKS,
            Failure::Failed(_) => EXIT_FAILURE,
        };
        Wrong(e.to_string(), status)
    }
}

pub fn command(action: UpdateAction) -> u8 {
    match done(action) {
        Ok(()) => EXIT_OK,
        Err(Wrong(why, status)) => {
            eprintln!("auri: {}.", why.trim_end_matches('.'));
            status
        }
    }
}

fn json(status: &auri_protocol::UpdateStatus) {
    emit(format_args!("{}", serde_json::to_string(status).unwrap_or_default()));
}

fn done(action: UpdateAction) -> Result<(), Wrong> {
    if let UpdateAction::AsRoot { kind, prefix, key_helper, only_key_helper, files } = action {
        let kind = Kind::parse(&kind).ok_or_else(|| Wrong(format!("{kind} is no way Auri is installed"), EXIT_USAGE))?;
        let files: Option<Vec<_>> = files.iter().map(|file| AsRoot::file(file)).collect();
        let files = files.ok_or_else(|| Wrong("a file is written as SHA256=PATH".into(), EXIT_USAGE))?;
        return Ok(auri_update::as_root(&AsRoot { kind, prefix, key_helper, only_key_helper, files })?);
    }
    let Some(updater) = Updater::open(RUNNING) else {
        let why = "this Auri was not installed by its installer or by one of its own packages, so it cannot update itself. Update it the way it was installed";
        return Err(Wrong(why.into(), EXIT_FAILURE));
    };
    if matches!(action, UpdateAction::Download { .. } | UpdateAction::Install { .. }) && updater.is_of_another_user() {
        return Err(Wrong("this Auri is in the folder of another user. Update it as that user, without sudo".into(), EXIT_FAILURE));
    }
    match action {
        UpdateAction::Check { json: as_json, automatic } => {
            let found = updater.check(&Server::new()?, automatic)?;
            match (&found.version, &found.pending) {
                _ if as_json => json(&found),
                (None, _) => emit(format_args!("There is no newer version than this one, Auri {RUNNING}.")),
                (Some(version), _) if found.by_hand => return Err(no_file(version)),
                (version, pending) if version == pending => {
                    emit(format_args!("Auri {} is downloaded. Install it with: auri update install", found.version.as_deref().unwrap_or_default()))
                }
                (Some(version), _) => emit(format_args!("Auri {version} is available. Install it with: auri update install")),
            }
            if !as_json && !found.changes.is_empty() {
                emit(format_args!("What is new:\n{}", found.changes));
            }
        }
        UpdateAction::Status => json(&updater.status()),
        UpdateAction::Remind => updater.remind()?,
        UpdateAction::Dismiss => updater.dismiss()?,
        UpdateAction::Download { progress } => {
            let version = download(&updater, progress)?;
            if !progress {
                emit(format_args!("Auri {version} is downloaded. Install it with: auri update install"));
            }
        }
        // The window says which version it is.
        UpdateAction::Install { unattended: true } => emit(format_args!("{}", installed(&updater, false)?)),
        UpdateAction::Install { unattended: false } => {
            let newest = updater.check(&Server::new()?, false)?;
            let Some(version) = &newest.version else {
                emit(format_args!("There is no newer version than this one, Auri {RUNNING}."));
                return Ok(());
            };
            if newest.by_hand {
                return Err(no_file(version));
            }
            if newest.version != newest.pending {
                download(&updater, false)?;
            }
            let version = installed(&updater, std::io::stdin().is_terminal())?;
            emit(format_args!("Auri {version} is installed. An Auri that runs is still the one before: start it again with auri restart."));
        }
        UpdateAction::AsRoot { .. } => {}
    }
    Ok(())
}

fn no_file(version: &str) -> Wrong {
    auri_update::Version::parse(version).map_or_else(|| Error::NoRelease.into(), |version| Error::NoFile(version).into())
}

/// Install the update that waits; a key helper that stayed as it was is told of, and no failure.
fn installed(updater: &Updater, attended: bool) -> Result<auri_update::Version, Wrong> {
    let (version, helper) = updater.install(attended)?;
    if let Some(why) = helper {
        eprintln!("auri: the key helper is still the one before, which works with this Auri too: {why}.");
    }
    Ok(version)
}

/// Download the newest version, and say how far it is: each percentage for a window, every tenth for a reader.
fn download(updater: &Updater, each: bool) -> Result<auri_update::Version, Wrong> {
    let mut said = 0;
    if !each {
        emit(format_args!("Downloading the newest version of Auri."));
    }
    Ok(updater.download(&Server::new()?, &mut |percent| {
        if each {
            emit(format_args!("{percent}"));
            let _ = std::io::stdout().flush();
        } else if percent / 10 > said {
            said = percent / 10;
            emit(format_args!("{percent} percent."));
        }
    })?)
}
