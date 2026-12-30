//! The key helper while Auri runs. It may be started later than Auri, be
//! updated, or fail again and again: it is asked again when it does not
//! serve Auri, and the user hears what they should know of it, once: that
//! the commands are back, which keyboard has none, and, when keys are taken
//! for the first time ever, how to take the keyboard back.

use super::*;
use auri_core::HostNews;
use auri_i18n::{key_helper_text, KeyHelperMessage, Language};
use auri_input::helper::Trouble;
use std::collections::BTreeSet;

/// How often the key helper is asked again while keys are wanted and it
/// does not serve Auri, and how often its keyboards are looked at.
const HELPER_RETRY: Duration = Duration::from_secs(3);
/// How soon it is looked at again while there is something to tell.
const LOOK_AGAIN: Duration = Duration::from_millis(500);
/// A keyboard lost this long ago does not count any more.
const RECENT: Duration = Duration::from_secs(5 * 60);
/// How long keys have to come before the user hears that commands are back,
/// once the keyboard was lost twice in a short time: each time after that
/// would be told otherwise, for as long as the fault lasts.
const STEADY: Duration = Duration::from_secs(30);
/// The file in Auri's state directory that says the user was told how to
/// take the keyboard back.
const WAY_OUT_TOLD: &str = "keyboard-release-told";

/// How the user hears something that happened by itself.
pub(super) struct Voice {
    pub(super) news: mpsc::UnboundedSender<HostNews>,
    pub(super) language: Language,
    /// Where it is kept what was told once and for all; `None` where
    /// nothing is kept, and nothing of that kind is told.
    pub(super) kept: Option<PathBuf>,
}

impl Voice {
    fn say(&self, message: KeyHelperMessage<'_>) {
        let _ = self.news.send(HostNews::Message(key_helper_text(self.language, message)));
    }

    /// Say how to take the keyboard back, the first time ever.
    fn way_out(&self) {
        let Some(dir) = &self.kept else { return };
        let told = dir.join(WAY_OUT_TOLD);
        if told.exists() {
            return;
        }
        self.say(KeyHelperMessage::WayOut);
        if let Err(e) = std::fs::create_dir_all(dir).and_then(|()| std::fs::write(&told, "")) {
            tracing::warn!(error = %e, "it is not kept that the user was told how to take the keyboard back");
        }
    }
}

/// What the user is told of a trouble.
fn words_of(trouble: &Trouble) -> KeyHelperMessage<'_> {
    use KeyHelperMessage::*;
    match trouble {
        Trouble::Layout(layout) if layout.is_empty() => UnknownLayoutInUse,
        Trouble::Layout(layout) => UnknownLayout { layout },
        Trouble::LeftAlone(name) | Trouble::Busy(name) | Trouble::Made(name) if name.is_empty() => WithoutCommands,
        Trouble::LeftAlone(keyboard) => LeftAlone { keyboard },
        Trouble::Busy(keyboard) => HeldByAnother { keyboard },
        Trouble::Made(keyboard) => MadeByAnother { keyboard },
    }
}

/// Something to tell the user now.
#[derive(Debug, PartialEq, Eq)]
enum Tell {
    /// The commands work again.
    Back,
    /// Something about a keyboard.
    Of(Trouble),
    /// How to take the keyboard back, if it was never told.
    WayOut,
}

/// The keyboards of the helper as they are found at a look.
struct Found {
    /// It holds one.
    holds: bool,
    troubles: Vec<Trouble>,
}

/// What the user was told, and what is still to be told.
#[derive(Default)]
struct Account {
    /// The helper serves Auri again, and the user does not know yet.
    returned: bool,
    /// Since when it holds a keyboard without a break.
    holds_since: Option<Instant>,
    /// The troubles found at the last look. One counts when it is found
    /// twice: the helper tells of the keyboards one after the other.
    seen: Vec<Trouble>,
    told: BTreeSet<Trouble>,
    way_out: bool,
}

impl Account {
    /// The helper serves Auri again.
    fn returned(&mut self) {
        self.returned = true;
    }

    /// The helper does not serve Auri.
    fn away(&mut self) {
        self.returned = false;
        self.holds_since = None;
        self.seen.clear();
    }

