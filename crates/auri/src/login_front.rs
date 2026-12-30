//! Whether the session of the login screen is the one in front, as logind
//! has it (`Active`), and which virtual terminal is its own.
//!
//! GDM keeps its login screen after somebody signed in: it goes on behind
//! their session for some seconds, and for as long as it is a text console
//! that is in front. What logind's signals say is not believed, only taken
//! for word that it is to be asked again, so nobody else on the system bus
//! can silence Auri. Where logind does not answer, the session counts as
//! the one in front: a login screen that says nothing is worse.

use crate::session_lock::{ask, LOGIND, LOGIND_MANAGER, LOGIND_PATH, LOGIND_SESSION, PROPERTIES};
use futures_util::StreamExt;
use std::collections::HashMap;
use std::time::Duration;
use zbus::{Connection, MatchRule, MessageStream, OwnedObjectPath, OwnedVariant};

/// How soon logind is asked again when it did not answer, at first and at most.
const AGAIN: Duration = Duration::from_secs(1);
const AGAIN_AT_MOST: Duration = Duration::from_secs(30);
/// Asked now and then without a signal too: one may be lost.
const NOW_AND_THEN: Duration = Duration::from_secs(20);

/// A session of the user Auri runs as.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Own {
    path: OwnedObjectPath,
    /// It is one somebody signed in to, not a login screen's.
    pub of_a_user: bool,
    pub front: bool,
    /// Its virtual terminal, where it has one.
    pub terminal: Option<u32>,
}

/// The session of the login screen that user `uid` has. A service of the
/// service manager is in no session as logind sees it, so it is looked for
/// among those of the user: a login screen's first. `None`: none is found,
/// or logind does not answer.
pub async fn look(bus: &Connection, uid: u32) -> Option<Own> {
    type Listed = (String, u32, String, String, OwnedObjectPath);
    let sessions: Vec<Listed> = ask(bus, LOGIND, LOGIND_PATH, LOGIND_MANAGER, "ListSessions", &()).await.ok()?;
    let mut found: Option<Own> = None;
    for (_, _, _, _, path) in sessions.into_iter().filter(|s| s.1 == uid) {
        let Ok(said) = ask::<_, HashMap<String, OwnedVariant>>(bus, LOGIND, path.as_str(), PROPERTIES, "GetAll", &(LOGIND_SESSION,)).await else {
            continue;
        };
        let word = |name: &str| said.get(name).and_then(|v| <&str>::try_from(v).ok()).unwrap_or_default();
        let (class, state) = (word("Class"), word("State"));
        let own = Own {
            path,
            of_a_user: class.starts_with("user"),
            front: said.get("Active").and_then(|v| bool::try_from(v).ok()).unwrap_or(true),
            terminal: said.get("VTNr").and_then(|v| u32::try_from(v).ok()).filter(|t| *t > 0),
        };
        // Neither one that has ended, nor the service manager's own.
        if state == "closing" || !(own.of_a_user || class == "greeter") {
            continue;
        }
        if found.as_ref().is_none_or(|f| f.of_a_user && !own.of_a_user) {
            found = Some(own);
        }
    }
    found
}

/// What logind says of a session when it is asked.
enum Now {
    Front(bool),
    /// It has ended.
    Gone,
    NoAnswer,
}

async fn now(bus: &Connection, session: &OwnedObjectPath) -> Now {
    match ask::<_, OwnedVariant>(bus, LOGIND, session.as_str(), PROPERTIES, "Get", &(LOGIND_SESSION, "Active")).await {
        Ok(active) => bool::try_from(&active).map_or(Now::NoAnswer, Now::Front),
        Err(e) if e == "org.freedesktop.DBus.Error.UnknownObject" => Now::Gone,
        Err(_) => Now::NoAnswer,
    }
}

/// Tell `tell` whenever the session of the login screen comes to the front
/// or leaves it, from what `own` (what `look` found) says on, until it has ended.
/// True when it is one somebody signed in to: logind may say so only later.
pub async fn follow(bus: Connection, uid: u32, own: Option<Own>, mut tell: impl FnMut(bool)) -> bool {
    let mut front = own.as_ref().is_none_or(|own| own.front);
    let mut told = |now: bool| {
        if now != std::mem::replace(&mut front, now) {
            tell(now);
        }
    };
    let mut wait = AGAIN;
    let mut own = own;
    let session = loop {
        if let Some(own) = own {
            if own.of_a_user {
                told(false);
                return true;
            }
            told(own.front);
            break own.path;
        }
        tokio::time::sleep(wait).await;
        wait = (wait * 2).min(AGAIN_AT_MOST);
        own = look(&bus, uid).await;
    };
    // Signals first, then what is so now: nothing falls between.
    let mut signals = changes(&bus, &session).await;
    loop {
        let wait = match now(&bus, &session).await {
            Now::Front(front) => {
                told(front);
                NOW_AND_THEN
            }
            Now::Gone => {
                told(false);
                return false;
            }
            Now::NoAnswer => AGAIN,
        };
        let signal = async {
            match signals.as_mut() {
                Some(signals) => signals.next().await.is_some(),
                None => std::future::pending().await,
            }
        };
        tokio::select! {
            there = signal => if !there { signals = None },
            _ = tokio::time::sleep(wait) => {}
        }
    }
}

async fn changes(bus: &Connection, session: &OwnedObjectPath) -> Option<MessageStream> {
    let rule = MatchRule::builder().msg_type(zbus::message::Type::Signal).sender(LOGIND);
    let rule = rule.path(session.clone()).interface(PROPERTIES).member("PropertiesChanged").build().ok()?;
    MessageStream::for_match_rule(rule, bus, None).await.ok()
}

#[cfg(test)]
#[path = "login_front_tests.rs"]
mod tests;