    /// Whether to look again soon: there is something that may have to be told.
    fn is_open(&self) -> bool {
        self.returned || self.seen.iter().any(|trouble| !self.told.contains(trouble))
    }

    /// What to tell now. `losses` are the times the keyboard was lost at.
    fn look(&mut self, found: Found, losses: &[Instant], now: Instant) -> Vec<Tell> {
        let mut tell = Vec::new();
        self.holds_since = found.holds.then(|| self.holds_since.unwrap_or(now));
        if let Some(since) = self.holds_since {
            let recent = losses.iter().filter(|at| now.saturating_duration_since(**at) < RECENT).count();
            let steady = if recent < 2 { Duration::ZERO } else { STEADY };
            if self.returned && now.saturating_duration_since(since) >= steady {
                self.returned = false;
                tell.push(Tell::Back);
            }
            if !std::mem::replace(&mut self.way_out, true) {
                tell.push(Tell::WayOut);
            }
        }
        for trouble in &found.troubles {
            if self.seen.contains(trouble) && self.told.insert(trouble.clone()) {
                tell.push(Tell::Of(trouble.clone()));
            }
        }
        self.seen = found.troubles;
        tell
    }
}

/// While keys are wanted and the key helper does not serve Auri (it is not
/// running yet, it was started anew), ask it again every few seconds, and
/// tell the state owner when keys are captured after all. Not after the
/// emergency chord: then the user stopped the keys, and only the user
/// starts them. Ends with the keyboard.
pub(super) fn watch(keyboard: Weak<Inner>) {
    let spawned = std::thread::Builder::new().name("auri-key-helper".into()).spawn(move || {
        let mut account = Account::default();
        loop {
            std::thread::sleep(if account.is_open() { LOOK_AGAIN } else { HELPER_RETRY });
            let Some(keyboard) = keyboard.upgrade().map(Keyboard) else { return };
            look(&keyboard, &mut account);
        }
    });
    if let Err(e) = spawned {
        tracing::warn!(error = %e, "the key helper is not asked again when it does not answer");
    }
}

fn look(keyboard: &Keyboard, account: &mut Account) {
    if !keyboard.is_running() {
        account.away();
        let wanted = keyboard.0.wanted.lock().unwrap_or_else(PoisonError::into_inner).clone();
        let Some(setup) = wanted.filter(|_| !keyboard.0.flags.released.load(Ordering::SeqCst)) else { return };
        match keyboard.start(&setup) {
            Ok(_) => {
                tracing::info!("the key helper serves Auri");
                account.returned();
            }
            Err(e) => tracing::debug!(error = %e, "the key helper does not serve Auri yet"),
        }
        return;
    }
    let found = match keyboard.backend().as_ref() {
        Some(Backend::Helper(helper)) => Found { holds: helper.holds_a_keyboard(), troubles: helper.troubles() },
        _ => return,
    };
    let voice = keyboard.0.voice.lock().unwrap_or_else(PoisonError::into_inner);
    // Before Auri has its voice nothing is told, and so nothing counts as told.
    let Some(voice) = voice.as_ref() else { return };
    let losses = keyboard.0.flags.losses.lock().unwrap_or_else(PoisonError::into_inner).clone();
    for tell in account.look(found, &losses, Instant::now()) {
        match tell {
            Tell::Back => {
                let _ = keyboard.0.commands.send(UserInput::KeyboardCaptured);
            }
            Tell::Of(trouble) => {
                // Without its name: that is said to the user, and is nothing for the log.
                tracing::warn!("the keys of a keyboard do not come to Auri as they should, which the user is told");
                voice.say(words_of(&trouble));
            }
            Tell::WayOut => voice.way_out(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(holds: bool, troubles: &[Trouble]) -> Found {
        Found { holds, troubles: troubles.to_vec() }
    }

    /// An account of a user who knows how to take the keyboard back.
    fn account() -> Account {
        Account { way_out: true, ..Account::default() }
    }

    #[test]
    fn commands_are_back_when_a_keyboard_is_held_and_not_before() {
        let (mut account, now) = (account(), Instant::now());
        account.returned();
        assert!(account.look(found(false, &[]), &[now], now).is_empty(), "the helper answers, and holds nothing yet");
        assert!(account.is_open(), "it is looked at again soon");
        assert_eq!(account.look(found(true, &[]), &[now], now), [Tell::Back]);
        assert!(account.look(found(true, &[]), &[now], now).is_empty(), "said once");
        assert!(!account.is_open());
        // A helper that ends before it held anything was never back.
        account.returned();
        account.look(found(false, &[]), &[now], now);
        account.away();
        assert!(account.look(found(true, &[]), &[now], now).is_empty());
    }

    #[test]
    fn a_keyboard_lost_again_and_again_is_back_only_once_it_stays() {
        let (mut account, start) = (account(), Instant::now());
        let at = |seconds: u64| start + Duration::from_secs(seconds);
        let losses = [at(0), at(5)];
        account.returned();
        assert!(account.look(found(true, &[]), &losses, at(8)).is_empty());
        assert!(account.look(found(true, &[]), &losses, at(37)).is_empty());
        // Lost once more: the time counts from the start again.
        account.away();
        account.returned();
        assert!(account.look(found(true, &[]), &losses, at(40)).is_empty());
        assert!(account.look(found(true, &[]), &losses, at(69)).is_empty());
        assert_eq!(account.look(found(true, &[]), &losses, at(70)), [Tell::Back]);
        // Long after, a loss is a first one again.
        account.away();
        account.returned();
        assert_eq!(account.look(found(true, &[]), &[at(0), at(5), at(1000)], at(1003)), [Tell::Back]);
    }

    #[test]
    fn a_keyboard_without_commands_is_told_once_after_it_was_found_twice() {
        let (mut account, now) = (account(), Instant::now());
        let (pad, busy) = (Trouble::LeftAlone("Pad".into()), Trouble::Busy("Keys".into()));
        assert!(account.look(found(true, &[pad.clone(), busy.clone()]), &[], now).is_empty(), "the helper may not be done with them");
        assert!(account.is_open());
        assert_eq!(account.look(found(true, std::slice::from_ref(&pad)), &[], now), [Tell::Of(pad.clone())], "the other became free");
        assert!(!account.is_open());
        // Not again, also when the helper was started anew meanwhile.
        account.away();
        for _ in 0..3 {
            assert!(account.look(found(true, std::slice::from_ref(&pad)), &[], now).is_empty());
        }
        // One that is plugged in later is told of as well.
        account.look(found(true, &[pad.clone(), busy.clone()]), &[], now);
        assert_eq!(account.look(found(true, &[pad, busy.clone()]), &[], now), [Tell::Of(busy)]);
    }

    #[test]
    fn how_to_take_the_keyboard_back_is_said_the_first_time_ever_that_keys_are_taken() {
        let mut account = Account::default();
        assert!(account.look(found(false, &[]), &[], Instant::now()).is_empty(), "no key is taken yet");
        assert_eq!(account.look(found(true, &[]), &[], Instant::now()), [Tell::WayOut]);
        assert!(account.look(found(true, &[]), &[], Instant::now()).is_empty());

        let dir = std::env::temp_dir().join(format!("auri-way-out-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let (news, mut heard) = mpsc::unbounded_channel();
        let voice = |kept: Option<&PathBuf>| Voice { news: news.clone(), language: Language::English, kept: kept.cloned() };
        voice(None).way_out();
        assert!(heard.try_recv().is_err(), "in safe mode and on the login screen nothing is kept, and it is not said");
        voice(Some(&dir)).way_out();
        assert!(matches!(heard.try_recv(), Ok(HostNews::Message(text)) if text.contains("both Shift keys and Escape")));
        // A later Auri finds that it was said.
        voice(Some(&dir)).way_out();
        assert!(heard.try_recv().is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_keyboard_is_named_when_it_has_a_name() {
        let said = |trouble: Trouble| key_helper_text(Language::English, words_of(&trouble));
        assert!(said(Trouble::Busy("Second keyboard".into())).ends_with("holds it: Second keyboard"));
        for nameless in [Trouble::Busy(String::new()), Trouble::LeftAlone(String::new()), Trouble::Made(String::new())] {
            assert_eq!(said(nameless), "Auri commands do not work on one of the keyboards");
        }
        assert!(said(Trouble::Layout("xx(yy)".into())).contains("layout xx(yy) is"));
        assert!(said(Trouble::Layout(String::new())).contains("layout in use"));
    }
}

#[cfg(test)]
#[path = "keyboard_watch_tests.rs"]
mod with_a_helper;
